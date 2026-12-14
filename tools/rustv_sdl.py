"""Verify the downstream SDL files used by LanternEngine or import a pinned tree."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
PORT = ROOT / "stdlib/sdl"
LOCK = ROOT / "stdlib/sdl.lock"
VERSION = "3.4.14"
UPSTREAM = "147a8ee32dbf9ac02f3794964490687b6bbda1bc"
TREE = "727f1804f6c7ca819501f20a402a6e4f821272e9"


def contents(folder):
    files = {}
    if folder.is_symlink() or not folder.is_dir():
        raise ValueError(f"invalid RustV-SDL tree {folder}")
    for source in sorted(folder.rglob("*")):
        if source.is_symlink():
            raise ValueError(f"unexpected symlink {source}")
        if source.is_file():
            files[source.relative_to(folder).as_posix()] = source.read_bytes()
    return files


def digest(files):
    # Include names and lengths. A rename, addition or deletion also changes the lock.
    result = hashlib.sha256()
    for name, data in sorted(files.items()):
        result.update(name.encode() + b"\0" + len(data).to_bytes(8, "big") + data)
    return result.hexdigest()


def verify():
    lock = tomllib.loads(LOCK.read_text())
    if (lock.get("sdl") != VERSION or lock.get("upstream") != UPSTREAM
            or not re.fullmatch("[a-f0-9]{40}", lock.get("revision", ""))
            or lock.get("sha256") != digest(contents(PORT))):
        raise ValueError("RustV-SDL sources differ from stdlib/sdl.lock")
    return lock


def configure(build, engine, env, compiler=None):
    """Select the downstream sources while preserving the engine's Linux settings."""
    lock = verify()
    compiler = compiler or (build / "rustv1")
    toolchain = build / "rustv-sdl.cmake"

    def literal(path):
        value = str(path)
        if "]===]" in value:
            raise ValueError("unsupported CMake source path")
        return f"[===[{value}]===]"

    loader = ROOT / "tools/lantern_sdl.cmake"
    settings = "\n".join([
        f"include({literal(engine / 'build-support/linux-sdl.cmake')})",
        f"set(RUSTV_COMPILER {literal(compiler)})",
        f"set(RUSTV_PORT_INCLUDE {literal(PORT / 'cmake/RustVSDL.cmake')})",
        f"set(CMAKE_PROJECT_SDL3_INCLUDE {literal(loader)})",
        'set(SDL_SHARED OFF CACHE BOOL "RustV SDK links static SDL3" FORCE)',
        "",
    ])
    if not toolchain.exists() or toolchain.read_text() != settings:
        toolchain.write_text(settings)
    host = subprocess.check_output(["rustc", "-vV"], text=True)
    triple = next(line[6:] for line in host.splitlines() if line.startswith("host: "))
    if "linux" not in triple:
        raise RuntimeError("The native Lantern SDK currently builds on Linux")
    for name in [triple, triple.replace("-", "_")]:
        env["CMAKE_TOOLCHAIN_FILE_" + name] = str(toolchain)

    # Cargo cannot see a CMake include outside its package. Bind the cache key
    # to the exact downstream sources and compiler output, then verify that
    # very object was copied into sdl3-sys's static archive.
    with tempfile.TemporaryDirectory(dir=build) as tmp:
        archive = Path(tmp) / "rustv_sdl.a"
        obj = Path(tmp) / "rustv_sdl.o"
        subprocess.run([compiler, "build-lib", *sorted((PORT / "src").glob("*.rv")),
                        "-o", archive], check=True)
        subprocess.run(["cmake", "-DAR=ar", f"-DARCHIVE={archive}", f"-DOBJECT={obj}",
                        "-P", PORT / "cmake/Extract.cmake"], check=True)
        obj_hash = hashlib.sha256(obj.read_bytes()).hexdigest()
    # Only SDL's build script needs this key. Global Rust flags invalidate
    # every dependency even when just one input adapter has changed.
    inputs = [lock["sha256"], obj_hash, settings, loader.read_text(), host,
              (engine / "build-support/linux-sdl.cmake").read_text()]
    cache = hashlib.sha256(json.dumps(inputs).encode()).hexdigest()
    env["RUSTV_SDL_INPUT"] = cache
    print(f"Building LanternEngine with RustV-SDL {VERSION} at {lock['revision']}", flush=True)
    return cache, obj_hash


