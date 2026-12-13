"""Create the playground's local attribution files from its locked build inputs."""
import hashlib
import json
from pathlib import Path
import subprocess
import tomllib

ROOT = Path(__file__).resolve().parents[1]
LICENSE_NAMES = ("LICENSE", "LICENCE", "UNLICENSE", "COPYING", "COPYRIGHT", "NOTICE")


def write_notices(compiled, package_dir="playground"):
    metadata = json.loads(subprocess.check_output([
        "cargo", "metadata", "--manifest-path", ROOT / package_dir / "Cargo.toml",
        "--offline", "--locked", "--format-version", "1", "--filter-platform",
        "wasm32-unknown-unknown", "--config", ROOT / "build/vendor.toml",
    ]))
    packages = tomllib.loads((ROOT / package_dir / "Cargo.lock").read_text())["package"]
    digests = {(item["name"], item["version"]): item["checksum"]
               for item in packages if "checksum" in item}
    texts, entries = {}, []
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
    for package in sorted(metadata["packages"], key=lambda p: (p["name"], p["version"])):
        if not package["source"]:
            continue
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
            # This archive publishes the declaration at the top of the library.
            if (name, version) != ("g2p", "1.1.0"):
                raise ValueError(f"review the license for {name} {version}")
            header = (directory / "src/lib.rs").read_text().split("\n\n", 1)[0]
            if "Apache License" not in header:
                raise ValueError("expected the g2p notice")
            notices.append(header)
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
    title = "RustV compiled Lantern game" if package_dir == "web" else "RustV playground"
    output = [title + " build dependencies", "\n".join(rust), *entries,
              "License and attribution texts", *(f"[{key}]\n{body}" for key, body in texts.items())]
    (compiled / "third-party.txt").write_text("\n\n".join(output) + "\n")


def add_text(texts, body):
    key = hashlib.sha256(body.encode()).hexdigest()[:16]
    if texts.setdefault(key, body) != body:
        raise ValueError("duplicate license key")
    return key
