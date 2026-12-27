# SPDX-License-Identifier: GPL-3.0-only
"""Read the portable SDL sources and link the matching direct RustV-SDL library."""
import argparse
from collections import Counter
import hashlib
import io
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tarfile
import tempfile
import tomllib

import game_sources

ROOT = game_sources.ROOT
PORT = ROOT / "stdlib/sdl"  # Only portable kernels and their notices for offline core builds.
LOCK = ROOT / "stdlib/sdl.lock"
DIRECT = Path(os.environ.get("RUSTV_SDL_DIR") or game_sources.SDL).resolve()
DRIVERS = ("tools/cargo.sh", "tools/cross.sh")
# Distribute just the Android activity loader from the pinned upstream
# tree. SDL, the game ABI and the APK builder come from the RustV port.
ACTIVITY = "upstream/android-project/app/src/main/java"
SOURCE_TREES = ("port", "bindings", ACTIVITY)
SOURCE_FILES = (*DRIVERS, "tools/ActivityHandoff.java")
DIRECT_PATHS = (*SOURCE_TREES, *SOURCE_FILES)
VERSION = "3.4.14"
UPSTREAM = "147a8ee32dbf9ac02f3794964490687b6bbda1bc"
TREE = "727f1804f6c7ca819501f20a402a6e4f821272e9"
HOSTS = {"x86_64-unknown-linux-gnu": "linux", "aarch64-unknown-linux-gnu": "linux-arm64",
         "riscv64gc-unknown-linux-gnu": "linux-riscv64"}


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
    result = hashlib.sha256()
    for name, data in sorted(files.items()):
        result.update(name.encode() + b"\0" + len(data).to_bytes(8, "big") + data)
    return result.hexdigest()


def kernels(files):
    return {name.removeprefix("port/"): data for name, data in files.items()
            if re.fullmatch(r"port/(?:src/[\w-]+\.rv|LICENSE(?:\.[\w-]+)?\.txt|(?:src/)?README\.md)", name)}


def verify(*, pin=True):
    lock = tomllib.loads(LOCK.read_text())
    if (lock.get("sdl") != VERSION or lock.get("upstream") != UPSTREAM
            or not game_sources.COMMIT.fullmatch(lock.get("revision", ""))
            or not re.fullmatch("[a-f0-9]{64}", lock.get("direct_sha256", ""))
            or lock.get("sha256") != digest(contents(PORT))):
        raise ValueError("RustV-SDL sources differ from stdlib/sdl.lock")
    if pin:
        game_sources.check_pin(game_sources.SDL, lock["revision"])
    return lock


def direct_files(directory=None):
    """Read either the checked-out port or the SDK's frozen source tree."""
    lock = verify()
    directory = DIRECT if directory is None else Path(directory)
    if directory.is_symlink():
        raise ValueError(f"unexpected RustV-SDL symlink {directory}")
    if not (directory / "port/cmake/CMakeLists.txt").is_file():
        raise ValueError("Initialize RustV-SDL with git submodule update --init stdlib/rustv-sdl "
                         "or set RUSTV_SDL_DIR to the pinned checkout.")
    # Nested paths can leave the checkout through any parent. Never
    # follow an intermediate link while exporting Android loader files.
    for item in DIRECT_PATHS:
        path = directory
        for component in Path(item).parts:
            path = path / component
            if path.is_symlink():
                raise ValueError(f"unexpected RustV-SDL symlink {path}")
    files = {f"{part}/{name}": data for part in SOURCE_TREES
             for name, data in contents(directory / part).items()}
    for name in SOURCE_FILES:
        path = directory / name
        if not path.is_file():
            raise ValueError(f"missing or invalid RustV-SDL input {name}")
        files[name] = path.read_bytes()
    if digest(files) != lock["direct_sha256"] or kernels(files) != contents(PORT):
        raise ValueError("RustV-SDL implementation, bindings, drivers or portable sources differ from the pin")
    return files


