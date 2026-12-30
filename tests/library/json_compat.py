# SPDX-License-Identifier: GPL-3.0-only
"""Compare the installed JSON host with the separately pinned Gitbox reference."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[2]
LOCK = ROOT / "ports/gitbox/compat/Cargo.lock"
CONFIG = ROOT / "build/vendor.toml"
SUFFIX = ".exe" if os.name == "nt" else ""


def packages(path):
    rows = tomllib.loads(path.read_text(encoding="utf-8"))["package"]
    return {(p["name"], p["version"]): p["checksum"] for p in rows if "source" in p}


def reference(work):
    # Work in a separate workspace. The SDK patches must never apply here.
    pins = packages(LOCK)
    versions = {name: version for name, version in pins if name in ("serde", "serde_json")}
    (work / "empty.rs").touch()
    (work / "Cargo.toml").write_text(f"""
[workspace]
[package]
name = "json_wire_reference"
version = "0.0.0"
edition = "2021"
publish = false
[lib]
path = "empty.rs"
[dependencies]
serde = {{ version = "={versions['serde']}", features = ["derive", "rc"] }}
serde_json = {{ version = "={versions['serde_json']}", features = ["float_roundtrip", "raw_value"] }}
""", encoding="utf-8")
    shutil.copyfile(LOCK, work / "Cargo.lock")
    command = ["cargo", "build", "--offline", "--config", CONFIG, "--target-dir", work / "target",
               "-p", "serde", "-p", "serde_json", "--message-format=json-render-diagnostics"]
    records = subprocess.check_output(command, cwd=work, text=True, timeout=600)
    selected = packages(work / "Cargo.lock")
    assert selected and selected.items() <= pins.items()
    libraries, directories = {}, set()
    for event in map(json.loads, records.splitlines()):
        if event["reason"] != "compiler-artifact":
            continue
        name = event["target"]["name"]
        for path in map(Path, event["filenames"]):
            if path.suffix == ".rlib" or "proc-macro" in event["target"]["kind"]:
                directories.add(path.parent)
            if name in versions and path.suffix == ".rlib":
                libraries[name] = path
    assert libraries.keys() == versions.keys()
    return libraries, sorted(directories)


def exercise(work, name, libraries, paths):
    binary = work / (name + SUFFIX)
    options = ["rustc", "--edition=2021", work / "program.rs", "-o", binary]
    for crate, library in libraries.items():
        options.extend(("--extern", f"{crate}={library}"))
    for path in paths:
        options.extend(("-L", f"dependency={path}"))
    subprocess.run(options, cwd=work, check=True, timeout=240)
    return subprocess.check_output([binary], cwd=work, timeout=600)


def compare(sdk, work):
    source = ROOT / "tests/programs/formats/json_host.rv"
    program = subprocess.check_output([sdk / ("rustv1" + SUFFIX), "project", "lower", source], timeout=90)
    (work / "program.rs").write_bytes(program)
    entries = dict(line.split() for line in (sdk / "packages/host-libraries.txt").read_text().splitlines())
    deps = sdk / "stdlib-deps"
    host = {name: deps / entries[name] for name in ("serde", "serde_json")}
    actual = exercise(work, "host", host, [deps])
    expected = exercise(work, "reference", *reference(work))
    if expected != actual:
        at = next((i for i, (a, b) in enumerate(zip(actual, expected)) if a != b), min(len(expected), len(actual)))
        raise AssertionError(f"JSON mismatch at byte {at}, got {actual[at:at+48]!r}, expected {expected[at:at+48]!r}")
    print(f"Matched {len(actual)} bytes for 16,384 records and 17 stream cases")


if __name__ == "__main__":
    for folder in sys.argv[1:] or [ROOT / "build/serde-sdk"]:
        with tempfile.TemporaryDirectory(dir=ROOT / "build") as temporary:
            compare(Path(folder).resolve(), Path(temporary))
