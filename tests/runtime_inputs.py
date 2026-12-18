# SPDX-License-Identifier: GPL-3.0-only
"""Check the SDK builder's Zig trace reader without invoking a compiler."""

from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools"))
import platform_runtime as runtime
import build_portable_sdk as builder
import native_pack


class RuntimeInputs(unittest.TestCase):
    def test_import_libraries_use_verified_adapter_and_receiving_linker(self):
        manifest = self.cache / "sdk.version"
        manifest.write_text("prebuilt-runtime\n", encoding="utf-8")
        env = {}

        def select(flags):
            return native_pack.windows_imports(self.cache, self.cache, env, flags)

        self.assertEqual(select(""), [])
        host = "x86_64-unknown-linux-gnu"
        name = "dlltool" + runtime.SUFFIX
        manifest.write_text(f"host: {host}\n{'a' * 64}  runtime/{name}\n", encoding="utf-8")
        for flags in ("-Cdlltool=custom", "-C\x1fdlltool=my tool"):
            self.assertEqual(select(flags), [])
            self.assertEqual(env, {})
        with self.assertRaisesRegex(ValueError, "missing SDK linker"):
            select("")
        linker = self.cache / "toolchain/rust/lib/rustlib" / host / "bin" / ("rust-lld" + runtime.SUFFIX)
        linker.parent.mkdir(parents=True)
        linker.touch()
        self.assertEqual(select("-Cdebuginfo=0"), ["-C", "dlltool=" + str(self.cache / "runtime" / name)])
        self.assertEqual(env["RUSTV_PACK_DLL_LLD"], str(linker))

    def test_windows_resource_selection(self):
        manifest = self.cache / "sdk.version"
        environment = {"PATH": "user tools"}
        default = environment.copy()
        manifest.write_text("prebuilt-runtime\n", encoding="utf-8")
        native_pack.windows_resources(self.cache, environment)
        self.assertEqual(environment, default)
        manifest.write_text("".join(f"{'a' * 64}  runtime/{name}{runtime.SUFFIX}\n"
                                    for name in ("windres", "resinator")), encoding="utf-8")
        for key in ("RC", "RC_x86_64-pc-windows-gnu", "RC_x86_64_pc_windows_gnu"):
            override = {**default, key: "my rc"}
            native_pack.windows_resources(self.cache, override)
            self.assertEqual(override, {**default, key: "my rc"})
        native_pack.windows_resources(self.cache, environment)
        self.assertEqual(Path(environment["RC_x86_64_pc_windows_gnu"]),
                         self.cache / "runtime" / ("windres" + runtime.SUFFIX))

    def setUp(self):
        cache = tempfile.TemporaryDirectory(prefix="SDK cache (π) ")
        self.addCleanup(cache.cleanup)
        self.cache = Path(cache.name).resolve()
        self.obj = self.cache / "o" / ("a" * 32)
        self.obj.mkdir(parents=True)
        self.linux = runtime.LINUX_START | {f"lib{x}.so.5" for x in runtime.LINUX_LIBS}
        self.windows = runtime.WINDOWS_START | {f"{x}.lib" for x in runtime.WINDOWS_LIBS}

    def trace(self, names, windows=False):
        args = ["lld-link" if windows else "ld.lld"]
        for name in sorted(names):
            entry = self.obj / name
            entry.touch()
            args.append(str(entry))
        return " ".join(args)

    def test_linux(self):
        trace = "ld.lld earlier probe\n" + self.trace(self.linux | {"probe.o", "unexpected.a"})
        inputs = runtime.runtime_inputs(self.cache, trace, False)
        self.assertEqual(inputs["libc.so"], self.obj / "libc.so.5")
        self.assertEqual(inputs["libgcc_s.a"], self.obj / "libunwind.a")
        self.assertNotIn("libunwind.a", inputs)
        self.assertNotIn("unexpected.a", inputs)
        self.assertNotIn("probe.o", inputs)

    def test_pack_features_preserve_the_compiler_identity(self):
        target = "x86_64-unknown-linux-gnu"
        version = f"rustc test\nhost: {target}\n"
        for data in (False, True):
            for prebuilt in (False, True):
                with self.subTest(data=data, prebuilt=prebuilt):
                    builder.write_manifest(self.obj, target, version, data_libs=data, prebuilt=prebuilt)
                    lines = (self.obj / "sdk.version").read_text(encoding="utf-8").splitlines()
                    split = lines.index("target: " + target)
                    self.assertEqual(lines[:split], version.splitlines())
                    flags = lines[split + 1:lines.index("portable")]
                    self.assertEqual("data-libs" in flags, data)
                    self.assertEqual("prebuilt-runtime" in flags, prebuilt)

    def test_cross_linker_is_target_specific(self):
        from unittest.mock import patch
        host = "x86_64-apple-darwin"
        target = "aarch64-unknown-linux-gnu"
        driver = self.cache / "adapter"
        driver.touch()
        key = "CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER"
        env = {"RUSTV_PORTABLE_HOST": host}
        with patch.object(builder, "BUILD", self.cache):
            builder.install_zig_wrappers(self.obj, host, env, driver)
            self.assertNotIn("CARGO_TARGET_X86_64_APPLE_DARWIN_LINKER", env)
            builder.install_zig_wrappers(self.obj, target, env, driver)
            self.assertEqual(env[key], env["CC_aarch64_unknown_linux_gnu"])
            self.assertTrue(Path(env[key]).is_file())
            env[key] = "my-tool"
            builder.install_zig_wrappers(self.obj, target, env, driver)
            self.assertEqual(env[key], "my-tool")
            builder.install_zig_wrappers(self.obj, "aarch64-apple-darwin", env, driver)
            self.assertEqual(env["CARGO_TARGET_AARCH64_APPLE_DARWIN_LINKER"], "rust-lld")
            self.assertTrue(Path(env["CC_aarch64_apple_darwin"]).is_file())
            builder.install_zig_wrappers(self.obj, "x86_64-pc-windows-gnu", env, driver)
            self.assertEqual(env["CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER"],
                             env["CC_x86_64_pc_windows_gnu"])

    def test_arm64_linux_uses_lld_for_shared_libraries_and_apps(self):
        from unittest.mock import patch
        target = "aarch64-unknown-linux-gnu"
        host = "x86_64-unknown-linux-gnu"
        targets = {host, target, "x86_64-pc-windows-gnu"}
        self.assertEqual(builder.runtime_targets(targets, False), {target})
        self.assertEqual(builder.runtime_targets(targets, True), targets)
        key = "CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER"
        driver = self.cache / "adapter"
        driver.touch()
        env = {"RUSTV_PORTABLE_HOST": host}
        with (patch.object(builder, "BUILD", self.cache),
              patch.object(builder.subprocess, "check_output", return_value=str(self.cache))):
            builder.install_zig_wrappers(self.obj, target, env, driver, prebuilt=True)
            self.assertEqual(Path(env[key]).stem, "rust-lld")
            self.assertTrue(Path(env[key]).is_file())
            for tool in ("AR", "RANLIB"):
                path = Path(env[tool + "_aarch64_unknown_linux_gnu"])
                self.assertTrue(path.is_file())
                self.assertFalse((self.obj / path.name).exists())
            self.assertNotEqual(env[key], env["CC_aarch64_unknown_linux_gnu"])
            self.assertEqual(Path(env["RUSTV_SETUP_LIBS"]), self.obj / "runtime")
            self.assertEqual(Path(env["RUSTV_SETUP_LLD"]),
                             self.cache / "lib/rustlib" / host / "bin" / ("rust-lld" + builder.SUFFIX))
            override = {"RUSTV_PORTABLE_HOST": host, key: "my-tool"}
            builder.install_zig_wrappers(self.obj, target, override, driver, prebuilt=True)
            self.assertEqual(override[key], "my-tool")
            self.assertNotIn("RUSTV_SETUP_LLD", override)
        for external in (True, False):
            builder.write_manifest(self.obj, target, "rustc test\n", prebuilt=True, host_rust=external)
            lines = (self.obj / "sdk.version").read_text(encoding="utf-8").splitlines()
            self.assertIn("prebuilt-runtime", lines)
            self.assertEqual("host-toolchain" in lines, external)

    def test_windows(self):
        ucrt = "api-ms-win-crt-runtime-l1-1-0.lib"
        trace = self.trace(self.windows | {ucrt, "ignored.lib"}, True).replace("/", "\\")
        inputs = runtime.runtime_inputs(self.cache, trace, True)
        self.assertEqual(set(inputs), self.windows | {ucrt})
        with self.assertRaisesRegex(RuntimeError, "missing Windows UCRT"):
            runtime.runtime_inputs(self.cache, self.trace(self.windows, True), True)

    def test_incomplete_or_foreign_trace(self):
        trace = self.trace(self.linux)
        with self.assertRaisesRegex(RuntimeError, "expected LLD"):
            runtime.runtime_inputs(self.cache, trace, True)
        for broken in (trace + "\nld.lld partial", trace.replace("a" * 32, "." * 32),
                       trace.replace(str(self.cache), str(self.cache) + "-other"),
                       trace.replace("Scrt1.o", "Scrt1.o/other")):
            with self.assertRaisesRegex(RuntimeError, "missing Zig linker inputs"):
                runtime.runtime_inputs(self.cache, broken, False)

    def test_conflicting(self):
        trace = self.trace(self.linux | {"libc.so.6"})
        with self.assertRaisesRegex(RuntimeError, "conflicting"):
            runtime.runtime_inputs(self.cache, trace, False)

    def test_missing_or_redirected(self):
        trace = self.trace(self.linux)
        file = self.obj / "Scrt1.o"
        file.unlink()
        with self.assertRaisesRegex(RuntimeError, "invalid Zig"):
            runtime.runtime_inputs(self.cache, trace, False)
        try:
            file.symlink_to(self.obj / "libc.so.5")
        except OSError as error:
            self.skipTest(str(error))
        with self.assertRaisesRegex(RuntimeError, "invalid Zig"):
            runtime.runtime_inputs(self.cache, trace, False)


if __name__ == "__main__":
    unittest.main()
