# SPDX-License-Identifier: GPL-3.0-only
"""Check the direct player inputs and packaging without modifying the real SDK."""
from pathlib import Path
import os
import sys
from tempfile import TemporaryDirectory
import tomllib
from unittest import TestCase, mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import build_web_frontend as wasm
import docs_licenses as licenses

checks = TestCase()
with TemporaryDirectory(dir=wasm.BUILD) as work:
    root = Path(work)
    with mock.patch.object(wasm, "ROOT", root):
        for package in ("playground", "web/console", "web"):
            folder = root / package
            folder.mkdir(parents=True, exist_ok=True)
            manifest = folder / "Cargo.toml"
            lock = folder / "Cargo.lock"
            for path in (manifest, lock):
                path.write_bytes((ROOT / package / path.name).read_bytes())
            wasm.worker_inputs(package)
            with mock.patch.object(licenses.subprocess, "check_output", side_effect=AssertionError("Cargo invoked")):
                checks.assertEqual(licenses.dependency_notices(package, True), [])
            before = manifest.read_text()
            manifest.write_text(before + '\n[dependencies.extra]\nversion = "1"\n')
            with checks.assertRaisesRegex(ValueError, "unexpected browser build dependencies"):
                wasm.worker_inputs(package)
            manifest.write_text(before)
            before = lock.read_text()
            name = tomllib.loads(manifest.read_text())["package"]["name"]
            lock.write_text(before.replace(f'name = "{name}"', 'name = "wrong"'))
            with checks.assertRaisesRegex(ValueError, "unexpected browser build dependencies"):
                licenses.dependency_notices(package, True)
            lock.write_text(before)
            wasm.worker_inputs(package)
        checks.assertFalse((root / "build/registry").exists())

manifest = tomllib.loads((wasm.BUILD / "lantern-web-src/Cargo.toml").read_text())
if manifest["package"].get("metadata", {}).get("rustv", {}).get("worker-builder") == 1:
    target = wasm.BUILD / "lantern-local/lantern-web/lib"
    checks.assertEqual({file.name for file in target.iterdir()}, {
        "liblantern_engine.rlib", "libsdl3_sys.rlib", "librustv_web.rlib"
    })
    prefix = os.fsencode(ROOT)
    for library in target.iterdir():
        if prefix in library.read_bytes():
            raise AssertionError(f"local source path in {library.name}")
    print("Checked three worker libraries and rejected inconsistent direct build inputs")
else:
    print("Checked worker sources for a compatibility build")
