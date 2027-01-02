"""Assemble an engine-enabled development SDK from a pinned LanternEngine tree."""
import argparse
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
import lantern_package
import rustv_sdl
import vendor_sdk

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
SOURCE = BUILD / "lantern-src"
LOCAL = BUILD / "lantern-local"
DIRECT = BUILD / "lantern-direct"
SERDE = BUILD / "lantern-serde"
DEFAULT_REVISION = game_sources.lantern_revision()
REVISION = os.environ.get("LANTERN_ENGINE_REVISION", DEFAULT_REVISION)


# Only these historical revisions need the old SDK lock adjustment.
# The current engine owns its Cargo.lock and is exported byte for byte.
LEGACY_LOCK_REVISIONS = {
    "5051e48af419e791d4fad81bb6693ecb3589789e",
    "8bc93fbc02c97489b9e98b6c076f91d244646987",
}


def update_legacy_lock(lock):
    """Keep archived checkouts compatible with the reviewed graphics mirror."""
    updates = [
        ("pin-project-lite", "0.2.17", "a89322df9ebe1c1578d689c92318e070967d1042b512afbe49518723f4e6d5cd",
         "0.2.19", "f120c8d5021b34abd2f2ffd7ee96687cbcd6c54a3e68d86b6169f4a5cd480ffe"),
        ("serde", "1.0.229", "4148590afebada386688f18773da617792bf2ef03ffc1e4cbd2b1d45b023e0ba",
         "1.0.230", "8437a8b4601ee770ce0c773480d21c760ee62f8fd64acfa662c4ab70a984f7a9"),
        ("serde_core", "1.0.229", "67dca2c9c51e58a4791a4b1ed58308b39c64224d349a935ab5039aa360942a48",
         "1.0.230", "10d1b8f4d9b0d838d1d99669695e4f1624eee663c864b8082bf19e9ee97d9d28"),
        ("serde_derive", "1.0.229", "e7a5d71263a5a7d47b41f6b3f06ba276f10cc18b0931f1799f710578e2309348",
         "1.0.230", "b0ae7ca74a3d1f19b1f0505dd53c9be96d8f4b54175516764124da7422cfb85e"),
        ("serde_json", "1.0.151", "c841b55ecdae098c80dcae9cf767f6f8a0c2cdb3416bbef72181df4d0fe73f14",
         "1.0.157", "debc07d7854b58dfc9e9b75c1ed833dbc8fa7e5a1458fc0c7e33d217567eb9cc"),
    ]
    for name, old_version, old_checksum, version, checksum in updates:
        entry = 'name = "{}"\nversion = "{}"\nsource = "registry+https://github.com/rust-lang/crates.io-index"\nchecksum = "{}"'
        old = entry.format(name, old_version, old_checksum).encode()
        new = entry.format(name, version, checksum).encode()
        if lock.count(old) != 1:
            raise RuntimeError(f"unrecognized pinned LanternEngine {name} lock entry")
        lock = lock.replace(old, new)
    return lock


def engine_api(name):
    """Read engine-owned RustV declarations, or the legacy Cargo facade."""
    native = SOURCE / f"src/native/sdk/{name}.rv"
    return (native if native.is_file() else SOURCE / f"src/{name}.rs").read_text()


def default_repository():
    return Path(os.environ.get("LANTERN_ENGINE_DIR") or game_sources.LANTERN)


def engine_features():
    return tomllib.loads((SOURCE / "Cargo.toml").read_text()).get("features", {})


def worker_api():
    return "rustv-worker" in engine_features()


def rustv_engine():
    """Select the engine's own RustV modules when its manifest offers them."""
    return "rustv" in engine_features()


def native_features():
    # Desktop games can import binary scenes directly. The windowless player
    # uses its portable mesh decoder and has a separate dependency lock.
    available = engine_features()
    if "rustv" not in available:
        return []
    return [name for name in ("rustv", "gltf-import") if name in available]