def include_sources(destination):
    for name, contents in direct_files().items():
        path = destination / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(contents)
        if name in DRIVERS:
            path.chmod(0o755)
    shutil.copyfile(LOCK, destination / "sdl.lock")


def member_digests(archive, expected, *, binding=False):
    """Compare the bytes in the final rlib, including OS and device drivers."""
    names = subprocess.check_output(["ar", "t", archive], text=True).splitlines()
    if binding:
        names = [name for name in names if name not in ("lib.rmeta", "lib.rmeta-link") and
                 not re.fullmatch(r"(?:lib)?sdl3_sys[-.][\w.-]+\.rcgu\.o", name)]
    if not expected or Counter(names) != Counter(expected):
        difference = (Counter(names) - Counter(expected)) + (Counter(expected) - Counter(names))
        raise RuntimeError(f"expected one RustV-SDL implementation in {archive}: {sorted(difference)}")
    return {name: hashlib.sha256(subprocess.check_output(["ar", "p", archive, name])).digest()
            for name in expected}


def configure(build, env, compiler=None, *, standalone=False):
    """Build the full Linux implementation and its matching client interface."""
    direct_files()
    lock = verify()
    compiler = Path(compiler or build / "rustv1").absolute()
    backend = env.get("RUSTV_NATIVE_RUSTC") or shutil.which("rustc")
    if not backend:
        raise RuntimeError("RustV-SDL needs a native Rust backend")
    version = subprocess.check_output([backend, "-vV"], text=True)
    triple = next(line[6:] for line in version.splitlines() if line.startswith("host: "))
    if triple not in HOSTS:
        raise RuntimeError(f"unsupported RustV-SDL SDK host {triple}")
    # Isolate native and portable drivers, compiler upgrades and profile
    # changes. Ninja still handles individual module dependencies within a tree.
    identity = hashlib.sha256()
    for item in (compiler, compiler.with_name("rustv-import")):
        identity.update(hashlib.sha256(item.read_bytes()).digest())
    identity.update(version.encode())
    identity.update(lock["direct_sha256"].encode())
    target = build / "rustv-sdl" / identity.hexdigest()[:24]
    environment = env.copy()
    environment.pop("CMAKE_TOOLCHAIN_FILE", None)
    print(f"Building RustV-SDL {VERSION} at {lock['revision']} for {triple}", flush=True)
    subprocess.run([
        "cmake", "-S", DIRECT / "port/cmake", "-B", target, "-G", "Ninja",
        f"-DRUSTV_SDL_TARGET={HOSTS[triple]}", "-DRUSTV_SDL_PROFILE=full",
        f"-DRUSTV_COMPILER={compiler}", f"-DRUSTV_NATIVE_RUSTC={backend}",
        "-DRUSTV_SDL_BINDINGS=ON", "-DRUSTV_SDL_CARGO_BUILD=ON",
    ], env=environment, check=True)
    targets = ["SDL3-static", "SDL3-cargo"]
    if standalone:
        targets.append("SDL3-rustv")
    subprocess.run(["cmake", "--build", target, "--target", *targets,
                    "--parallel", env.get("CMAKE_BUILD_PARALLEL_LEVEL") or "4"],
                   env=environment, check=True)
    archive = target / "libSDL3.a"
    config = target / "rustv-sdl.toml"
    package = target / "rustv-bindings.toml"
    link = tomllib.loads(config.read_text())["target"][triple]["SDL3"]
    if (link["rustc-link-lib"] != ["static=SDL3"]
            or link["rustc-env"]["RUSTV_SDL_LIBRARY_SHA256"] != hashlib.sha256(archive.read_bytes()).hexdigest()):
        raise RuntimeError("stale RustV-SDL Cargo link configuration")
    expected = (target / "rustv-sdl.objects").read_text().splitlines()
    if (len(set(expected)) != len(expected)
            or not {"rustv_sdl.o", "rustv_native.o", "rustv_hid.o", "rustv_gpu.o",
                    "rustv_controllers.o", "rustv_vulkan.o"} <= set(expected)
            or any(not re.fullmatch(r"rustv_[a-z0-9_]+\.o", name) for name in expected)):
        raise RuntimeError("expected the full RustV-SDL driver profile")
    return ["--config", config, "--config", package], member_digests(archive, expected), target


