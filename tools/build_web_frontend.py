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
    generated["RUSTV_SDL_SLICES_RS"] = str(BUILD / "sdl_slices.rs")
    generated["RUSTV_CORE_DIR"] = str(BUILD)
    target = BUILD / "cargo-wasm"
    # Only deterministic color functions run in the playground. Keep the
    # library's optional RNG paths independent of the host, without JS imports.
    flags = ["--sysroot=" + str(root), "--cfg", 'getrandom_backend="unsupported"',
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
