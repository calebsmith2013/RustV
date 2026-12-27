"""Exercise the downstream pin, fingerprints and binding checks without network access."""
import hashlib
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from unittest import TestCase

ROOT = Path(__file__).resolve().parents[2]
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
    for name in ("README.md", "src/README.md"):
        guide = sdl.PORT / name
        baseline = guide.read_bytes()
        guide.write_bytes(baseline + b"\n")
        with checks.assertRaisesRegex(ValueError, "differ"):
            sdl.verify()
        guide.write_bytes(baseline)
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

    direct = sdl.direct_files()
    assert sdl.kernels(direct) == sdl.contents(sdl.PORT)
    sdl.include_sources(root / "direct")
    assert sdl.direct_files(root / "direct") == direct
    for driver in sdl.DRIVERS:
        assert (root / "direct" / driver).stat().st_mode & 0o111
    activity = sdl.ACTIVITY + "/org/libsdl/app/SDLActivity.java"
    loader = {path for path in direct if path.startswith("upstream/")}
    assert activity in loader and all(p.startswith(sdl.ACTIVITY + "/") and p.endswith(".java") for p in loader)
    assert not (root / "direct/tools/ActivityHandoff.java").stat().st_mode & 0o111
    sdl.DIRECT = root / "direct"
    project = sdl.DIRECT / "upstream/android-project"
    stored = root / "outside"
    project.rename(stored)
    project.symlink_to(stored, target_is_directory=True)
    with checks.assertRaisesRegex(ValueError, "symlink"):
        sdl.direct_files()
    project.unlink()
    stored.rename(project)
    for name in ("bindings/native/lib.rv", "port/adapter/abi.rv", "port/cmake/DirectLink.cmake",
                 "tools/cargo.sh", "tools/cross.sh", "tools/ActivityHandoff.java",
                 "bindings/android/package.rv", "bindings/android/AndroidManifest.xml", activity):
        path = sdl.DIRECT / name
        path.write_bytes(direct[name] + b"\n")
        with checks.assertRaisesRegex(ValueError, "differ"):
            sdl.direct_files()
        path.write_bytes(direct[name])

    # Only Rust client metadata and the binding itself may accompany
    # each direct object. A stale driver with the right name is still stale.
    binding = root / "libsdl3_sys-test.rlib"
    names = ["rustv_sdl.o", "rustv_native.o", "rustv_video.o", "rustv_gpu.o"]
    digests = {name: hashlib.sha256(name.encode()).digest() for name in names}

    def archive(*members):
        binding.unlink(missing_ok=True)
        members = ["lib.rmeta", "sdl3_sys-aaa.bb.rcgu.o", *members]
        for name in members:
            (root / name).write_bytes(name.encode())
        subprocess.run(["ar", "qcS", binding, *members], cwd=root, check=True)

    for changed in ([name for name in names if name != missing] for missing in names):
        archive(*changed)
        with checks.assertRaisesRegex(RuntimeError, "one RustV-SDL"):
            sdl.verify_binding(root, digests)
    for extra in [*names, "SDL_video.c.o", "other.rcgu.o", "RustV_render.c.o"]:
        archive(*names, extra)
        with checks.assertRaisesRegex(RuntimeError, "one RustV-SDL"):
            sdl.verify_binding(root, digests)
    archive(*names)
    with checks.assertRaisesRegex(RuntimeError, "stale RustV-SDL"):
        sdl.verify_binding(root, {**digests, "rustv_video.o": bytes(32)})
    assert not (root / "SDL").exists()
    sdl.verify_binding(root, digests)
    assert (root / "SDL").read_text() == f"RustV-SDL {actual['sdl']} {actual['revision']}\n"
print("RustV-SDL pins, source inventory and direct static binding checks passed")