def engine_artifacts(output, *, worker=False):
    """Check the actual feature graph before accepting either target's libraries."""
    enabled = rustv_engine()
    importer = not worker and "gltf-import" in native_features()
    found = False
    for event in map(json.loads, output.splitlines()):
        if event["reason"] != "compiler-artifact":
            continue
        if event["target"]["name"] == "lantern_engine" and "lib" in event["target"]["kind"]:
            found = True
            if ("rustv" in event["features"]) != enabled:
                raise RuntimeError("LanternEngine built with the wrong RustV feature set")
            if ("rustv-worker" in event["features"]) != (worker and worker_api()):
                raise RuntimeError("LanternEngine built with the wrong worker feature set")
            if enabled and ("gltf-import" in event["features"]) != importer:
                raise RuntimeError("LanternEngine built with the wrong glTF feature set")
        yield event
    if not found:
        raise RuntimeError("missing LanternEngine library in Cargo output")


def add_input_bridge(entries):
    """Attach one desktop observer to the staged event loop, never the checkout."""
    source = entries["src/sdl.rs"].decode()
    union = "    union SDL_Event {\n"
    poll = """                        let _ = SDL_ConvertEventToRenderCoordinates(presenter.renderer, &mut event);
                    }
                    let kind = event.type_;"""
    if source.count(union) != 1 or source.count(poll) != 1 or "src/rustv_contacts.rs" in entries:
        raise RuntimeError("unrecognized LanternEngine SDL event loop")
    # Name the binding's typed event as another member of the same C union.
    # No raw byte parsing, parallel poll loop or global SDL event watcher.
    source = source.replace(union, union + """        #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
        sdk_event: sdl3_sys::events::SDL_Event,
""").replace(poll, poll + """
                    #[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]
                    crate::rustv_contacts::capture(self.window.cast(), &event.sdk_event);""")
    entries["src/sdl.rs"] = source.encode()
    entries["src/lib.rs"] += b'\n#[cfg(any(target_os = "linux", target_os = "windows", target_os = "macos"))]\npub mod rustv_contacts;\n'
    entries["src/rustv_contacts.rs"] = (BUILD / "visual/contact_stream.rs").read_bytes()


def add_clip_bridge(entries):
    """Expose the immutable master from the engine revision staged for this build."""
    source = entries["src/audio.rs"]
    if (source.count(b"pub struct AudioClip {") != 1 or b"samples: Vec<f32>" not in source
            or b"fn stereo_frames(" in source):
        raise RuntimeError("unrecognized LanternEngine audio clip")
    entries["src/audio.rs"] = source + b"""
impl AudioClip {
    pub fn stereo_frames(&self) -> &[[f32; 2]] { self.samples.as_chunks::<2>().0 }
}
"""


def desktop_sdl(entries):
    """Build pinned static SDL on macOS and Windows in the staged source.

    Upstream selects no-link plus a system SDL there. Keep the original
    wasm32 choice, and use the locked source archive on desktop hosts.
    """
    manifest = entries["Cargo.toml"]
    # The RustV port has a separate Windows no-link dependency. Combining
    # it with the static host would activate both incompatible Cargo features.
    windows = b"""[target.'cfg(target_os = "windows")'.dependencies]
sdl3-sys = { version = "0.6.8", default-features = false, features = ["no-link", "assert-level-release"] }
"""
    if windows in manifest:
        manifest = manifest.replace(windows, b"")
    elif b'cfg(target_os = "windows")' in manifest:
        raise RuntimeError("unrecognized Windows SDL linkage in the engine manifest")
    cfg = b'target_os = "linux"'
    if manifest.count(cfg) != 2:
        raise RuntimeError("unrecognized target conditions in the engine manifest")
    entries["Cargo.toml"] = manifest.replace(cfg, b'any(target_os = "linux", target_os = "macos", target_os = "windows")')
    script = entries["build.rs"]
    old = b'matches!(os.as_str(), "linux" | "android")'
    if script.count(old) != 1:
        raise RuntimeError("unrecognized engine build script")
    entries["build.rs"] = script.replace(old, b'matches!(os.as_str(), "linux" | "android" | "macos" | "windows")')


