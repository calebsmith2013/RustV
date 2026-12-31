# SPDX-License-Identifier: GPL-3.0-only
"""Run the native RustV device tests with the selected SDK on any build host."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
BUILD = ROOT / "build"
SUFFIX = ".exe" if os.name == "nt" else ""


def remove_executable(binary):
    # Windows can retain the executable briefly after its process exits.
    # Retry only a sharing violation. Never rerun a device test.
    deadline = time.monotonic() + 3
    while True:
        try:
            binary.unlink(missing_ok=True)
            return
        except PermissionError as error:
            if getattr(error, "winerror", None) != 32 or time.monotonic() >= deadline:
                raise
            time.sleep(0.05)


def check(sdk):
    importer = sdk / ("rustv-import" + SUFFIX)
    BUILD.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="audio device ", dir=BUILD) as folder:
        work = Path(folder)

        def lower(source, output):
            with (work / output).open("wb") as stream:
                subprocess.run([importer, "--project", "lower", ROOT / source],
                               stdout=stream, cwd=ROOT, check=True)

        # Exercise the same RustV fixture as make check-audio-device.
        lower("stdlib/audio_device/lib.rv", "rustv_audio_device.rs")
        for driver in ("alsa", "audio_queue", "wave_out", "unavailable"):
            lower(f"stdlib/audio_device/{driver}.rv", f"pcm_{driver}.rs")
        lower("tests/contracts/pcm_drivers.rv", "pcm_drivers.rs")
        library = work / "librustv_audio_device.rlib"
        binary = work / ("test" + SUFFIX)
        subprocess.run(["rustc", "--edition=2021", "-Dunsafe_op_in_unsafe_fn", "--crate-type=lib",
                        "--crate-name=rustv_audio_device", ROOT / "bootstrap/native_library.rs",
                        "-o", library], check=True, cwd=work,
                       env=dict(os.environ, RUSTV_CORE_DIR=folder, CARGO_PKG_NAME="rustv_audio_device"))
        subprocess.run(["rustc", "--edition=2021", "--test", "pcm_drivers.rs",
                        "--extern", f"rustv_audio_device={library}", "-o", binary], check=True, cwd=work)
        try:
            subprocess.run([binary], check=True, timeout=30, cwd=ROOT / "tests/programs/media",
                           env=dict(os.environ, ALSA_CONFIG_PATH="./alsa.conf"))
        finally:
            remove_executable(binary)


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else BUILD)
