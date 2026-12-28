# SPDX-License-Identifier: GPL-3.0-only
"""Check the actual playback blocks and exercise the audio device through ALSA null."""
import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

from module_examples import ROOT, STAGES, SUFFIX
from wav_read import chunk, extensible, fmt, wave


def recordings():
    empty = wave(fmt(), chunk(b"data", b""))
    yield empty, []
    for bits in (8, 16, 24, 32):
        width = bits // 8
        words = [(i * 372133) % (1 << bits) for i in range(3 * 4097)]
        raw = b"".join(w.to_bytes(width, "little") for w in words)
        if bits == 8:
            samples = [(w - 128) * 256 for w in words]
        else:
            samples = [(w >> (bits - 16)) for w in words]
            samples = [s if s < 32768 else s - 65536 for s in samples]
        yield wave(fmt(1, 3, bits), chunk(b"data", raw)), samples
        if bits == 24:
            padded = b"".join(w.to_bytes(4, "little") for w in words)
            yield wave(fmt(65534, 3, 32, extensible(1, 24)), chunk(b"data", padded)), samples
    raw = struct.pack("<9f", -2, -1, -0.5, 0, 0.5, 1, 2, float("nan"), float("inf"))
    for spec in (fmt(3, bits=32), fmt(65534, 1, 32, extensible(3, 32))):
        yield wave(chunk(b"JUNK", b"x") + b"\0", spec, chunk(b"data", raw)), [
            -32767, -32767, -16383, 0, 16383, 32767, 32767, 0, 32767,
        ]