def export(repository, *, static_desktop=False):
    """Read committed objects only, leaving working files and local edits alone."""
    if not re.fullmatch("[a-f0-9]{40}", REVISION):
        raise SystemExit("LANTERN_ENGINE_REVISION must be a full lowercase Git commit ID.")
    game_sources.check_pin(game_sources.LANTERN, DEFAULT_REVISION)
    if repository == game_sources.LANTERN and not (repository / ".git").exists():
        raise SystemExit("Initialize the engine with git submodule update --init stdlib/lantern.")
    obj = subprocess.run(["git", "-C", repository, "cat-file", "-t", REVISION],
                         capture_output=True, text=True)
    if obj.returncode or obj.stdout.strip() != "commit":
        raise SystemExit(f"LanternEngine checkout has no commit {REVISION}.")
    notices = subprocess.check_output([
        "git", "-C", repository, "ls-tree", "--name-only", REVISION, "--",
        "LICENSE", "LICENSE.txt", "LICENSE.md", "COPYING", "NOTICE",
    ], text=True).splitlines()
    archive = subprocess.check_output([
        "git", "-C", repository, "archive", "--format=tar", REVISION,
        "Cargo.toml", "Cargo.lock", "build.rs", ".cargo/config.toml",
        "build-support/linux-sdl.cmake", "src", "assets", *notices,
    ])
    # Keep Cargo's fingerprints for an identical export. Verify the local copy
    # against Git before it can contribute to a new SDK.
    with tarfile.open(fileobj=io.BytesIO(archive)) as tar:
        entries = {entry.name: tar.extractfile(entry).read()
                   for entry in tar.getmembers() if entry.isfile()}
    if REVISION != DEFAULT_REVISION and REVISION in LEGACY_LOCK_REVISIONS:
        entries["Cargo.lock"] = update_legacy_lock(entries["Cargo.lock"])
    # Engines with per-window state already process these events. Installing
    # a second observer there would record each touch and pen stroke twice.
    if "src/rustv/pointer.rv" not in entries:
        add_input_bridge(entries)
    clip = entries.get("src/native/sdk/audio.rv", entries.get("src/audio.rs", b""))
    if b"pub fn stereo_frames(" not in clip:
        add_clip_bridge(entries)
    if static_desktop:
        desktop_sdl(entries)
    if SOURCE.is_symlink():
        raise RuntimeError("engine staging directory is a symlink")
    existing = {p.relative_to(SOURCE).as_posix() for p in SOURCE.rglob("*") if p.is_file()}
    if existing == set(entries) and all(
        not (SOURCE / name).is_symlink() and (SOURCE / name).read_bytes() == data
        for name, data in entries.items()
    ):
        return
    with tempfile.TemporaryDirectory(dir=BUILD) as directory:
        staging = Path(directory) / "source"
        for name, data in entries.items():
            path = staging / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        if SOURCE.exists():
            SOURCE.rename(Path(directory) / "old")
        staging.rename(SOURCE)


def compile_direct(folder, compiler, before):
    """Run the engine's RustV builder against the verified standalone SDL library."""
    env = os.environ.copy()
    compiler = Path(compiler or BUILD / "rustv1").absolute()
    backend = env.get("RUSTV_NATIVE_RUSTC") or shutil.which("rustc")
    if not backend:
        raise RuntimeError("Lantern needs a native Rust backend")
    _, members, direct = rustv_sdl.configure(BUILD, env, compiler, standalone=True)
    binding = direct / "libsdl3_sys.rlib"
    digest = hashlib.sha256(binding.read_bytes()).hexdigest()
    shutil.copy2(binding, folder / f"libsdl3_sys-{digest[:16]}.rlib")
    rustv_sdl.verify_binding(folder, members)

    # The SDL directory already identifies the compiler, importer, backend
    # and SDL sources. Check the complete engine and binding on warm builds.
    identity = hashlib.sha256(before + digest.encode()).hexdigest()
    cache = direct / "lantern" / identity
    cache.mkdir(parents=True, exist_ok=True)
    name = "liblantern_engine.rlib"
    artifact = cache / name
    checksum = cache / "SHA256"
    if not (artifact.is_file() and checksum.is_file()
            and hashlib.sha256(artifact.read_bytes()).hexdigest() == checksum.read_text()):
        with tempfile.TemporaryDirectory(dir=cache) as temp:
            work = Path(temp)
            driver = work / "sdk_build.rs"
            with driver.open("wb") as output:
                subprocess.run([compiler, "project", "lower", "src/sdk_build.rv"],
                               cwd=SOURCE, stdout=output, check=True)
            builder = work / "build-engine"
            subprocess.run([backend, "--edition=2024", driver, "-o", builder], check=True)
            subprocess.run([builder, compiler, backend, binding, work / "engine"],
                           cwd=SOURCE, check=True)
            engine = work / "engine" / name
            if (hashlib.sha256(binding.read_bytes()).hexdigest() != digest
                    or lantern_package.source_manifest(SOURCE) != before):
                raise RuntimeError("Lantern or RustV-SDL source changed during the build")
            stamp = work / "SHA256"
            stamp.write_text(hashlib.sha256(engine.read_bytes()).hexdigest())
            engine.replace(artifact)
            stamp.replace(checksum)
    shutil.copy2(artifact, folder / name)
    if hashlib.sha256((folder / name).read_bytes()).hexdigest() != checksum.read_text():
        raise RuntimeError("Lantern library changed during staging")
    lantern_package.stamp(folder, SOURCE, REVISION, before)