def verify_binding(folder, members):
    binding, = folder.glob("libsdl3_sys-*.rlib")
    if member_digests(binding, list(members), binding=True) != members:
        raise RuntimeError("the SDL3 binding contains stale RustV-SDL objects")
    direct_files()
    lock = verify()
    (folder / "SDL").write_text(f"RustV-SDL {VERSION} {lock['revision']}\n")


def refresh(repository, revision):
    """Import the portable subset of an immutable source revision for offline builds."""
    if not game_sources.COMMIT.fullmatch(revision):
        raise ValueError("expected a full commit ID")
    game_sources.check_pin(game_sources.SDL, revision)

    def git(*args):
        return subprocess.check_output(["git", "-C", repository, *args])

    if (git("cat-file", "-t", revision).strip() != b"commit"
            or git("rev-parse", revision + ":upstream").decode().strip() != TREE):
        raise ValueError("expected a RustV-SDL commit with the original upstream release")
    archive = git("archive", "--format=tar", revision, *DIRECT_PATHS)
    files = {}
    with tarfile.open(fileobj=io.BytesIO(archive)) as tree:
        for entry in tree:
            if entry.isdir():
                continue
            if (not entry.isfile() or ".." in Path(entry.name).parts
                    or not (any(entry.name.startswith(root + "/") for root in SOURCE_TREES)
                            or entry.name in SOURCE_FILES)):
                raise ValueError(f"unexpected RustV-SDL entry {entry.name}")
            files[entry.name] = tree.extractfile(entry).read()
    if not all(name in files for name in (*SOURCE_FILES, "bindings/android/package.rv",
                                           ACTIVITY + "/org/libsdl/app/SDLActivity.java")):
        raise ValueError("missing RustV-SDL build or Android loader input")
    snapshot = kernels(files)
    if snapshot.get("LICENSE.txt") != git("show", revision + ":upstream/LICENSE.txt"):
        raise ValueError("missing or altered SDL license")
    header = git("show", revision + ":upstream/src/video/SDL_rotate.c").split(b"#include", 1)[0]
    if snapshot.get("LICENSE.rotate.txt") != header:
        raise ValueError("missing or altered SDL_gfx rotation license")
    if snapshot.get("LICENSE.yuv2rgb.txt") != git("show", revision + ":upstream/src/video/yuv2rgb/LICENSE"):
        raise ValueError("missing or altered yuv2rgb license")
    # A newly staged gitlink necessarily differs from the old lock. Preserve
    # any uncommitted edits to the portable source snapshot.
    if PORT.exists() or LOCK.exists():
        verify(pin=False)
    with tempfile.TemporaryDirectory(dir=PORT.parent) as tmp:
        new = Path(tmp) / "new"
        for name, data in snapshot.items():
            target = new / name
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_bytes(data)
        lock = Path(tmp) / "sdl.lock"
        keys = dict(sdl=VERSION, upstream=UPSTREAM, revision=revision, sha256=digest(snapshot),
                    direct_sha256=digest(files))
        lock.write_text("".join(f"{key} = {json.dumps(value)}\n" for key, value in keys.items()))
        if PORT.exists():
            PORT.rename(Path(tmp) / "previous")
        new.rename(PORT)
        lock.replace(LOCK)
    verify()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--from-git", nargs=2, metavar=("RUSTV_SDL_DIR", "COMMIT"))
    parser.add_argument("--direct", action="store_true", help="also verify the native implementation and bindings")
    args = parser.parse_args()
    if args.from_git:
        refresh(*args.from_git)
    if args.direct:
        direct_files()
    print(f"Verified RustV-SDL {VERSION} at {verify()['revision']}")