def reference(samples, channels, targets, hz):
    """Choose each output position independently using integer arithmetic."""
    frames = len(samples) // channels
    result = []
    for output in range((frames * hz + 7999) // 8000):
        frame, fraction = divmod(output * 8000, hz)
        last = frame + 1 == frames
        values = []
        for c in range(min(channels, targets)):
            i = frame * channels + c
            value = samples[i]
            if not last:
                delta = (samples[i + channels] - value) * fraction
                value += (abs(delta) // hz) * (-1 if delta < 0 else 1)
            values.append(value)
        if channels == 1 and targets > 1:
            values.append(values[0])
        result.extend(values + [0] * (targets - len(values)))
        if last:
            break
    return struct.pack(f"<{len(result)}h", *result)


CLIENT = r"""
use std audio;

fn main() -> result<unit> {
    audio.play_wav(path("recording.wav"))
}
"""


def test(work):
    app = work / ("samples" + SUFFIX)
    program = ROOT / "tests/programs/media/audio_output.rv"
    probe = work / "audio_output.rs"
    probe.write_bytes(subprocess.check_output([STAGES[0], "project", "lower", program], timeout=90))
    subprocess.run(["rustc", "--edition=2021", "-L", "build", "-L", "build/stdlib-deps",
                    "--extern", "rustv_modules=build/librustv_modules.rlib", probe, "-o", app],
                   env=dict(os.environ, RUSTV_AUDIO_RS=str(ROOT / "build/audio.rs")),
                   check=True, cwd=ROOT, timeout=120)
    path = work / "recording.wav"
    for raw, samples in recordings():
        path.write_bytes(raw)
        got = subprocess.check_output([app, path], timeout=15)
        assert got == struct.pack(f"<{len(samples)}h", *samples)
    for channels, frames in [(1, 0), (1, 1), (1, 4097), (2, 4101), (3, 2733), (2049, 7), (8193, 2)]:
        samples = [((i * 51323) & 65535) - 32768 for i in range(frames * channels)]
        raw = struct.pack(f"<{len(samples)}h", *samples)
        path.write_bytes(wave(fmt(channels=channels), chunk(b"data", raw)))
        for targets, hz in [(channels, 8000), (1, 3999), (2, 44100), (4, 6000), (2, 96001)]:
            got = subprocess.check_output([app, path, str(targets), str(hz)], timeout=15)
            assert got == reference(samples, channels, targets, hz), (channels, frames, targets, hz)
    print("Checked playback samples, channel mapping and sample rate conversion")
    # Nonblocking drivers can accept a prefix of a block. Repeated
    # progress resets the deadline and never changes the sample order.
    channels = 1
    samples = [((i * 51323) & 65535) - 32768 for i in range(4101)]
    path.write_bytes(wave(fmt(), chunk(b"data", struct.pack(f"<{len(samples)}h", *samples))))
    assert subprocess.check_output([app, path, "2", "8000", "partial"], timeout=15) == reference(samples, channels, 2, 8000)
    assert subprocess.check_output([app, path, "1", "16000", "fallback"], timeout=15) == reference(samples, channels, 1, 16000)
    slow = subprocess.run([app, path, "2", "8000", "slow"], capture_output=True, timeout=15, check=True)
    assert b"finished after 2 polls" in slow.stderr
    for mode, reason in [("stall", "stopped responding"), ("hang", "stopped responding"),
                         ("split", "write count"), ("overrun", "write count"),
                         ("error", "device lost"), ("late", "lost during playback"),
                         ("missing", "device unavailable")]:
        failed = subprocess.run([app, path, "2", "8000", mode], capture_output=True, timeout=15)
        assert failed.returncode and reason.encode() in failed.stderr, (mode, failed)
    # A 4096-sample input block can end partway through a frame.
    for channels in [3, 5, 7]:
        samples = [((i * 7291) & 65535) - 32768 for i in range(4101 * channels)]
        pcm = struct.pack(f"<{len(samples)}h", *samples)
        path.write_bytes(wave(fmt(1, channels, 16), chunk(b"data", pcm)))
        assert subprocess.check_output([app, path, str(channels), "8000", "fallback"], timeout=15) == pcm
    print("Checked busy slots, whole frames, short writes, fallback, timeouts and drain errors")
    if sys.platform != "linux":
        return
    config = work / "alsa.conf"
    config.write_text("pcm.!default { type null }\n")
    env = dict(os.environ, ALSA_CONFIG_PATH="./alsa.conf")
    source = work / "audio.rv"
    source.write_text(CLIENT)
    for stage in STAGES:
        subprocess.run([stage, "build", source, "-o", app], check=True, timeout=180)
        for raw, _ in recordings():
            path.write_bytes(raw)
            subprocess.run([app], cwd=work, env=env, check=True, timeout=15)
        for raw, reason in [
            (wave(fmt(bits=40), chunk(b"data", b"")), "unsupported WAV sample format"),
            (wave(fmt(), chunk(b"data", bytes(8192), 8200)), "Failed to read enough bytes."),
            (wave(fmt(), chunk(b"data", b"", 0xfffffffe)), "Failed to read enough bytes."),
            (wave(fmt().replace(struct.pack("<II", 8000, 16000), bytes(8)),
                  chunk(b"data", b"")), "invalid WAV sample rate"),
        ]:
            path.write_bytes(raw)
            result = subprocess.run([app], cwd=work, env=env, capture_output=True, text=True, timeout=15)
            assert result.returncode != 0 and reason in result.stderr, result
        print(stage.name, "WAV playback, unsupported formats and short reads passed")
        # The ALSA file plugin captures the interleaved bytes without
        # touching an actual speaker. Use a non-block-aligned frame count.
        capture = work / "captured.pcm"
        config.write_text('pcm.null { type null }\npcm.!default { type file slave.pcm "null" '
                          f'file "{capture}" format "raw" }}\n')
        mono = [((i * 51323) & 65535) - 32768 for i in range(4101)]
        path.write_bytes(wave(fmt(), chunk(b"data", struct.pack(f"<{len(mono)}h", *mono))))
        subprocess.run([app], cwd=work, env=env, check=True, timeout=15)
        assert capture.read_bytes() == struct.pack(f"={len(mono) * 2}h", *(x for v in mono for x in (v, v)))
        capture.unlink()
        config.write_text("pcm.!default { type null }\n")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as temp:
        test(Path(temp).resolve())
