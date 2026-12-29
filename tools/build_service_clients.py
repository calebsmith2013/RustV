# SPDX-License-Identifier: GPL-3.0-only
"""Build a separate host SDK with selectable, locked protocol clients."""
from pathlib import Path
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
SOURCE = ROOT / "stdlib/service_clients"
CLIENTS = tomllib.loads((SOURCE / "Cargo.toml").read_text())["workspace"]["members"]
SDK = BUILD / "clients-sdk"


def lower(source, output):
    code = subprocess.check_output([BUILD / "rustv-native", source])
    if not output.exists() or output.read_bytes() != code:
        output.write_bytes(code)


def compile_clients():
    for name in CLIENTS:
        lower(SOURCE / name / "lib.rv", BUILD / f"pkg_{name}.rs")
    # Explicit host targeting keeps build scripts and their dependencies
    # out of the consumer's library search path.
    version = subprocess.check_output(["rustc", "-vV"], text=True)
    host = next(line.split()[1] for line in version.splitlines() if line.startswith("host:"))
    target = BUILD / "service-clients"
    cmd = [
        "cargo", "build", "--workspace", "--locked", "--message-format=json-render-diagnostics",
        "--manifest-path", SOURCE / "Cargo.toml", "--target-dir", target, "--target", host,
    ]
    output = subprocess.check_output(cmd, text=True, env=dict(os.environ, RUSTV_CORE_DIR=str(BUILD)))
    artifacts = {}
    for line in output.splitlines():
        event = json.loads(line)
        if event["reason"] != "compiler-artifact":
            continue
        name = event["target"]["name"]
        for file in map(Path, event["filenames"]):
            library = file.suffix == ".rlib" and file.is_relative_to(target / host)
            macro = "proc-macro" in event["target"]["kind"] and file.suffix in (".so", ".dylib", ".dll")
            if not (library or macro):
                continue
            if name in CLIENTS and Path(event["manifest_path"]).parent == SOURCE / name:
                dest = Path("packages") / f"lib{name}.rlib"
            else:
                dest = Path("stdlib-deps") / file.name
            if dest in artifacts and artifacts[dest] != file:
                raise ValueError(f"multiple artifacts for {dest}")
            artifacts[dest] = file
    for name in CLIENTS:
        if Path(f"packages/lib{name}.rlib") not in artifacts:
            raise ValueError(f"missing SDK client {name}")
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
