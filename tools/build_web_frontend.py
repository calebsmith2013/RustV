"""Build the RustV front end and in-memory SDK for a standalone browser worker."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import tomllib
import urllib.request

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
TARGET = "wasm32-unknown-unknown"


def install_target(destination, target_root, events):
    """Ship only the selected target rlibs, host macros and matching Wasm sysroot."""
    files = []
    for event in events:
        for file in map(Path, event["filenames"]):
            # rustc also loads the host-side proc macro metadata when the
            # relevant derives have already run during the SDK build.
            if (file.suffix == ".rlib" and TARGET in file.parts) or "proc-macro" in event["target"]["kind"]:
                if file.suffix in (".rlib", ".so", ".dylib", ".dll"):
                    files.append(file)
    install_libraries(destination, target_root, files)


def worker_provider():
    """Verify the one external library used by the direct wasm32 build."""
    import vendor_sdk
    # This version's build.rs sets no target cfgs on wasm32. Review that
    # decision and the standard feature before accepting another version.
    package = "constant_time_eq"
    version = "0.6.2"
    name = f"{package}-{version}"
    archive = vendor_sdk.VENDOR / f"{name}.crate"
    digest = vendor_sdk.registry()[archive]
    for manifest in (ROOT / "playground", ROOT / "web", ROOT / "web/console"):
        pins = [(p["version"], p["checksum"]) for p in vendor_sdk.packages(manifest)
                if p["name"] == package]
        if pins != [(version, digest)]:
            raise ValueError("browser workers require the same locked comparison provider")
    vendor_sdk.verified(archive, digest)
    registry = BUILD / "registry"
    if registry.is_symlink():
        raise ValueError("unexpected SDK registry link")
    registry.mkdir(exist_ok=True)
    folder = registry / name
    vendor_sdk.unpack_verified(archive, folder, digest)
    return folder


def worker_builder(work, source, compiler, backend):
    """Lower a checked RustV native profile driver with the selected toolchain."""
    source_file = work / "driver.rs"
    with source_file.open("xb") as output:
        subprocess.run([compiler, "project", "lower", source], stdout=output, check=True)
    executable = work / ("builder.exe" if os.name == "nt" else "builder")
    subprocess.run([backend, "--edition=2024", source_file, "-o", executable], check=True)
    return executable


def worker_sources(compiler):
    """Stage one complete set of generated native bindings before compiling a worker."""
    folder = BUILD / "web"
    if folder.is_symlink():
        raise RuntimeError("web binding directory must not be a symlink")
    folder.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=folder) as directory:
        for name in ("game", "lib", "engine_audio"):
            source = ROOT / "web/runtime" / (name + ".rv")
            pending = Path(directory) / (name + ".rs")
            with pending.open("xb") as output:
                subprocess.run([compiler, "project", "lower", source], stdout=output, check=True)
        for pending in sorted(Path(directory).iterdir()):
            target = folder / pending.name
            if target.is_symlink() or not target.is_file() or target.read_bytes() != pending.read_bytes():
                pending.replace(target)
    return folder


def direct_worker(destination, target_root, compiler, generated, *, lantern=None):
    """Build only the requested libraries. No manifest resolution or host macros."""
    backend = shutil.which("rustc")
    if not backend:
        raise RuntimeError("the worker needs the Rust backend for its matching sysroot")
    provider = worker_provider()
    compiler = compiler.absolute()
    worker_sources(compiler)
    with tempfile.TemporaryDirectory(dir=BUILD) as directory:
        work = Path(directory)
        builder = worker_builder(work, ROOT / "web/sdk_build.rv", compiler, backend)
        out = work / "runtime"
        command = [builder, backend, target_root, generated, provider, out]
        libraries = [out / "librustv_web.rlib", out / "libconstant_time_eq.rlib"]
        if lantern:
            import rustv_sdl
            tree, module = lantern
            rustv_sdl.direct_files()
            engine = work / "engine"
            tools = work / "tools"
            tools.mkdir()
            driver = worker_builder(tools, tree / "src/sdk_build.rv", compiler, backend)
            subprocess.run([driver, compiler, backend, "--worker", rustv_sdl.DIRECT / "bindings/native",
                            target_root, engine], cwd=tree, check=True)
            rustv_sdl.direct_files()
            command.extend([engine, module])
            libraries.extend([engine / "liblantern_engine.rlib", engine / "libsdl3_sys.rlib"])
        subprocess.run(command, cwd=ROOT, check=True)
        worker_provider()
        install_libraries(destination, target_root, libraries)
    return provider


def install_libraries(destination, target_root, files):
    """Install explicit worker libraries alongside the matching wasm32 sysroot."""
    library = destination / "lib"
    library.mkdir()
    for file in files:
        shutil.copy2(file, library / file.name)
    if not (library / "librustv_web.rlib").exists():
        raise RuntimeError("missing web target")
    std = Path("lib/rustlib") / TARGET / "lib"
    target = destination / "sysroot" / std
    target.mkdir(parents=True)
    for file in (target_root / std).iterdir():
        if file.suffix in (".rlib", ".rmeta"):
            shutil.copy2(file, target / file.name)


def sysroot(fetch):
    rust = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    libs = Path("lib/rustlib") / TARGET / "lib"
    if (rust / libs).is_dir():
        return rust
    target = BUILD / "wasm-sysroot"
    manifest = rust / "lib/rustlib/multirust-channel-manifest.toml"
    if not manifest.exists():
        raise SystemExit(f"Install the matching standard library with rustup target add {TARGET}")
    record = tomllib.loads(manifest.read_text())["pkg"]["rust-std"]["target"][TARGET]
    stamp = target / "target.sha256"
    if stamp.is_file() and stamp.read_text().strip() == record["xz_hash"] and (target / libs).is_dir():
        return target
    if not fetch:
        raise SystemExit(f"Run make docs-toolchain or rustup target add {TARGET}")
    # Read the distribution URL and checksum from this rustc installation.
    # Install into build/ only. No global rustup configuration is changed.
    target.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=BUILD) as tmp:
        archive = Path(tmp) / "target.tar.xz"
        with urllib.request.urlopen(record["xz_url"], timeout=90) as stream, archive.open("wb") as out:
            shutil.copyfileobj(stream, out)
        with archive.open("rb") as source:
            if hashlib.file_digest(source, "sha256").hexdigest() != record["xz_hash"]:
                raise SystemExit("wasm32 standard-library checksum mismatch")
        with tarfile.open(archive) as tar:
            prefix = tar.getnames()[0].split("/", 1)[0] + f"/rust-std-{TARGET}/"
            for item in tar:
                if item.isfile() and item.name.startswith(prefix + str(libs) + "/"):
                    path = Path(tmp) / "lib" / Path(item.name).name
                    path.parent.mkdir(exist_ok=True)
                    path.write_bytes(tar.extractfile(item).read())
        if not list((Path(tmp) / "lib").glob("libstd-*.rlib")):
            raise SystemExit("standard library missing from rustc distribution")
        if (target / libs).exists():
            shutil.rmtree(target / libs)
        (target / libs).parent.mkdir(parents=True, exist_ok=True)
        (Path(tmp) / "lib").rename(target / libs)
        stamp.write_text(record["xz_hash"] + "\n")
    return target


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", action="store_true", help="prepare the build-local wasm32 target")
    args = parser.parse_args()
    BUILD.mkdir(exist_ok=True)
    root = sysroot(args.fetch)
    if args.fetch:
        print(f"Using {TARGET} from {root}")
        return
    generated = {f"RUSTV_{path.stem.upper()}_RS": str(BUILD / f"{path.stem}.rs")
                 for path in sorted((ROOT / "compiler").glob("*.rv"))}
    generated["RUSTV_CORE_DIR"] = str(BUILD)
    target = BUILD / "cargo-wasm"
    flags = ["--sysroot=" + str(root),
             "-C", "link-arg=--max-memory=67108864",
             "-C", "link-arg=-zstack-size=2097152", "--remap-path-prefix", f"{ROOT}=rustv"]
    env = {**os.environ, **generated, "CARGO_ENCODED_RUSTFLAGS": "\x1f".join(flags)}
    subprocess.run([
        "cargo", "rustc", "--offline", "--locked", "--config", BUILD / "vendor.toml",
        "--manifest-path", ROOT / "playground/Cargo.toml", "--release", "--target", TARGET,
        "--target-dir", target, "--", "--cfg", "rv_scanner", "--cfg", "browser_frontend",
    ], cwd=ROOT, check=True, env=env)
    compiled = target / TARGET / "release/rustv_playground.wasm"
    output = BUILD / "rustv-frontend.wasm"
    with tempfile.NamedTemporaryFile(dir=BUILD, delete=False) as staging:
        with compiled.open("rb") as source:
            shutil.copyfileobj(source, staging)
    os.chmod(staging.name, 0o644)
    os.replace(staging.name, output)


if __name__ == "__main__":
    main()
