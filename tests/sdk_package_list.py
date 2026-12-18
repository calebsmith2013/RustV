# SPDX-License-Identifier: GPL-3.0-only
"""Validate SDK package selection and a synthetic release manifest, without publishing."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))

import check_staged_sdk
from docs_api import SDK_PACKAGES
from docs_guides import GROUPS
from package_portable_release import extras, inspect_kit, sha256
from sdk_packages import GUIDES, PORTABLE, RELEASE, WORKSPACE, declarations


class PackageList(unittest.TestCase):
    def test_lesson_runtime_uses_only_its_declared_files(self):
        with tempfile.TemporaryDirectory() as directory:
            work = Path(directory).resolve()
            sdk = work / "SDK with spaces"
            sources = sdk / "docs/tutorials"
            fixture = Path("tests/fixtures/greeting.txt")
            original = sources / fixture
            original.parent.mkdir(parents=True)
            original.write_bytes(b"hello")
            (sources / "sample.rv").touch()
            (sources / "lessons.json").write_text(json.dumps([
                dict(id="test-a-sign", path="docs/tutorials/sample.rv", assets=[str(fixture)], output="HELLO\n"),
                dict(id="names", path="docs/tutorials/sample.rv", output="ready\n"),
            ]))
            runs = []

            def run(command, *, cwd, **kwargs):
                if command[0] == sdk / "rustv1":
                    return subprocess.CompletedProcess(command, 0)
                project = Path(cwd)
                self.assertFalse(project.is_relative_to(sdk))
                self.assertFalse((project / "sample.rv").exists())
                current = project / fixture
                if not runs:
                    self.assertEqual(current.read_bytes(), b"hello")
                    current.write_bytes(b"edited")
                    result = b"HELLO\n"
                else:
                    self.assertFalse(current.exists())
                    result = b"ready\n"
                runs.append(project)
                return subprocess.CompletedProcess(command, 0, result, b"")

            with patch.object(check_staged_sdk.subprocess, "run", run):
                check_staged_sdk.check_lessons(sdk, work, all_lessons=False)
            self.assertEqual(len(runs), 2)
            self.assertTrue(all(not project.exists() for project in runs))
            self.assertEqual(original.read_bytes(), b"hello")

    def test_lesson_assets_require_project_relative_paths(self):
        with tempfile.TemporaryDirectory() as directory:
            work = Path(directory).resolve()
            sources = work / "docs/tutorials"
            sources.mkdir(parents=True)
            source = sources / "sample.rv"
            source.touch()
            for name in (str(source), "../tutorials/sample.rv"):
                lesson = dict(id="names", path="docs/tutorials/sample.rv", assets=[name])
                (sources / "lessons.json").write_text(json.dumps([lesson]))
                with self.subTest(name=name), self.assertRaisesRegex(ValueError, "unexpected lesson asset"):
                    check_staged_sdk.check_lessons(work, work, all_lessons=True)

    def test_archive_check_location(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            scratch = root / "test copy"
            scratch.mkdir()
            package = root / "kit.tar.gz"
            with tarfile.open(package, "w:gz") as archive:
                archive.add(ROOT / "VERSION", "VERSION")
            for setting, expected in (("", root), (str(scratch), scratch)):
                with self.subTest(setting=setting), patch.dict(os.environ, TMPDIR=setting):
                    def inspect(sdk, work):
                        self.assertEqual(work.parent, expected)
                        self.assertEqual((sdk / "VERSION").read_bytes(), (ROOT / "VERSION").read_bytes())

                    with patch.object(check_staged_sdk, "check_sdk", inspect), \
                         patch.object(check_staged_sdk, "check_lessons") as lessons:
                        check_staged_sdk.check_package(package)
                        lessons.assert_called_once()
                        self.assertFalse(lessons.call_args.args[1].exists())
                    self.assertTrue(package.is_file())

    def test_in_tree(self):
        self.assertTrue({"clock_metrics", "directory_reader", "file_metadata", "host_metrics", "local_http", "pressure_metrics",
                         "sqlite", "volume_metrics", "windows_metrics"} <= RELEASE <= PORTABLE)
        self.assertIn("gitbox_storage", WORKSPACE)
        self.assertNotIn("gitbox_storage", PORTABLE)
        self.assertEqual(set(SDK_PACKAGES), set(GUIDES))
        for name, category in GUIDES.items():
            self.assertEqual(GROUPS[category].count(name), 1)

    def test_release_requires_an_explicit_portable_declaration(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            path = root / "sample/Cargo.toml"
            path.parent.mkdir()
            base = '[package]\nname="sample"\n[package.metadata.rustv]\n'
            path.write_text(base + 'portable=true\n', encoding="utf-8")
            self.assertEqual(dict(declarations(root)), {"sample": {"portable": True}})
            for bad in ('release=true', 'portable="true"', 'guide=""', 'release=42',
                        'portable=true\n[lib]\nname="other"'):
                path.write_text(base + bad + "\n", encoding="utf-8")
                with self.assertRaises(ValueError):
                    dict(declarations(root))

    def test_release_rejects_a_stale_playground(self):
        with tempfile.TemporaryDirectory() as directory:
            stage = Path(directory)
            manual = stage / "manual.zip"
            with zipfile.ZipFile(manual, "w") as archive:
                for name in ("index.html", "read/index.html", "compiled/manual.js", "compiled/compiler.js",
                             "compiled/worker.js", "compiled/player.js"):
                    archive.writestr(name, "")
                archive.writestr("compiled/playground.json", '{"version":"1.2.3-dev"}')
            with self.assertRaisesRegex(ValueError, "offline manual for RustV 1.2.3"):
                extras(stage, manual, "1.2.3", False)
            self.assertFalse((stage / "README.txt").exists())

    def test_kit_requires_every_selected_package_and_no_others(self):
        with tempfile.TemporaryDirectory() as directory:
            kit = Path(directory)
            target = "x86_64-unknown-linux-gnu"
            version = (ROOT / "VERSION").read_text().strip()
            (kit / "VERSION").write_text(version, encoding="utf-8")
            for exe in ("rustv0", "rustv1", "rustv", "rustv-import", "toolchain/rust/bin/rustc",
                        "toolchain/rust/bin/rustdoc", "toolchain/rust/bin/cargo"):
                (kit / exe).parent.mkdir(exist_ok=True, parents=True)
                (kit / exe).touch()
            fixed = ["librustv_std.rlib", "librustv_modules.rlib", "librustv_lantern.rlib",
                     "librustv_visual_check.rmeta", "librustv_visual_check.rlib"]
            (kit / "packages").mkdir()

            def manifest(names, *, data=True):
                lines = [f"host: {target}", f"target: {target}"]
                if data:
                    lines.append("data-libs")
                lines.append("portable")
                for name in fixed + [f"packages/lib{p}.rlib" for p in sorted(names)]:
                    file = kit / name
                    file.write_bytes(name.encode())
                    lines.append(f"{sha256(file)}  {name}")
                (kit / "sdk.version").write_text("\n".join(lines) + "\n", encoding="utf-8")

            manifest(RELEASE)
            self.assertEqual(inspect_kit(kit, target), version)
            manifest(RELEASE, data=False)
            with self.assertRaisesRegex(ValueError, "--data-libs"):
                inspect_kit(kit, target)
            for name in RELEASE:
                manifest(RELEASE - {name})
                with self.assertRaisesRegex(ValueError, "missing libraries"):
                    inspect_kit(kit, target)
            manifest(RELEASE | {"unexpected"})
            with self.assertRaisesRegex(ValueError, "unexpected"):
                inspect_kit(kit, target)


if __name__ == "__main__":
    unittest.main()
