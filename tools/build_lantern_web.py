"""Assemble the optional WebAssembly target for the Lantern SDK."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib

import lantern_package
from build_lantern import (BUILD, LOCAL, ROOT, SOURCE, REVISION, default_repository, engine_api,
                           engine_artifacts, export, rustv_engine, worker_api)
from build_web_frontend import TARGET, direct_worker, install_target, sysroot, worker_sources

WEB = ROOT / "web"
WEB_ENGINE = BUILD / "lantern-web-src"


def web_engine(compiler=BUILD / "rustv1"):
    """Adapt only the checked staging tree, keeping the desktop copy intact."""
    # The port compiles its RustV modules before skipping the native SDL
    # linker on wasm. Older build scripts only handle the desktop target.
    manifest = (SOURCE / "Cargo.toml").read_text()
    if manifest.count('build = "build.rs"') != 1:
        raise RuntimeError("unknown engine build script")
    entries = {file.relative_to(SOURCE): file.read_bytes()
               for folder in ("src", "assets")
               for file in (SOURCE / folder).rglob("*") if file.is_file()}
    if rustv_engine():
        entries[Path("build.rs")] = (SOURCE / "build.rs").read_bytes()
    else:
        manifest = manifest.replace('build = "build.rs"', 'build = false')
    # A Worker has no Window or localStorage. Select the existing unsupported
    # implementation and omit the window-only wasm-bindgen imports. Preserve
    # the dependency declarations in the lockfile for offline resolution.
    window = 'all(target_arch = "wasm32", not(target_os = "emscripten"))'
    if manifest.count(window) != 1:
        raise RuntimeError("unknown LanternEngine window dependencies")
    entries[Path("Cargo.toml")] = manifest.replace(window, "any()").encode()
    if not worker_api():
        # Archive overrides predating the native RustV tree need the legacy bridge.
        backend = '#[cfg(not(target_arch = "wasm32"))]\nimpl StorageBackend for LocalStorageBackend'
        storage = entries[Path("src/storage.rs")].decode()
        if storage.count(window) != 2 or storage.count(backend) != 1:
            raise RuntimeError("unknown LanternEngine storage backend")
        storage = storage.replace(window, "any()").replace(backend, "impl StorageBackend for LocalStorageBackend")
        for helper in ("encode_hex", "decode_hex", "hex_value"):
            storage = storage.replace('#[cfg(target_arch = "wasm32")]\nfn ' + helper + '(',
                                      '#[cfg(target_os = "emscripten")]\nfn ' + helper + '(')
        entries[Path("src/storage.rs")] = storage.encode()
        entries[Path("src/lib.rs")] += b"\n" + (worker_sources(compiler) / "engine_audio.rs").read_bytes()
    if WEB_ENGINE.is_symlink():
        raise RuntimeError("web engine staging directory is a symlink")
    existing = {p.relative_to(WEB_ENGINE) for p in WEB_ENGINE.rglob("*") if p.is_file()}
    if existing == set(entries) and all(not (WEB_ENGINE / name).is_symlink()
                                        and (WEB_ENGINE / name).read_bytes() == data
                                        for name, data in entries.items()):
        return
    with tempfile.TemporaryDirectory(dir=BUILD) as temp:
        staging = Path(temp) / "source"
        for name, data in entries.items():
            path = staging / name
            path.parent.mkdir(exist_ok=True, parents=True)
            path.write_bytes(data)
        if WEB_ENGINE.exists():
            WEB_ENGINE.rename(Path(temp) / "old")
        staging.rename(WEB_ENGINE)


def compile_target(destination, target_root, *, drivers=BUILD, generated=BUILD, suffix=""):
    inputs = ["lantern_math.rv", "lantern_clock.rv", "lantern_rhythm.rv",
              "lantern_scene.rv", "lantern_motion.rv", "lantern_animation.rv",
              "lantern_burst.rv", "lantern_sparks.rv",
              "lantern_collision.rv", "lantern_terrain.rv", "lantern_grid.rv", "lantern_mesh.rv",
              "lantern_movement.rv", "lantern_rect.rv", "lantern_camera.rv", "lantern_art.rv", "lantern_pattern.rv", "texture_pixel.rv"]
    sources = [ROOT / "core/lantern" / name for name in inputs]
    module = BUILD / "web_lantern.rs"
    subprocess.run([drivers / ("rustv0" + suffix), "emit-module", *sources, "-o", module], check=True)
    package = tomllib.loads((WEB_ENGINE / "Cargo.toml").read_text())["package"]
    version = package.get("metadata", {}).get("rustv", {}).get("worker-builder")
    if version is not None:
        if version != 1 or not worker_api():
            raise RuntimeError("unsupported RustV worker build interface")
        direct_worker(destination, target_root, drivers / ("rustv1" + suffix), generated,
                      lantern=(WEB_ENGINE, module))
        return True
    # Older development overrides can still use the locked compatibility build.
    if worker_api():
        worker_sources(drivers / ("rustv1" + suffix))
    flags = ["--sysroot=" + str(target_root), "--remap-path-prefix=" + str(ROOT) + "=rustv",
             "-Cmetadata=rustv-lantern-web"]
    env = {**os.environ, "RUSTV_CORE_DIR": str(generated),
           "RUSTV_WEB_CORE": str(module),
           "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(flags)}
    key_flags = []
    if worker_api():
        key_flags.append("--cfg=lantern_audio_blocks")
    input_api = engine_api("input")
    if re.search(r"^\s*F6\s*=", input_api, re.M):
        key_flags.append("--cfg=lantern_key_f6")
    if "fn set_gamepad_button_down(" in input_api:
        key_flags.append("--cfg=lantern_gamepad_edges")
    if "pub fn from_faces(" in engine_api("typeface"):
        key_flags.append("--cfg=lantern_font_stack")
    features = []
    if rustv_engine():
        env["RUSTV_COMPILER"] = str(drivers / ("rustv1" + suffix))
        features = ["--features", "lantern_engine/rustv-worker" if worker_api() else "lantern_engine/rustv"]
    artifacts = subprocess.check_output([
        "cargo", "rustc", "--offline", "--locked", "--config", BUILD / "vendor.toml",
        "--manifest-path", WEB / "Cargo.toml", "--target", TARGET, "--release", "--lib",
        "--target-dir", BUILD / "web-runtime", "--message-format=json-render-diagnostics",
        *features, "--", *key_flags,
    ], cwd=ROOT, env=env, text=True)
    install_target(destination, target_root, engine_artifacts(artifacts, worker=True))
    return False


def assemble(staging, native, root, before, temp, **options):
    from docs_licenses import write_notices
    from web_player import template

    direct = compile_target(staging, root, **options)
    lantern_package.stamp(staging, WEB_ENGINE, REVISION, before)
    if (staging / "NOTICE").read_bytes() != (native / "NOTICE").read_bytes():
        raise RuntimeError("Lantern Web and desktop notices differ")
    write_notices(temp, "web", direct=direct)
    page = template((WEB / "worker.js").read_text(), temp, (native / "NOTICE").read_text())
    (staging / "player.html").write_text(page)
    shutil.copy2(native / "SDL", staging / "SDL")
    with (staging / "SHA256SUMS").open("w") as listing:
        for file in sorted(staging.rglob("*")):
            if not file.is_file() or file == staging / "SHA256SUMS":
                continue
            digest = hashlib.sha256(file.read_bytes()).hexdigest()
            listing.write(f"{digest}  {file.relative_to(staging).as_posix()}\n")


def build(repository):
    root = sysroot(False)
    native = LOCAL / "lantern-engine"
    if (native / "REVISION").read_text().strip() != REVISION:
        raise SystemExit("Rebuild the matching desktop SDK before adding the web target.")
    export(Path(repository or default_repository()).resolve())
    lantern_package.verify(native, SOURCE)
    web_engine()
    before = lantern_package.source_manifest(WEB_ENGINE)
    with tempfile.TemporaryDirectory(dir=BUILD) as temp:
        staging = Path(temp) / "lantern-web"
        staging.mkdir()
        assemble(staging, native, root, before, Path(temp))
        target = LOCAL / "lantern-web"
        if target.exists():
            target.rename(Path(temp) / "old")
        staging.rename(target)
    print(f"Installed Lantern Web for {REVISION} in {target}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repository", nargs="?", default=os.getenv("LANTERN_ENGINE_DIR"))
    build(parser.parse_args().repository)
