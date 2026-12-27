"""Create the playground's local attribution files from its locked build inputs."""
import hashlib
import json
from pathlib import Path
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
LICENSE_NAMES = ("LICENSE", "LICENCE", "UNLICENSE", "COPYING", "COPYRIGHT", "NOTICE")


def dependency_notices(package_dir, provider):
    """Use the sources selected by the worker driver or the compatibility target."""
    if provider:
        manifest = provider / "Cargo.toml"
        entry = tomllib.loads(manifest.read_text())["package"]
        return [dict(entry, manifest_path=manifest)]
    if package_dir == "playground":
        # Direct browser builds need no Cargo metadata or full SDK registry.
        # Preserve the complete locked notice set, including build dependencies.
        import vendor_sdk
        from build_web_frontend import worker_provider
        registry = worker_provider().parent
        entries = []
        for pin in vendor_sdk.packages(ROOT / package_dir):
            stem = f"{pin['name']}-{pin['version']}"
            archive = vendor_sdk.VENDOR / (stem + ".crate")
            vendor_sdk.verified(archive, pin["checksum"])
            vendor_sdk.unpack_verified(archive, registry / stem, pin["checksum"])
            manifest = registry / stem / "Cargo.toml"
            entry = tomllib.loads(manifest.read_text())["package"]
            if (entry["name"], entry["version"]) != (pin["name"], pin["version"]):
                raise ValueError(f"unexpected source of {stem}")
            entries.append(dict(entry, manifest_path=manifest))
        return entries
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--manifest-path", ROOT / package_dir / "Cargo.toml",
        "--offline", "--locked", "--format-version", "1", "--filter-platform",
        "wasm32-unknown-unknown", "--config", ROOT / "build/vendor.toml",
    ]))
    return [item for item in metadata["packages"] if item["source"]]


def write_notices(compiled, package_dir="playground", *, provider=None):
    dependencies = dependency_notices(package_dir, provider)
    packages = tomllib.loads((ROOT / package_dir / "Cargo.lock").read_text())["package"]
    digests = {(item["name"], item["version"]): item["checksum"]
               for item in packages if "checksum" in item}
    texts, entries = {}, []
    data = add_text(texts, (ROOT / "core/unicode/LICENSE.unicode.txt").read_text())
    entries.append("Unicode Character Database 18.0.0    Unicode-3.0\n"
                   f"https://www.unicode.org/Public/18.0.0/ucd/    LICENSE.unicode.txt [{data}]")
    math = add_text(texts, (ROOT / "core/math/LICENSE.math.txt").read_text())
    entries.append("Arm Optimized Routines coefficients    MIT\n"
                   f"LICENSE.math.txt [{math}]")
    if package_dir != "web/console":
        if provider:
            import rustv_sdl
            binding = rustv_sdl.direct_files()["bindings/License.sdl3-sys.md"]
            data = add_text(texts, binding.decode())
            entries.append(f"RustV-SDL declarations, adapted from sdl3-sys 0.6.8    Zlib\n"
                           f"License.sdl3-sys.md [{data}]")
        colors = add_text(texts, (ROOT / "core/color/LICENSE.color.txt").read_text())
        entries.append("RustV colors, adapted from pastel 0.12.0 and DeltaE    MIT\n"
                       f"LICENSE.color.txt [{colors}]")
        pin = tomllib.loads((ROOT / "stdlib/sdl.lock").read_text())
        notice = add_text(texts, (ROOT / "stdlib/sdl/LICENSE.txt").read_text())
        entries.append(f"RustV-SDL, an independent port of SDL {pin['sdl']}    Zlib\n"
                       f"https://github.com/libsdl-org/SDL/tree/{pin['upstream']}\n"
                       f"Downstream revision {pin['revision']}\nLICENSE.txt [{notice}]")
        notice = add_text(texts, (ROOT / "stdlib/sdl/LICENSE.rotate.txt").read_text())
        entries.append("RustV-SDL rotation, adapted from SDL_gfx by Andreas Schiffler    Zlib\n"
                       f"LICENSE.rotate.txt [{notice}]")
        notice = add_text(texts, (ROOT / "stdlib/sdl/LICENSE.yuv2rgb.txt").read_text())
        entries.append("RustV-SDL video decoding, adapted from yuv2rgb by Adrien Descamps    BSD-3-Clause\n"
                       f"LICENSE.yuv2rgb.txt [{notice}]")
        font = add_text(texts, (ROOT / "docs/assets/fonts/NotoSansMono-LICENSE.txt").read_text())
        entries.append("LanternEngine pixel font and interface glyphs\n"
                       f"Noto Sans Mono    SIL Open Font License 1.1\n"
                       f"noto-sans-mono-bitmap 0.3.2    MIT\nNotoSansMono-LICENSE.txt [{font}]")
        outlines = add_text(texts, (ROOT / "docs/assets/fonts/LICENSE-fontdue.txt").read_text())
        entries.append("LanternEngine outline text, adapted from fontdue 0.9.4    MIT\n"
                       f"LICENSE-fontdue.txt [{outlines}]")
    for package in sorted(dependencies, key=lambda p: (p["name"], p["version"])):
        name, version = package["name"], package["version"]
        directory = Path(package["manifest_path"]).parent
        if directory != ROOT / "build/registry" / f"{name}-{version}":
            raise ValueError(f"unexpected source of {name} {version}")
        lines = [f"{name} {version}    {package['license'] or 'see license text'}",
                 f"https://static.crates.io/crates/{name}/{name}-{version}.crate",
                 "SHA-256 " + digests[name, version]]
        notices = []
        for path in sorted(directory.rglob("*")):
            if not path.is_file() or not path.name.upper().startswith(LICENSE_NAMES):
                continue
            key = add_text(texts, path.read_text())
            notices.append(f"{path.relative_to(directory)} [{key}]")
        if not notices:
            raise ValueError(f"review the license for {name} {version}")
        entries.append("\n".join([*lines, *notices]))
    rustc = subprocess.check_output(["rustc", "-V"], text=True).strip()
    prefix = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    license_dir = prefix / "share/doc/rust"
    copyright = license_dir / "COPYRIGHT-library.html"
    rust = [f"Rust standard library distributed with {rustc}"]
    if copyright.exists():
        (compiled / "rust-library.html").write_bytes(copyright.read_bytes())
        rust.append("A copy of the Rust standard library notices is in rust-library.html.")
    else:
        (compiled / "rust-library.html").unlink(missing_ok=True)
        rust.append("https://github.com/rust-lang/rust/tree/" +
                    subprocess.check_output(["rustc", "-vV"], text=True).split("commit-hash: ")[1].split()[0] +
                    "/library")
    for license in ("Apache-2.0", "MIT"):
        path = license_dir / f"licenses/{license}.txt"
        if path.exists():
            key = add_text(texts, path.read_text())
            rust.append(f"{license} [{key}]")
    title = {"web": "RustV compiled Lantern game", "web/console": "RustV compiled console"}.get(
        package_dir, "RustV playground")
    output = [title + " build dependencies", "\n".join(rust), *entries,
              "License and attribution texts", *(f"[{key}]\n{body}" for key, body in texts.items())]
    (compiled / "third-party.txt").write_text("\n\n".join(output) + "\n")


def add_text(texts, body):
    key = hashlib.sha256(body.encode()).hexdigest()[:16]
    if texts.setdefault(key, body) != body:
        raise ValueError("duplicate license key")
    return key
