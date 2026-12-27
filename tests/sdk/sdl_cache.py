"""Exercise an isolated SDL cache through LanternEngine's standalone RustV build.

Run after 'make compiler-lantern'. This is a slower maintainer check. The
SDK, its source lock and the user's Cargo workspaces are read-only inputs.
"""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import build_lantern as engine
import rustv_sdl as sdl

original = sdl.verify()
source = sdl.PORT
direct = sdl.DIRECT
os.environ["CARGO_NET_OFFLINE"] = "true"
os.environ.setdefault("CARGO_BUILD_JOBS", "4")
os.environ.setdefault("CARGO_PROFILE_DEV_INCREMENTAL", "false")


def snapshot(label):
    start = time.monotonic()
    destination = engine.BUILD / label
    destination.mkdir()
    engine.compile_engine(destination)
    binding, = destination.glob("libsdl3_sys-*.rlib")
    def member(name):
        return subprocess.check_output(["ar", "p", binding, name])
    library = destination / "liblantern_engine.rlib"
    assert set(destination.glob("*.rlib")) == {library, binding}
    assert not list(destination.glob("*.so")), "unexpected Cargo procedural macro"
    result = (library.stat().st_mtime_ns, binding.stat().st_mtime_ns,
              hashlib.sha256(member("rustv_sdl.o")).digest(),
              b"RustV adapter cache canary" in member("rustv_native.o"),
              hashlib.sha256(library.read_bytes()).digest())
    print(f"{label} verified after {time.monotonic() - start:.2f}s", flush=True)
    return result


def stamp():
    pin = sdl.LOCK.read_text().split("sha256 =")[0]
    files = {f"{dir}/{name}": data for dir in sdl.SOURCE_TREES
             for name, data in sdl.contents(sdl.DIRECT / dir).items()}
    files.update({name: (sdl.DIRECT / name).read_bytes() for name in sdl.SOURCE_FILES})
    pin += f'sha256 = "{sdl.digest(sdl.contents(sdl.PORT))}"\n'
    pin += f'direct_sha256 = "{sdl.digest(files)}"\n'
    sdl.LOCK.write_text(pin)


with tempfile.TemporaryDirectory(dir=engine.BUILD) as tmp:
    build = Path(tmp)
    blocked = build / "cargo"
    blocked.write_text('#!/bin/sh\ntouch "$CARGO_HOME.invoked"\nexit 1\n')
    blocked.chmod(0o755)
    os.environ.update(CARGO=str(blocked), CARGO_HOME=str(build / "empty"),
                      PATH=str(build) + os.pathsep + os.environ["PATH"])
    # Concurrent make invocations can install a byte-identical importer
    # with a newer timestamp. Freeze all tool inputs before timing Ninja.
    for name in ("rustv1", "rustv-import", "sdk.version"):
        shutil.copy2(engine.BUILD / name, build / name)
    engine.BUILD = build
    sdl.include_sources(build / "direct")
    sdl.DIRECT = build / "direct"
    sdl.PORT = build / "port"
    sdl.LOCK = build / "pin"
    shutil.copytree(source, sdl.PORT)
    shutil.copyfile(ROOT / "stdlib/sdl.lock", sdl.LOCK)
    assert sdl.verify() == original

    first = snapshot("initial")
    assert not first[3]
    warm = snapshot("no-change")
    assert warm == first, "an unchanged build unexpectedly replaced a library"

    adapter = sdl.DIRECT / "port/adapter/abi.rv"
    with adapter.open("a") as out:
        out.write('\n#[unsafe(no_mangle)]\npub static rustv_adapter_probe: [u8; 26] = *b"RustV adapter cache canary";\n')
    stamp()
    changed = snapshot("adapter-only")
    assert changed[0] != first[0], "Lantern was not rebuilt for the new binding"
    assert changed[1] != first[1] and changed[2] == first[2] and changed[3]

    body = sdl.PORT / "src/random.rv"
    with body.open("a") as out:
        out.write("\nexport fn sdl_cache_test(int word) -> int { return word ^ 0x4321; }\n")
    shutil.copyfile(body, sdl.DIRECT / "port/src/random.rv")
    stamp()
    rustv = snapshot("rustv-only")
    assert rustv[0] != changed[0] and rustv[1] != changed[1] and rustv[2] != first[2] and rustv[3]

    shutil.copyfile(direct / "port/adapter/abi.rv", adapter)
    shutil.copyfile(source / "src/random.rv", sdl.DIRECT / "port/src/random.rv")
    shutil.copyfile(source / "src/random.rv", body)
    stamp()
    assert sdl.verify() == original
    restored = snapshot("restored")
    # Ninja can refresh the binding timestamp after restoring a source.
    assert restored[0] == first[0] and restored[2:] == first[2:], "original engine cache was not reused"
    assert not (build / "empty.invoked").exists(), "a build step tried to call Cargo"
    print("Reused both original RustV libraries after two isolated SDL rebuilds without Cargo")
