# SPDX-License-Identifier: GPL-3.0-only
"""Compare command-line exercise projects with the installed manual and offline ZIPs."""
from pathlib import Path
import json
import os
import subprocess
import sys
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
suffix = ".exe" if os.name == "nt" else ""
sdk = Path(os.environ.get("RUSTV_DOCS_SDK", ROOT / "build"))
driver = (Path(sys.argv[1]) if len(sys.argv) > 1 else sdk / ("rustv1" + suffix)).resolve()
site = Path(os.environ.get("RUSTV_DOCS", ROOT / "build/site")).resolve()
catalog = (site / "compiled/manual.js").read_text(encoding="utf-8")
manual = json.loads(catalog.split(" = ", 1)[1].strip().removesuffix(";"))
exercises = [item for item in manual["lessons"] if item.get("checks")]
assert exercises


def new(work, *args, error=None, docs=site):
    result = subprocess.run([driver, "new", "--exercise", *args], cwd=work, capture_output=True,
                            env=dict(os.environ, RUSTV_DOCS=str(docs)), encoding="utf-8", timeout=30)
    if error:
        assert result.returncode and error in result.stderr, result
    else:
        assert result.returncode == 0, result
    return result.stdout


with tempfile.TemporaryDirectory(prefix="RustV lesson ") as tmp:
    work = Path(tmp)
    assert "--exercise NAME" in subprocess.check_output([driver, "--help"], text=True, timeout=30)
    listing = new(work, "--list")
    assert [row.split()[0] for row in listing.splitlines()] == [item["id"] for item in exercises]
    for lesson in exercises:
        key, checks = lesson["id"], lesson["checks"]
        project = work / ("local " + key)
        new(work, key, project)
        assert (project / "RustV.toml").is_file()
        instructions = (project / "README.md").read_text(encoding="utf-8")
        for text in (lesson["title"], lesson["challenge"], checks["hint"], "rustv test"):
            assert text in instructions, key
        with zipfile.ZipFile(site / f"read/programs/{key}-tests.zip") as zip_file:
            assert (project / "main.rv").read_bytes() == zip_file.read("main.rv"), key
            assert (project / "tests/exercise.rv").read_bytes() == zip_file.read(f"tests/{checks['name']}.rv"), key
        found = subprocess.check_output([driver, "test", "--list"], cwd=project, text=True, timeout=30)
        assert found.count("test_" + checks["name"] + "_") == len(checks["cases"]), found
        new(work, key, project, error="cannot create")
    new(work, "faers", "unused", error="did you mean")
    new(work, "hello", "unused", error="unknown exercise")
    new(work, "fares", error="usage:")
    new(work, "--list", "unused", error="usage:")
    new(work, "fares", "unused", docs=work / "missing", error="RUSTV_DOCS")

    compiled = work / "site/compiled"
    compiled.mkdir(parents=True)
    fake = compiled / "manual.js"
    fake.write_text('const MANUAL = {"version":"0.0.0","lessons":[]};', encoding="utf-8")
    new(work, "fares", "unused", docs=compiled.parent, error="RUSTV_DOCS")
    fake.write_text("throw Error('untrusted data')", encoding="utf-8")
    new(work, "fares", "unused", docs=compiled.parent, error="invalid manual")
    assert not (work / "unused").exists()

    occupied = work / "occupied"
    occupied.mkdir()
    (occupied / "main.rv").write_bytes(b"keep")
    new(work, "fares", occupied, error="cannot create")
    assert list(occupied.iterdir()) == [occupied / "main.rv"]
    assert (occupied / "main.rv").read_bytes() == b"keep"
    if os.name != "nt":
        linked = work / "linked"
        linked.mkdir()
        (linked / "tests").symlink_to(occupied, target_is_directory=True)
        new(work, "fares", linked, error="cannot create")
        assert list(occupied.iterdir()) == [occupied / "main.rv"]
        assert list(linked.iterdir()) == [linked / "tests"]

print(driver.name, len(exercises), "offline exercise projects match the manual, including collision checks")
