# SPDX-License-Identifier: GPL-3.0-only
"""Validate SDK package selection and a synthetic release manifest, without publishing."""

import json
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import unittest
from unittest.mock import patch
import zipfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))

import build_http_component
import build_portable_sdk
import check_staged_sdk
from docs_api import SDK_PACKAGES
from docs_guides import GROUPS
from package_portable_release import extras, inspect_kit, sha256, studio_mcp_digest
from sdk_packages import GUIDES, PORTABLE, RELEASE, WORKSPACE, declarations, publish_dependencies


class PackageList(unittest.TestCase):
    def test_dependency_rebuild_retires_only_previous_generated_libraries(self):
        with tempfile.TemporaryDirectory() as folder:
            sdk = Path(folder)
            deps = sdk / "stdlib-deps"
            deps.mkdir()
            current = "libactive-0000000000000001.rlib"
            retired = ["libold-abcdef0123456789.rlib", "libmacro-0123456789abcdef.so",
                       "libmacro-0123456789abcdef.dylib", "macro-0123456789abcdef.dll"]
            unlisted = "libother-0000000000000000.rlib"
            keep = ["libcustom.rlib", "libunhashed-local.rlib", "libnotes-0000000000000000.txt"]
            for name in [current, unlisted, *retired, *keep]:
                (deps / name).touch()
            outside = sdk / "liboutside-0000000000000001.rlib"
            outside.touch()
            before = [str(Path("stdlib-deps") / name) for name in [current, *retired, *keep]]
            before += [str(outside), "stdlib-deps/../" + outside.name]
            if os.name != "nt":
                linked = deps / "liblinked-0000000000000000.rlib"
                linked.symlink_to(outside)
                before.append(str(linked.relative_to(sdk)))
                keep.append(linked.name)
            publish_dependencies(sdk, before)
            self.assertTrue(all((deps / name).exists() for name in retired))
            active = str(Path("stdlib-deps") / current)
            publish_dependencies(sdk, [active, active])
            self.assertEqual((sdk / "sdk-deps.list").read_text().splitlines(), [active])
            self.assertEqual({p.name for p in deps.iterdir()}, {current, unlisted, *keep})
            self.assertTrue(outside.is_file())

    @unittest.skipIf(os.name == "nt", "directory links can require Windows privileges")
    def test_dependency_rebuild_preserves_a_linked_directory(self):
        with tempfile.TemporaryDirectory() as folder:
            sdk = Path(folder)
            shared = sdk / "shared"
            shared.mkdir()
            (sdk / "stdlib-deps").symlink_to(shared, target_is_directory=True)
            library = shared / "libexternal-0123456789abcdef.rlib"
            library.touch()
            publish_dependencies(sdk, ["stdlib-deps/" + library.name])
            publish_dependencies(sdk, [])
            self.assertTrue(library.is_file())

    def test_tokio_macros_remain_opt_in_for_rust_hosts(self):
        paths = ("Cargo.toml", "modules/Cargo.toml", "packages/local_http/Cargo.toml")
        for path in paths:
            config = tomllib.loads((ROOT / "stdlib" / path).read_text())
            if path == "packages/local_http/Cargo.toml":
                for table in ("dependencies", "dev-dependencies", "build-dependencies"):
                    self.assertNotIn("tokio", config.get(table, {}), (path, table))
            else:
                requested = config["dependencies"]["tokio"]["features"]
                self.assertNotIn("macros", requested, path)
                self.assertNotIn("net", requested, path)
                self.assertNotIn("test-util", requested, path)
                self.assertTrue(config["dependencies"]["tokio"]["optional"], path)
                if path == "Cargo.toml":
                    self.assertEqual(config["features"]["default"], ["standalone-runtime"])
                    self.assertEqual(config["dev-dependencies"]["tokio"]["features"], ["test-util"])
                else:
                    self.assertNotIn("tokio", config.get("dev-dependencies", {}), path)
            for name, features in config.get("features", {}).items():
                self.assertNotIn("tokio/net", features, (path, name))
                if path == "modules/Cargo.toml" and name == "portable-data":
                    self.assertIn("tokio/macros", features)
                else:
                    self.assertNotIn("tokio/macros", features, (path, name))

    def test_full_and_optional_clients_share_the_host_transport(self):
        manifest = tomllib.loads((ROOT / "stdlib/modules/Cargo.toml").read_text())
        self.assertEqual(manifest["features"]["portable-http"], [])
        self.assertNotIn("portable-http", manifest["features"]["full"])
        locked = tomllib.loads((ROOT / "stdlib/Cargo.lock").read_text())["package"]
        self.assertFalse({"reqwest", "hyper", "rustls-platform-verifier", "rustls-platform-verifier-android"}
                         & {p["name"] for p in locked})
        self.assertFalse(any("source" in p for p in locked))
        self.assertNotIn("rustls", {p["name"] for p in locked})
        self.assertEqual(manifest["dependencies"]["rustv_tls"], {"path": "../tls_sessions"})

    def test_windows_http_reuses_the_kit_runtime_and_rustv_tls(self):
        for arch in ("x86_64", "aarch64"):
            with self.subTest(arch=arch), tempfile.TemporaryDirectory() as directory:
                root = Path(directory).resolve()
                kit = root / "kit"
                kit.mkdir()
                stage = root / "http"
                stage.mkdir()
                host = arch + "-pc-windows-msvc"
                generated = root / "portable-generated" / host
                generated.mkdir(parents=True)
                (generated / "scanner.rs").touch()
                artifacts = root / "portable-target" / host / "debug/deps"
                artifacts.mkdir(parents=True)
                events = []
                for name in ("rustv_std", "rustv_modules", "tokio", "rustv_tls"):
                    file = artifacts / f"lib{name}-one.rlib"
                    file.touch()
                    events.append(dict(reason="compiler-artifact", target=dict(name=name),
                                       filenames=[file], manifest_path=ROOT / "stdlib/Cargo.toml"))
                with patch.object(build_portable_sdk, "BUILD", root), \
                     patch.object(build_portable_sdk, "cargo_events", return_value=events) as build:
                    build_portable_sdk.install_libraries(kit, host, {}, (), data_libs=True)
                base = kit / "stdlib-deps"
                self.assertNotIn("rustv_modules/portable-http", build.call_args.args)
                self.assertTrue((base / "libtokio-one.rlib").is_file())
                self.assertTrue((base / "librustv_tls-one.rlib").is_file())
                self.assertFalse((base / "librustls_platform_verifier-one.rlib").exists())
                (kit / "sdk.version").write_text("data-libs\n", encoding="utf-8")
                with patch.object(build_http_component, "BUILD", root), \
                     patch.object(build_http_component, "cargo_events", return_value=events):
                    build_http_component.libraries(kit, host, stage)
                self.assertFalse(list((stage / "deps").iterdir()))

    def test_http_client_for_a_native_kit_does_not_add_a_runtime(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            host = "x86_64-unknown-linux-gnu"
            generated = root / "portable-generated" / host
            generated.mkdir(parents=True)
            (generated / "scanner.rs").touch()
            (root / "sdk.version").write_text("portable\n", encoding="utf-8")
            (root / "stdlib-deps").mkdir()
            artifacts = root / "portable-target" / host / "debug/deps"
            artifacts.mkdir(parents=True)
            events = []
            for name in ("rustv_tls", "tokio"):
                file = artifacts / f"lib{name}-kit.rlib"
                file.touch()
                events.append(dict(reason="compiler-artifact", target=dict(name=name), filenames=[file]))
            with patch.object(build_http_component, "BUILD", root), \
                 patch.object(build_http_component, "cargo_events", return_value=events[:-1]) as build:
                added = build_http_component.libraries(root, host, root)
                self.assertEqual(set(added), {"rustv_tls"})
                self.assertNotIn("rustv_modules/portable-data", build.call_args.args)
                self.assertNotIn("rustv_modules/portable-http", build.call_args.args)
                self.assertFalse(list((root / "deps").glob("libtokio-*.rlib")))
                (root / "second").mkdir()
                build.return_value = events
                with self.assertRaisesRegex(ValueError, "unexpected Tokio"):
                    build_http_component.libraries(root, host, root / "second")

    def test_unix_http_uses_the_existing_rustv_tls(self):
        for host in ("x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu",
                     "x86_64-apple-darwin", "aarch64-apple-darwin"):
            with self.subTest(host=host), tempfile.TemporaryDirectory() as directory:
                root = Path(directory).resolve()
                generated = root / "portable-generated" / host
                generated.mkdir(parents=True)
                (generated / "scanner.rs").touch()
                (root / "sdk.version").write_text("portable\n", encoding="utf-8")
                (root / "stdlib-deps").mkdir()
                artifacts = root / "portable-target" / host / "debug/deps"
                artifacts.mkdir(parents=True)
                path = artifacts / "librustv_tls-base.rlib"
                path.touch()
                (root / "stdlib-deps" / path.name).touch()
                event = dict(reason="compiler-artifact", target=dict(name="rustv_tls"), filenames=[path])
                with patch.object(build_http_component, "BUILD", root), \
                     patch.object(build_http_component, "cargo_events", return_value=[event]):
                    self.assertEqual(build_http_component.libraries(root, host, root), {"rustv_tls": path})
                    self.assertFalse(list((root / "deps").iterdir()))

    def test_http_keeps_base_features_and_rejects_a_second_runtime(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory).resolve()
            host = "aarch64-apple-darwin"
            generated = root / "portable-generated" / host
            generated.mkdir(parents=True)
            (generated / "scanner.rs").touch()
            base = root / "stdlib-deps"
            base.mkdir()
            (base / "libtokio-base.rlib").touch()
            (root / "sdk.version").write_text("data-libs\n", encoding="utf-8")
            other = root / "portable-target" / host / "debug/deps/libtokio-other.rlib"
            event = dict(reason="compiler-artifact", target=dict(name="tokio"), filenames=[other])
            with patch.object(build_http_component, "BUILD", root), \
                 patch.object(build_http_component, "cargo_events", return_value=[event]) as build:
                with self.assertRaisesRegex(ValueError, "libtokio-other.*libtokio-base"):
                    build_http_component.libraries(root, host, root)
            self.assertNotIn("rustv_modules/portable-http", build.call_args.args)
            for feature in ("graphics", "portable-data"):
                self.assertIn(f"rustv_modules/{feature}", build.call_args.args)
            self.assertNotIn("rustv_modules/portable-zip", build.call_args.args)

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
            with self.assertRaisesRegex(ValueError, "rustv-ide"):
                inspect_kit(kit, target, studio=True)
            (kit / "rustv-ide").touch()
            worker = kit / "rustv-mcp"
            receipt = kit / "rustv-mcp.sha256"
            with self.assertRaisesRegex(ValueError, "missing rustv-mcp"):
                inspect_kit(kit, target, studio=True)
            worker.write_bytes(b"SDK process")
            worker.chmod(0o755)
            with self.assertRaisesRegex(ValueError, "missing rustv-mcp.sha256"):
                inspect_kit(kit, target, studio=True)
            receipt.write_bytes(studio_mcp_digest(worker))
            self.assertEqual(inspect_kit(kit, target, studio=True), version)
            worker.write_bytes(b"changed process")
            with self.assertRaisesRegex(ValueError, "invalid rustv-mcp"):
                inspect_kit(kit, target, studio=True)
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
