"""Exercise the downstream pin, fingerprints and binding checks without network access."""
import hashlib
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
from unittest import TestCase

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import rustv_sdl as sdl

checks = TestCase()
actual = sdl.verify()
with tempfile.TemporaryDirectory() as tmp:
    root = Path(tmp)
    original = sdl.PORT
    sdl.PORT, sdl.LOCK = root / "port", root / "sdl.lock"
    shutil.copytree(original, sdl.PORT)
    shutil.copyfile(ROOT / "stdlib/sdl.lock", sdl.LOCK)
    assert sdl.verify() == actual
    example = sdl.PORT / "src/rect.rv"
    extra = example.with_name("old.rv")
    example.rename(extra)
    with checks.assertRaisesRegex(ValueError, "differ"):
        sdl.verify()
    extra.rename(example)
    extra.symlink_to(example)
    with checks.assertRaisesRegex(ValueError, "symlink"):
        sdl.verify()
    extra.unlink()
    extra.write_bytes(b"")
    with checks.assertRaisesRegex(ValueError, "differ"):
        sdl.verify()
    extra.unlink()
    example.write_bytes(example.read_bytes() + b"\n")
    with checks.assertRaisesRegex(ValueError, "differ"):
        sdl.verify()
    shutil.copyfile(original / "src/rect.rv", example)
    with checks.assertRaisesRegex(ValueError, "full commit"):
        sdl.refresh(tmp, "main")

    # An ar archive with valid member names but stale contents must also fail.
    binding = root / "libsdl3_sys-test.rlib"
    names = ["rustv_sdl.o", "rect.c.o", "mixer.c.o", "rv_stdlib.c.o", "rv_copy.c.o",
             "rv_fill.c.o", "rv_triangle.c.o", "rv_draw.c.o", "rv_blit.c.o", "rv_rle.c.o",
             "RustV_render.c.o", "RustV_pixels.c.o", "RustV_surface.c.o",
             "rv_stretch.c.o", "rv_yuv.c.o", "rv_yuv_sw.c.o", "rv_bmp.c.o", "rv_wave.c.o",
             "RustV_audiocvt.c.o", "RustV_audioqueue.c.o", "rv_audio_convert.c.o", "rv_resample.c.o",
             "rv_time.c.o", "RustV_systime.c.o", "RustV_timer.c.o",
             "RustV_events.c.o", "RustV_windowevents.c.o", "rv_categories.c.o",
             "RustV_gamepad.c.o", "RustV_keyboard.c.o", "RustV_keymap.c.o", "RustV_mouse.c.o",
             "RustV_touch.c.o", "RustV_pen.c.o", "RustV_rotate.c.o", "RustV_iostream.c.o",
             "RustV_stamp.c.o"]
    replaced = ["time", "systime", "timer", "events", "categories", "windowevents", "rect", "mixer", "wave", "render", "pixels", "crc16", "crc32", "murmur3", "random",
                "fillrect", "bmp", "triangle", "blit_copy", "blit_slow", "blit_0", "blit_1", "blit_N", "blit_A", "blit", "blit_auto", "RLEaccel",
                "surface", "stretch", "yuv", "yuv_sw", "audiocvt", "audioqueue", "audiotypecvt",
                "audioresample", "gamepad", "keyboard", "keymap", "mouse", "touch", "pen", "rotate",
                "drawpoint", "drawline", "blendpoint", "blendline", "blendfillrect", "iostream"]
    stamp = "f" * 64

    def archive(*members):
        binding.unlink(missing_ok=True)
        for name in members:
            data = f"RustV-SDL-{stamp}\0" if name == "RustV_stamp.c.o" else name
            (root / name).write_bytes(data.encode())
        subprocess.run(["ar", "qcS", binding, *members], cwd=root, check=True)

    expected = hashlib.sha256(b"rustv_sdl.o").hexdigest()
    incomplete = [[n for n in names if n != name] for name in names]
    redundant = [[*names, name] for name in names + [f"SDL_{s}.c.o" for s in replaced]]
    redundant += [[*names, f"yuv_rgb_{impl}.c.o"] for impl in ("std", "sse", "lsx")]
    for members in incomplete + redundant:
        archive(*members)
        with checks.assertRaisesRegex(RuntimeError, "one RustV-SDL"):
            sdl.verify_binding(root, expected, stamp)
    archive(*names)
    with checks.assertRaisesRegex(RuntimeError, "stale"):
        sdl.verify_binding(root, "0" * 64, stamp)
    with checks.assertRaisesRegex(RuntimeError, "stale RustV-SDL adapters"):
        sdl.verify_binding(root, expected, "0" * 64)
    assert not (root / "SDL").exists()
    sdl.verify_binding(root, expected, stamp)
    assert (root / "SDL").read_text() == f"RustV-SDL {actual['sdl']} {actual['revision']}\n"

    # Exercise each real overlay in isolation. A mismatch must stop the
    # configure before CMake writes the modified source, in any file order.
    overlay = (sdl.PORT / "cmake/Overlay.cmake").read_text()
    header = overlay[:overlay.index("rustv_source_begin(")]
    blocks = list(re.finditer(
        r"^rustv_source_begin\((\S+) [0-9a-f]{64}\).*?^rustv_source_end\((\w+)\)",
        overlay, re.MULTILINE | re.DOTALL))
    assert len(blocks) == overlay.count("rustv_source_begin(") == overlay.count("rustv_source_end(")
    assert {"RustV_render", "RustV_timer", "RustV_systime"} <= {m[2] for m in blocks}
    project = root / "CMakeLists.txt"
    project.write_text(
        "cmake_minimum_required(VERSION 3.20)\nproject(Overlay NONE)\n"
        'set(SDL3_SOURCE_DIR "${CMAKE_SOURCE_DIR}")\n'
        'set(rustv_gen "${CMAKE_BINARY_DIR}/rustv")\n'
        'include("probe.cmake")\n'
    )
    for block in blocks:
        path, output = block.groups()
        changed = root / "src" / path
        changed.parent.mkdir(parents=True, exist_ok=True)
        changed.write_text("// changed input\n")
        (root / "probe.cmake").write_text(header + block[0] + "\n")
        configure = subprocess.run(["cmake", "-S", root, "-B", root / "build"],
                                   text=True, capture_output=True)
        assert configure.returncode and f"Unexpected SDL source {path}" in configure.stderr, configure
        assert changed.read_text() == "// changed input\n"
        assert not (root / "build/rustv" / f"{output}.c").exists()
print(f"RustV-SDL pin, {len(blocks)} source drift checks and static binding checks passed")
