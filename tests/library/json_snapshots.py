# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the full SDK's compressed JSON visitors through a native host."""
import os
from pathlib import Path
import subprocess
import sys
import tomllib
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def probe(sdk, work):
    hosts = (sdk / "packages/host-libraries.txt").read_text().splitlines()
    entries = dict(line.split() for line in hosts)
    app = work / ("snapshots.exe" if os.name == "nt" else "snapshots")
    driver = sdk / ("rustv1.exe" if os.name == "nt" else "rustv1")
    for name in ("record_wire_host", "replay_reference", "replay_json", "json_snapshots"):
        probe = ROOT / "tests/programs/formats" / (name + ".rv")
        (work / (name + ".rs")).write_bytes(subprocess.check_output(
            [driver, "project", "lower", probe], timeout=90))
    for source in ("replay_format.rs", "replay_keys.rs"):
        (work / source).write_bytes((ROOT / "build/visual" / source).read_bytes())
    command = ["rustc", "--edition=2021", work / "json_snapshots.rs",
               "-o", app, "-L", f"dependency={sdk}", "-L", f"dependency={sdk / 'stdlib-deps'}"]
    for name in ("rustv_modules", "rustv_std"):
        command.extend(["--extern", f"{name}={sdk / f'lib{name}.rlib'}"])
    for name in ("serde", "serde_json"):
        command.extend(["--extern", f"{name}={sdk / 'stdlib-deps' / entries[name]}"])
    records = work / "records.rs"
    subprocess.run([driver, "emit-module", ROOT / "tests/programs/formats/record_wire.rv", "-o", records],
                   check=True, timeout=60)
    subprocess.run(command, env={**os.environ, "RUSTV_RECORDS": str(records)}, check=True, timeout=180)
    subprocess.run([app], cwd=work, check=True, timeout=180)


# The playground and both compiled web targets exchange messages through RustV. Native
# callers can still request serde_json via --data-libs.
for project in ("web", "web/console", "playground"):
    lock = tomllib.loads((ROOT / project / "Cargo.lock").read_text(encoding="utf-8"))
    excluded = {"serde", "serde_core", "serde_derive", "serde_json", "itoa", "zmij"}
    if project == "playground":
        excluded.add("memchr")
    assert not {p["name"] for p in lock["package"]} & excluded, project


for folder in sys.argv[1:] or [ROOT / "build/serde-sdk"]:
    with tempfile.TemporaryDirectory() as directory:
        probe(Path(folder).resolve(), Path(directory))
    print("Checked host record fields, Lantern replays, JSON output, raw values, split tokens and bounded snapshots")