def verify_binding(folder, obj_hash, cache):
    binding, = folder.glob("libsdl3_sys-*.rlib")
    files = subprocess.check_output(["ar", "t", binding], text=True).splitlines()
    # Partial translations replace SDL_name.c with RustV_name.c. Independently
    # list the expected modules here so omissions in CMake cannot go unnoticed.
    overlays = {"render", "pixels", "surface", "audiocvt", "audioqueue", "gamepad",
                "events", "windowevents", "systime", "timer",
                "keyboard", "keymap", "mouse", "touch", "pen", "rotate", "iostream"}
    whole = {"time", "categories", "rect", "mixer", "wave", "fillrect", "bmp", "triangle", "blit_copy", "blit_slow",
             "blit_0", "blit_1", "blit_N", "blit_A", "blit", "blit_auto", "RLEaccel", "stretch", "yuv", "yuv_sw", "audiotypecvt", "audioresample",
             "drawpoint", "drawline", "blendpoint", "blendline", "blendfillrect",
             "crc16", "crc32", "murmur3", "random"}
    expected = {"rustv_sdl.o", "RustV_stamp.c.o"}
    expected.update(f"RustV_{name}.c.o" for name in overlays)
    expected.update(f"{path.name}.o" for path in (PORT / "adapter").glob("*.c"))
    replaced = {f"SDL_{name}.c.o" for name in whole | overlays}
    replaced.update(f"yuv_rgb_{impl}.c.o" for impl in ("lsx", "sse", "std"))
    errors = [f"{name} occurs {files.count(name)} times"
              for name in sorted(expected) if files.count(name) != 1]
    errors.extend(f"unexpected {name}" for name in sorted(replaced.intersection(files)))
    if errors:
        raise RuntimeError("expected one RustV-SDL implementation in the SDL3 binding. " + ", ".join(errors))
    obj = subprocess.check_output(["ar", "p", binding, "rustv_sdl.o"])
    if hashlib.sha256(obj).hexdigest() != obj_hash:
        raise RuntimeError("the SDL3 binding contains stale RustV code")
    stamp = subprocess.check_output(["ar", "p", binding, "RustV_stamp.c.o"])
    if f"RustV-SDL-{cache}\0".encode() not in stamp:
        raise RuntimeError("the SDL3 binding contains stale RustV-SDL adapters")
    lock = verify()
    (folder / "SDL").write_text(f"RustV-SDL {VERSION} {lock['revision']}\n")
    print("Verified the RustV-SDL object in the static LanternEngine binding")


def refresh(repository, revision):
    """Read blobs from a specific downstream commit. Never touch its checkout."""
    if not re.fullmatch("[a-f0-9]{40}", revision):
        raise ValueError("expected a full commit ID")

    def git(*args):
        return subprocess.check_output(["git", "-C", repository, *args])

    if (git("cat-file", "-t", revision).strip() != b"commit"
            or git("rev-parse", revision + ":upstream").decode().strip() != TREE):
        raise ValueError("expected a RustV-SDL commit with the original upstream release")
    files = {}
    for entry in git("ls-tree", "-r", "-z", revision + ":port").split(b"\0"):
        if not entry:
            continue
        details, path = entry.split(b"\t", 1)
        mode, kind, obj = details.split()
        name = path.decode("ascii")
        if (mode != b"100644" or kind != b"blob" or ".." in name
                or not re.fullmatch(r"LICENSE(?:\.(?:rotate|yuv2rgb))?\.txt|(?:adapter|cmake|src)/[A-Za-z0-9_.-]+", name)):
            raise ValueError(f"unexpected RustV-SDL entry {name}")
        files[name] = git("cat-file", "blob", obj)
    if files.get("LICENSE.txt") != git("show", revision + ":upstream/LICENSE.txt"):
        raise ValueError("missing or altered SDL license")
    if "src/rotate.rv" in files:
        header = git("show", revision + ":upstream/src/video/SDL_rotate.c").split(b"#include", 1)[0]
        if files.get("LICENSE.rotate.txt") != header:
            raise ValueError("missing or altered SDL_gfx rotation license")
    if "src/video_decode.rv" in files:
        notice = git("show", revision + ":upstream/src/video/yuv2rgb/LICENSE")
        if files.get("LICENSE.yuv2rgb.txt") != notice:
            raise ValueError("missing or altered yuv2rgb license")
    if PORT.exists() or LOCK.exists():
        verify()  # Preserve local edits before replacing a previous pinned tree.
    if PORT.is_symlink():
        raise ValueError("cannot replace a symlink")
    with tempfile.TemporaryDirectory(dir=PORT.parent) as tmp:
        new = Path(tmp) / "new"
        for name, data in files.items():
            target = new / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        lock = Path(tmp) / "sdl.lock"
        keys = dict(sdl=VERSION, upstream=UPSTREAM, revision=revision, sha256=digest(files))
        lock.write_text("".join(f"{key} = {json.dumps(value)}\n" for key, value in keys.items()))
        if PORT.exists():
            PORT.rename(Path(tmp) / "previous")
        new.rename(PORT)
        lock.replace(LOCK)
    verify()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--from-git", nargs=2, metavar=("RUSTV_SDL_DIR", "COMMIT"))
    args = parser.parse_args()
    if args.from_git:
        refresh(*args.from_git)
    print(f"Verified RustV-SDL {VERSION} at {verify()['revision']}")