def compile_engine(folder, *, compiler=None, upstream_sdl=False):
    before = lantern_package.source_manifest(SOURCE)
    vendor_sdk.require_graphics_pins(SOURCE / "Cargo.lock")
    if not upstream_sdl and (SOURCE / "src/sdk_build.rv").is_file():
        return compile_direct(folder, compiler, before)
    # Image codecs can occur in both the SDK and the engine. Give the engine
    # graph its own crate identities even for otherwise identical versions.
    env = {**os.environ, "CARGO_PROFILE_DEV_OPT_LEVEL": "2", "CARGO_PROFILE_DEV_DEBUG": "0"}
    key, separator = (("CARGO_ENCODED_RUSTFLAGS", "\x1f") if "CARGO_ENCODED_RUSTFLAGS" in env
                      else ("RUSTFLAGS", " "))
    cargo_config = []
    if not upstream_sdl:
        cargo_config, members, direct = rustv_sdl.configure(BUILD, env, compiler)
    # Distinguish the direct static library from earlier overlay builds.
    # The Cargo links override fingerprints the complete SDL archive.
    flag = "-Cmetadata=rustv_lantern_direct_" + REVISION[:12]
    env[key] = separator.join(filter(None, (env.get(key), flag)))
    features = []
    if selected := native_features():
        env["RUSTV_COMPILER"] = str(compiler or BUILD / "rustv1")
        features = ["--features", ",".join(selected)]
    output = subprocess.check_output([
        "cargo", "build", "--locked", "--offline", "--config", BUILD / "vendor.toml",
        *cargo_config, "--lib", *features, "--target-dir", BUILD / "lantern-cargo",
        "--message-format=json-render-diagnostics",
    ], cwd=SOURCE, env=env, text=True)
    static_binding = False
    for event in engine_artifacts(output):
        if event["target"]["name"] == "sdl3_sys":
            static_binding = "build-from-source-static" in event["features"] and "no-link" not in event["features"]
            if not upstream_sdl and Path(event["manifest_path"]).resolve() != (
                    direct / "rustv/sdl3-sys/Cargo.toml").resolve():
                raise RuntimeError("Cargo selected unrelated SDL3 bindings")
        for file in map(Path, event["filenames"]):
            if file.suffix == ".rlib" or ("proc-macro" in event["target"]["kind"] and file.suffix in (".dll", ".dylib", ".so")):
                shutil.copy2(file, folder / file.name)
    if not (folder / "liblantern_engine.rlib").is_file():
        raise RuntimeError("missing compiled LanternEngine library")
    if not static_binding:
        raise RuntimeError("LanternEngine must link the locked static SDL3 sources")
    if upstream_sdl:
        (folder / "SDL").write_bytes(f"SDL {rustv_sdl.VERSION} (static upstream)\n".encode())
    else:
        rustv_sdl.verify_binding(folder, members)
    lantern_package.stamp(folder, SOURCE, REVISION, before)


