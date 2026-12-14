# SPDX-License-Identifier: GPL-3.0-only
"""Add selected SDK bindings using only the libraries in a trusted portable kit."""

import argparse
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
SUFFIX = ".exe" if os.name == "nt" else ""


def package(name):
    if not re.fullmatch("[a-z][a-z0-9_]*", name):
        raise ValueError(f"invalid package name: {name!r}")
    path = ROOT / "stdlib/packages" / name
    manifest = tomllib.loads((path / "Cargo.toml").read_text(encoding="utf-8"))
    info = manifest["package"]
    metadata = info.get("metadata", {}).get("rustv", {})
    # Only explicitly opted-in, direct library bindings. A direct rustc
    # invocation cannot evaluate Cargo features, build scripts or cfg tables.
    if (info["name"] != name or metadata.get("portable") is not True
            or metadata.get("precompiled-deps") is not True
            or set(manifest) - {"package", "lib", "dependencies"}
            or manifest.get("lib") != {"path": "lib.rs"}
            or "build" in info or (path / "build.rs").exists()):
        raise ValueError(f"{name} needs a normal SDK build")
    return (path / "lib.rs", info["edition"], sorted(manifest.get("dependencies", {})),
            metadata.get("compatible-sdk-versions", []))


def library(pack, name):
    if not re.fullmatch("[a-z][a-z0-9_]*", name):
        raise ValueError(f"unsupported library name: {name!r}")
    if name in ("rustv_std", "rustv_modules"):
        path = pack / f"lib{name}.rlib"
        if path.is_file():
            return path
    else:
        candidates = list((pack / "stdlib-deps").glob(f"lib{name}-*.rlib"))
        if len(candidates) == 1 and candidates[0].is_file():
            return candidates[0]
    raise ValueError(f"need exactly one precompiled {name} library in {pack}")


def extend(pack, compiler, identity, packages):
    version = (ROOT / "VERSION").read_text(encoding="utf-8").strip()
    manifest = pack / "sdk.version"
    lines = manifest.read_text(encoding="utf-8").splitlines()
    installed = (pack / "VERSION").read_text(encoding="utf-8").strip()
    if lines[:len(identity)] != identity or lines.count("portable") != 1:
        raise ValueError(f"incompatible portable SDK in {pack}")
    targets = [row[8:] for row in lines if row.startswith("target: ")]
    if len(targets) != 1 or not re.fullmatch("[a-z0-9_]+[-a-z0-9_.]*", targets[0]):
        raise ValueError(f"invalid target in {pack}")
    target = targets[0]
    destination = pack / "packages"
    destination.mkdir(exist_ok=True)
    for name, (source, edition, dependencies, compatible) in packages.items():
        if installed != version and installed not in compatible:
            raise ValueError(f"{name} does not support SDK version {installed}")
        output = destination / f"lib{name}.rlib"
        relative = output.relative_to(pack).as_posix()
        if output.exists() or any(line.endswith("  " + relative) for line in lines):
            raise ValueError(f"{name} already installed in {pack}")
        args = [compiler, "--edition", edition, "--target", target, "--crate-type", "rlib",
                "--crate-name", name, "-C", "opt-level=2", "-L", pack, "-L", pack / "stdlib-deps"]
        if "target-std" in lines:
            # The driver and rustc stay on the host. An exported pack carries
            # the foreign target's standard library, even on a native-only kit.
            root = pack / "target-std"
            libs = root / "lib/rustlib" / target / "lib"
            if not any(p.is_file() for p in libs.glob("libstd-*.rlib")):
                raise ValueError(f"missing target standard library in {libs}")
            args.extend(["--sysroot", root])
        for dep in dependencies:
            args.extend(["--extern", f"{dep}={library(pack, dep)}"])
        subprocess.run([*args, source, "-o", output], check=True)
        with output.open("rb") as file:
            digest = hashlib.file_digest(file, "sha256").hexdigest()
        lines.append(f"{digest}  {relative}")
        print(f"{target} {name} {digest}")
    manifest.write_text("\n".join(lines) + "\n", encoding="utf-8")


def prepare(sdk, output, names, *, sdk_root=None):
    sdk = sdk.resolve(strict=True)
    source = sdk if sdk_root is None else sdk_root.resolve(strict=True)
    output = output.absolute()
    if (output.exists() or output.is_symlink() or output.resolve().is_relative_to(sdk)
            or output.resolve().is_relative_to(source)):
        raise ValueError("choose a new output directory outside the original SDK and target packs")
    packages = {name: package(name) for name in names}
    if not packages or len(packages) != len(names):
        raise ValueError("select one or more distinct packages")
    driver = sdk / ("rustv1" + SUFFIX)
    if not driver.is_file():
        raise ValueError(f"missing portable driver in {sdk}")
    if sdk_root is not None:
        # Validate the host, compiler and SDK version before copying an export.
        subprocess.run([driver, "targets", "--sdk-root", source], check=True, stdout=subprocess.DEVNULL)
    compiler = sdk / "toolchain/rust/bin" / ("rustc" + SUFFIX) if (sdk / "toolchain").is_dir() else "rustc"
    identity = subprocess.check_output([compiler, "-vV"], text=True).splitlines()
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".extended-", dir=output.parent) as directory:
        stage = Path(directory) / "kit"
        shutil.copytree(source, stage)
        root = stage / "targets" if sdk_root is None and (stage / "targets").is_dir() else stage
        # Like rustv targets, skip component notices beside the actual packs.
        packs = [root] if (root / "sdk.version").is_file() else sorted(
            p for p in root.iterdir() if (p / "sdk.version").is_file())
        if not packs:
            raise ValueError("empty portable SDK")
        for pack in packs:
            extend(pack, compiler, identity, packages)
        stage.rename(output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", required=True, type=Path, help="host SDK with the matching compiler")
    parser.add_argument("--sdk-root", type=Path,
                        help="copy and extend these external packs instead of the host SDK")
    parser.add_argument("--package", required=True, action="append", metavar="NAME")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    try:
        prepare(args.sdk, args.output, args.package, sdk_root=args.sdk_root)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
