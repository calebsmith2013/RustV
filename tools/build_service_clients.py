# SPDX-License-Identifier: GPL-3.0-only
"""Build a separate host SDK with offline RustV protocol clients."""
from pathlib import Path
import hashlib
import shutil
import subprocess
import tempfile

from docs_api import rustv_exports

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
SOURCE = ROOT / "stdlib/service_clients"
CLIENTS = sorted(path.parent.name for path in SOURCE.glob("*/lib.rv"))
SDK = BUILD / "clients-sdk"


# Helper sources are not public SDK entry points. Compile them in the same
# RustV module as their caller, preserving the original source for each probe.
HELPERS = {"saml_sp": ("xml.rv", "signature.rv", "profile.rv", "verify.rv")}


def rustv_package(source, target, transform=None):
    """Give ordinary RustV functions the same blocking SDK entry points as host packages."""
    name = source.parent.name
    target.mkdir(parents=True, exist_ok=True)
    module = target / f"{name}_module.rs"
    sources = [source.parent / file for file in HELPERS.get(name, ())]
    sources.append(source)
    subprocess.run([BUILD / "rustv1", "emit-module", *sources, "-o", module], check=True)
    if transform:
        code = module.read_text(encoding="utf-8")
        for item in sources:
            code = transform(item, code)
        module.write_text(code, encoding="utf-8")
    # All service calls take scalar arguments and return a text error.
    # Generate only the ABI here. Preserve the names in the public catalog.
    types = {"int": "u64", "text": "String", "bool": "bool"}
    code = [
        "#![forbid(unsafe_code)]",
        "#[allow(nonstandard_style, unused)]",
        "mod implementation {",
        "    use rustv_std::prelude::*;",
        f'    include!("{module.name}");',
        "}",
    ]
    extra = []
    if name == "saml_sp":
        # Use the same certificate parser and signing handles as the SDK.
        libraries = [BUILD / line for line in (BUILD / "sdk-deps.list").read_text().splitlines()]
        provider, = (p for p in libraries if p.name == "libwebpki.rlib" or
                     (p.name.startswith("libwebpki-") and p.suffix == ".rlib"))
        extra.extend(["--extern", f"webpki={provider}"])
        code.insert(-2, "    use webpki::messages as host;")
    for function, params, args, result in rustv_exports(source):
        if not result.startswith("result<") or not result.endswith(">"):
            raise ValueError(f"{name}.{function} must return a result")
        output = types[result[7:-1]]
        inputs = ", ".join(f"p_{p}: {types[t]}" for p, t in zip(params, args, strict=True))
        values = ", ".join(f"p_{p}" for p in params)
        code += [
            f"pub fn {function}({inputs}) -> Result<{output}, String> {{",
            f"    rustv_std::block_on_native(implementation::rv_{function}({values}))",
            "}",
        ]
    root = target / f"{name}.rs"
    root.write_text("\n".join(code) + "\n")
    library = target / f"lib{name}.rlib"
    # Retain the optimized password work factor when a client leaves Cargo.
    subprocess.run([
        "rustc", "--edition=2021", "--crate-name", name, "--crate-type=rlib", "-Dwarnings", "-Copt-level=3",
        "--extern", f"rustv_std={BUILD / 'librustv_std.rlib'}",
        "--extern", f"rustv_modules={BUILD / 'librustv_modules.rlib'}",
        "-L", f"dependency={BUILD}", "-L", f"dependency={BUILD / 'stdlib-deps'}",
        "-L", f"dependency={BUILD / 'packages'}", *extra, root, "-o", library,
    ], check=True)
    return library


def compile_clients(*, output=BUILD, transform=None):
    """Generate private source and library outputs when collecting coverage."""
    folder = (BUILD / "service-clients" if output == BUILD else output) / "rustv"
    artifacts = {}
    for name in CLIENTS:
        file = rustv_package(SOURCE / name / "lib.rv", folder, transform)
        artifacts[Path("packages") / file.name] = file
    return artifacts


def digest(file):
    with file.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def stage(folder, artifacts):
    # Keep the default SDK independent. Only copy the host tools and libraries
    # selected by its own manifest, never the Cargo target or source trees.
    files = set()
    for line in (BUILD / "sdk-deps.list").read_text().splitlines():
        item = Path(line)
        if item.parent in (Path("packages"), Path("stdlib-deps")):
            files.add(item)
    for item in sorted(files):
        (folder / item.parent).mkdir(exist_ok=True)
        shutil.copy2(BUILD / item, folder / item)
    for source in [*BUILD.glob("librustv_*.rlib"), BUILD / "rustv1", BUILD / "rustv-import",
                   BUILD / "rustv-native", BUILD / "cargo_build.py", BUILD / "native_pack.py",
                   BUILD / "native_pack.rv", BUILD / "native_libraries.py", BUILD / "native_test.rv"]:
        shutil.copy2(source, folder / source.name)
    (folder / "rustv").symlink_to("rustv1")
    version = (BUILD / "sdk.version").read_text().rstrip() + "\n"
    for dest, file in sorted(artifacts.items()):
        if dest in files:
            if digest(folder / dest) != digest(file):
                raise ValueError(f"library conflicts with base SDK: {dest}")
            continue
        shutil.copy2(file, folder / dest)
        files.add(dest)
        version += f"{digest(file)}  {dest}\n"
    (folder / "sdk.version").write_text(version)
    (folder / "sdk-deps.list").write_text("".join(f"{path}\n" for path in sorted(files)))


def main():
    artifacts = compile_clients()
    with tempfile.TemporaryDirectory(dir=BUILD, prefix=".clients-") as tmp:
        out = Path(tmp) / "sdk"
        out.mkdir()
        stage(out, artifacts)
        previous = Path(tmp) / "previous"
        if SDK.exists():
            SDK.rename(previous)
        try:
            out.rename(SDK)
        except OSError:
            if previous.exists():
                previous.rename(SDK)
            raise
    print("Installed optional clients in build/clients-sdk")


if __name__ == "__main__":
    main()