def snapshot_sdk(staging, profile=None):
    """Pin complete library inodes so later SDK rebuilds cannot mix ABIs."""
    kit = BUILD / f"{profile}-sdk" if profile else BUILD
    version = (kit / "sdk.version").read_text()
    entries = (kit / "sdk-deps.list").read_text().splitlines()
    if profile:
        # Relocated kits have the libraries directly under their root.
        if not all(name.startswith(("stdlib-deps/", "packages/")) for name in entries):
            raise RuntimeError("unexpected entry in local Lantern SDK")
        prefix = f"  build/{profile}-sdk/"
        if prefix + "packages/host-libraries.txt" not in version:
            raise RuntimeError(f"expected {profile} Lantern SDK checksums")
        version = version.replace(prefix, "  build/")
    libraries = [name for name in entries if name.startswith(("stdlib-deps/", "packages/"))]
    if any(len(Path(name).parts) != 2 or ".." in Path(name).parts for name in libraries):
        raise RuntimeError("unexpected SDK library path")
    libraries.extend(("librustv_std.rlib", "librustv_lantern.rlib", "librustv_modules.rlib",
                      "librustv_audio.rlib", "librustv_parquet.rlib"))
    for name in ("librustv_visual_check.rmeta", "librustv_visual_check.rlib"):
        if f"  build/{name}" in version:
            libraries.append(name)
    for name in libraries:
        target = staging / name
        target.parent.mkdir(parents=True, exist_ok=True)
        # The SDK builder publishes each library via an atomic rename.
        try:
            os.link(kit / name, target)
        except OSError:
            shutil.copy2(kit / name, target)
    for name in ("rustv", "rustv1", "rustv-import", "cargo_build.py", "native_pack.py",
                 "native_pack.rv", "native_libraries.py", "native_test.rv"):
        shutil.copy2(kit / name, staging / name)
    host = (staging / "packages/host-libraries.txt").read_text().splitlines()
    if profile == "serde":
        if not {"serde", "serde_json"} <= {row.split()[0] for row in host if row}:
            raise RuntimeError("expected the Serde record host manifest")
    else:
        if not host or host[0] != "records direct" or any(
                row.startswith(("serde ", "serde_json ")) for row in host[1:]):
            raise RuntimeError("expected the direct record host manifest")
        if any(Path(name).name.startswith(("libserde", "serde")) for name in libraries):
            raise RuntimeError("unexpected Serde library in direct Lantern SDK")
    # The host's full source mirror stays in the parent build directory.
    installed = [name for name in entries if name.startswith(("stdlib-deps/", "packages/"))]
    (staging / "sdk-deps.list").write_text("\n".join(installed) + "\n")
    for line in version.splitlines():
        digest, sep, name = line.partition("  build/")
        if sep and name not in libraries:
            raise RuntimeError(f"unlisted SDK library: {name}")
        if sep and hashlib.sha256((staging / name).read_bytes()).hexdigest() != digest:
            raise RuntimeError(f"SDK library changed during Lantern build: {name}")
    return version


def test_contacts(sdk, visual, work):
    """Exercise the real event queue and callback in a scaled dummy window."""
    sdl, = visual.glob("libsdl3_sys-*.rlib")
    app = work / "contacts"
    subprocess.run([
        "rustc", "--edition=2021", "-L", visual, "-L", sdk, "-L", sdk / "stdlib-deps",
        "--extern", f"rustv_visual={visual / 'librustv_visual.rlib'}",
        "--extern", f"rustv_std={sdk / 'librustv_std.rlib'}",
        "--extern", f"sdl3_sys={sdl}", BUILD / "tests/lantern/contacts_device.rs", "-o", app,
    ], check=True, cwd=ROOT)
    env = {k: v for k, v in os.environ.items() if not k.startswith("RUSTV_LANTERN_")}
    env.update(SDL_VIDEO_DRIVER="dummy", SDL_AUDIO_DRIVER="dummy")
    tape = work / "contacts.json"
    for key in ("RUSTV_LANTERN_RECORD", "RUSTV_LANTERN_REPLAY"):
        subprocess.run([app], env={**env, key: str(tape)}, cwd=work, timeout=20, check=True)
    if any(marker in tape.read_text() for marker in ('"id":123456789', '"id":40001')):
        raise RuntimeError("recording leaked a hardware identifier")


