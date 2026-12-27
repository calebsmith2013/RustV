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
    with mock.patch.object(wasm, "BUILD", root):
        source = wasm.worker_provider()
        checks.assertEqual(source, wasm.worker_provider())
        with mock.patch.object(licenses.subprocess, "check_output", side_effect=AssertionError("Cargo invoked")):
            notices = licenses.dependency_notices("playground", None)
        locked = tomllib.loads((ROOT / "playground/Cargo.lock").read_text())["package"]
        checks.assertEqual({(p["name"], p["version"]) for p in notices},
                           {(p["name"], p["version"]) for p in locked if "checksum" in p})
        for item in notices:
            checks.assertTrue(item["manifest_path"].is_relative_to(root / "registry"))
        # Changes in the local unpacked copy must not bypass the locked digest.
        entry = source / "src/lib.rs"
        original = entry.read_bytes()
        entry.write_bytes(original + b"\n")
        with checks.assertRaisesRegex(ValueError, "modified SDK source file"):
            wasm.worker_provider()
        entry.write_bytes(original)
        (source / "unexpected.rs").touch()
        with checks.assertRaisesRegex(ValueError, "unexpected SDK source file"):
            wasm.worker_provider()
        (source / "unexpected.rs").unlink()
        # Vary each browser lock independently with the other two intact.
        locks = []
        for package in ("playground", "web", "web/console"):
            (root / package).mkdir(parents=True)
            lock = root / package / "Cargo.lock"
            lock.write_bytes((ROOT / package / "Cargo.lock").read_bytes())
            locks.append(lock)
        with mock.patch.object(wasm, "ROOT", root):
            checks.assertEqual(source, wasm.worker_provider())
            pin = 'name = "constant_time_eq"\nversion = "0.6.2"'
            for lock in locks:
                before = lock.read_text()
                checks.assertEqual(before.count(pin), 1)
                lock.write_text(before.replace(pin, pin.replace("0.6.2", "0.6.3")))
                with checks.assertRaisesRegex(ValueError, "same locked comparison"):
                    wasm.worker_provider()
                lock.write_text(before)
                checks.assertEqual(source, wasm.worker_provider())
        checks.assertEqual(source, wasm.worker_provider())

manifest = tomllib.loads((wasm.BUILD / "lantern-web-src/Cargo.toml").read_text())
if manifest["package"].get("metadata", {}).get("rustv", {}).get("worker-builder") == 1:
    target = wasm.BUILD / "lantern-local/lantern-web/lib"
    checks.assertEqual({file.name for file in target.iterdir()}, {
        "liblantern_engine.rlib", "libsdl3_sys.rlib", "librustv_web.rlib", "libconstant_time_eq.rlib"
    })
    prefix = os.fsencode(ROOT)
    for library in target.iterdir():
        if prefix in library.read_bytes():
            raise AssertionError(f"local source path in {library.name}")
    print("Checked four worker libraries and rejected modified or inconsistent worker sources")
else:
    print("Checked worker sources for a compatibility build")