def bind_engine(staging, visual):
    # Older compatible engines have no F6 variant in their key enum.
    input_api = engine_api("input")
    key_flags = ["--cfg", "lantern_key_f6"] if re.search(r"^\s*F6\s*=", input_api, re.M) else []
    if (SOURCE / "src/rustv/pointer.rv").is_file():
        key_flags += ["--cfg", "lantern_native_contacts"]
    if "fn set_gamepad_button_down(" in input_api:
        key_flags += ["--cfg", "lantern_gamepad_edges"]
    if "pub fn from_faces(" in engine_api("typeface"):
        key_flags += ["--cfg", "lantern_font_stack"]
    if "pub fn set_clipboard_text(" in engine_api("engine"):
        key_flags += ["--cfg", "lantern_clipboard"]
    binding = [
        "rustc", "--edition=2021", "--crate-name=rustv_visual",
        *key_flags,
        "--extern", f"rustv_std={staging / 'librustv_std.rlib'}",
        "--extern", f"rustv_modules={staging / 'librustv_modules.rlib'}",
        "--extern", f"rustv_lantern={staging / 'librustv_lantern.rlib'}",
        "--extern", f"lantern_engine={visual / 'liblantern_engine.rlib'}",
        "-L", staging, "-L", staging / "stdlib-deps", "-L", visual,
        BUILD / "visual/lantern.rs",
    ]
    subprocess.run([*binding, "--crate-type=rlib", "-Copt-level=2",
                    "-o", visual / "librustv_visual.rlib"], check=True, cwd=ROOT)
    return binding


def build(repository, test=False, *, profile=None, standalone=None, command_profile="standalone"):
    destination = {None: LOCAL, "direct": DIRECT, "serde": SERDE}[profile]
    if standalone is not None:
        destination = BUILD / f"lantern-{command_profile}"
    export(Path(repository or default_repository()).resolve())
    with tempfile.TemporaryDirectory(dir=BUILD) as directory:
        staging = Path(directory) / "sdk"
        visual = staging / "lantern-engine"
        visual.mkdir(parents=True)
        driver = BUILD / f"{command_profile}-native/rustv1" if standalone is not None else None
        compile_engine(visual, compiler=driver)
        # Keep the build drivers with the exact port used for the binding.
        # Cargo and cross builds can use the staged SDK after it moves.
        rustv_sdl.include_sources(staging / "sources/rustv-sdl")
        lantern_package.platform_http_sources(staging / "sources/winhttp", stage=True)
        lantern_package.android_app_sources(staging / "sources/android-app", stage=True)
        if standalone is not None:
            # Keep the command profile independent of the hosted SDK and its package manifest.
            subprocess.run([standalone / "rustv", "run", ROOT / "tools/command_profile.rv",
                            ROOT / "tools/lantern_commands.rv", "--",
                            standalone, BUILD, staging, command_profile], cwd=ROOT, check=True)
            base_version = (staging / "sdk.version").read_text()
        else:
            base_version = snapshot_sdk(staging, profile)
        binding = bind_engine(staging, visual)
        if test:
            probe = Path(directory) / "test-visual"
            subprocess.run([*binding, "--test", "-o", probe], check=True, cwd=ROOT)
            subprocess.run([probe], check=True, cwd=directory)
            test_contacts(staging, visual, Path(directory))
        with (staging / "sdk.version").open("w") as version:
            version.write(base_version)
            version.write(f"LanternEngine {REVISION}\n")
            version.write((visual / "SDL").read_text())
            # Engine derives are needed again when a downstream program links.
            for lib in sorted(path for path in visual.iterdir()
                              if path.suffix in (".rlib", ".so", ".dylib", ".dll")):
                digest = hashlib.sha256(lib.read_bytes()).hexdigest()
                version.write(f"{digest}  lantern-engine/{lib.name}\n")
        # Only the checkout SDK lives one level below the manual. Link
        # relative to its final location so make docs can run in either
        # order and replace the site without rebuilding the engine.
        (staging / "site").symlink_to("../site", target_is_directory=True)
        subprocess.run([staging / "rustv1", "--lantern"], check=True)
        previous = Path(directory) / "previous"
        if destination.exists():
            destination.rename(previous)
        try:
            staging.rename(destination)
        except OSError:
            if previous.exists() and not destination.exists():
                previous.rename(destination)
            raise


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repository", nargs="?", default=os.getenv("LANTERN_ENGINE_DIR"))
    parser.add_argument("--test", action="store_true", help="run the native device tests before installing")
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--direct-records", action="store_const", dest="profile", const="direct",
                       help="install a separate native record profile in build/lantern-direct")
    modes.add_argument("--serde-records", action="store_const", dest="profile", const="serde",
                       help="install the Rust host profile in build/lantern-serde")
    modes.add_argument("--standalone", type=Path,
                       help="add the engine to a command kit")
    parser.add_argument("--command-profile", choices=("standalone", "service", "developer"), default="standalone")
    options = parser.parse_args()
    build(options.repository, options.test, profile=options.profile,
          standalone=options.standalone, command_profile=options.command_profile)
