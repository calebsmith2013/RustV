# SPDX-License-Identifier: GPL-3.0-only
"""Prepare and use a native project pack with a detached cross target."""
from pathlib import Path
import json
import os
import runpy
import shutil
import subprocess
import sys
import tempfile

from portable_sdk import SUFFIX, cache_environment, check_target


def project(root):
    def write(name, source):
        p = root / name
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(source, encoding="utf-8")

    write("Cargo.toml", '[workspace]\nmembers=["client"]\nexclude=["vendor/measure"]\nresolver="2"\n')
    write("Cargo.lock", """version = 4
[[package]]
name = "client"
version = "0.1.0"
dependencies = ["measure"]

[[package]]
name = "measure"
version = "0.1.0"
""")
    package = '[package]\nname="{}"\nversion="0.1.0"\nedition="2021"\n'
    write("vendor/measure/Cargo.toml", package.format("measure"))
    write("vendor/measure/src/lib.rs", """pub fn number() -> u32 {
    // Native dependencies built with current MinGW headers reference this
    // spelling even though x86-64 already uses 64-bit time_t.
    #[cfg(all(target_os = "windows", target_env = "gnu", target_arch = "x86_64"))]
    {
        #[link(name = "version", kind = "raw-dylib")]
        extern "system" {
            fn GetFileVersionInfoSizeW(path: *const u16, handle: *mut u32) -> u32;
        }
        let _ = std::hint::black_box(GetFileVersionInfoSizeW as *const ());
        extern "C" {
            fn nanosleep64(request: *const core::ffi::c_void, remain: *mut core::ffi::c_void) -> i32;
        }
        let _ = std::hint::black_box(nanosleep64 as *const ());
    }
    42
}
""")
    write("client/Cargo.toml", package.format("client") +
          '[dependencies]\nmeasure={path="../vendor/measure"}\n')
    write("client/includes for rc/resource.h", "#define APP_DATA 10\n")
    write("client/data.rc", '#include "resource.h"\nAPP_ID APP_DATA { "RustV resource fixture" }\n')
    write("client/build.rv", """use rust native;
fn main() {
    let target = std::env::var("TARGET").unwrap();
    assert_ne!(target, std::env::var("HOST").unwrap());
    if target == "x86_64-pc-windows-gnu" {
        let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("app.lib");
        let rc = std::env::var_os("RC_x86_64_pc_windows_gnu").unwrap();
        let probe = std::process::Command::new(&rc).args(["-V", "/?"]).output().unwrap();
        assert!(probe.status.success() && probe.stdout.starts_with(b"GNU windres"));
        let status = std::process::Command::new(rc)
            .args(["--input", "data.rc", "--output-format=coff", "--output"])
            .arg(&output).args(["--include-dir", "includes for rc", "-D", "APP_ID=1"])
            .status().unwrap();
        assert!(status.success());
        println!("cargo:rustc-link-arg={}", output.display());
    }
    println!("cargo:rustc-env=CLIENT_TARGET={target}");
}
""")
    write("client/src/main.rv", """use rust native;
#[cfg(not(project_flag))]
compile_error!("lost caller flags");
fn main() {
    #[cfg(all(target_os = "windows", target_env = "gnu", target_arch = "x86_64"))]
    {
        #[link(name = "winmm", kind = "raw-dylib")]
        extern "system" {
            fn timeGetTime() -> u32;
        }
        let _ = std::hint::black_box(timeGetTime as *const ());
    }
    println!("{} {}", env!("CLIENT_TARGET"), measure::number());
}
""")


def discovery(kit, temp):
    find = runpy.run_path(str(kit / "native_pack.py"))["installed_platform"]
    host, other = "x86_64-apple-darwin", "x86_64-unknown-linux-gnu"
    manifest = temp / "sdk.version"
    assert find(temp, other) is None
    flags = f"host: {host}\ntarget: {other}\nprebuilt-runtime\nportable\n"
    manifest.write_text(flags, encoding="utf-8")
    assert find(temp, other) == temp
    assert find(temp, host) is None
    assert find(temp, "aarch64-unknown-linux-gnu") is None
    multi = temp / "targets" / other
    multi.mkdir(parents=True)
    assert find(temp, other) is None
    manifest = multi / "sdk.version"
    manifest.write_text(flags, encoding="utf-8")
    assert find(temp, other) == multi
    for changed in (flags + "host-toolchain\n", flags.replace("prebuilt-runtime", "external"),
                    flags.replace(host, other)):
        manifest.write_text(changed, encoding="utf-8")
        assert find(temp, other) is None


def compatibility(kit, temp):
    helpers = runpy.run_path(str(kit / "native_pack.py"))
    validate = helpers["checked_target_manifest"]
    normalize = helpers["exported_manifest"]
    libraries = {"lib/rustlib/example/lib/std.rlib": "1" * 64}
    head = "host: a-test\ntarget: b-test\nprebuilt-runtime\nportable\n"
    native = "a" * 64 + "  runtime/libc.a\n"
    extra = "b" * 64 + "  runtime/linker\n"
    name = "packages/libmetrics.rlib"
    def archives(ch):
        return "".join(ch * 64 + "  " + path + "\n" for path in
                       ("librustv_modules.rlib", "librustv_std.rlib", name))

    prior = (head + native + extra + archives("2")).encode()
    proof = temp / "target-sdk.version"
    proof.write_bytes(prior)
    original = normalize(prior)
    stamp = helpers["target_stamp"](original, libraries)
    current = normalize((head + extra + native + archives("3")).encode())
    assert current != original
    assert validate(temp, current, libraries, stamp) == original
    proof.write_bytes(original)
    assert validate(temp, current, libraries, stamp) == original

    def reject(data=current, inventory=libraries):
        try:
            validate(temp, data, inventory, stamp)
        except ValueError:
            return
        raise AssertionError("unexpected target change accepted")

    reject(inventory={"std": "changed"})
    reject(current.replace(b"a-test", b"z-test"))
    reject(current.replace(b"b-test", b"z-test"))
    reject(current.replace(b"portable\n", b"host-toolchain\n"))
    reject(current.replace(b"a" * 64, b"f" * 64))
    reject(current.replace(extra.encode(), b""))
    reject(current + native.encode())
    reject(current.replace(name.encode(), b"packages/libnew.rlib"))
    reject(current + b"unrecognized\n")
    # A previous manifest is evidence only for the exact stored stamp.
    proof.write_bytes(current)
    reject()
    proof.unlink()
    reject()


def exercise(kit, root, targets):
    tools = kit / "toolchain/rust"
    host = subprocess.check_output([tools / ("bin/rustc" + SUFFIX), "-vV"], text=True)
    host = next(line.split()[1] for line in host.splitlines() if line.startswith("host: "))
    env = cache_environment(*targets)
    for key in ("RUSTC", "RUSTFLAGS", "RUSTUP_TOOLCHAIN", "ZIG", "RUSTV_NATIVE_LLD",
                "CARGO_BUILD_RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS",
                "RC_x86_64-pc-windows-gnu", "RC_x86_64_pc_windows_gnu", "RC"):
        env.pop(key, None)
    env.update(CARGO_HOME=str(root / "private home"), CARGO_NET_OFFLINE="true")
    if any(t.endswith("-apple-darwin") for t in targets) and not env.get("SDKROOT"):
        env["SDKROOT"] = subprocess.check_output(["xcrun", "--show-sdk-path"], text=True).strip()

    # Keep the build host's Rust and linker. Never modify the original kit.
    thin = root / "host kit"

    def skip(directory, _):
        return targets if Path(directory) == tools / "lib/rustlib" else []

    shutil.copytree(tools, thin / "toolchain/rust", ignore=skip)
    for file in ("rustv1" + SUFFIX, "rustv-import" + SUFFIX, "native_pack.py", "native_pack.rv"):
        shutil.copy2(kit / file, thin)
    cli = thin / ("rustv1" + SUFFIX)
    project(root / "example")
    base_env = env
    for index, target in enumerate(targets):
        env = base_env.copy()
        name = "CARGO_TARGET_" + target.replace("-", "_").upper() + "_RUSTFLAGS"
        keys = ["CARGO_ENCODED_RUSTFLAGS", "RUSTFLAGS", name, "CARGO_BUILD_RUSTFLAGS"]
        for slot, key in enumerate(keys):
            if slot < index % len(keys):
                env.pop(key, None)
            elif slot == index % len(keys):
                env[key] = "--cfg\x1fproject_flag" if slot == 0 else "--cfg project_flag"
            else:
                env[key] = "--cfg wrong_priority"
        assert host != target and not (thin / "toolchain/rust/lib/rustlib" / target).exists()
        if target.endswith("-apple-darwin") and not host.endswith("-apple-darwin"):
            raise ValueError("the test needs an Apple SDK for this target")
        export = root / (target + " export")
        subprocess.run([kit / cli.name, "targets", "--export", export, "--target", target],
                       cwd=root, env=env, check=True)
        pack = root / (target + " libraries")
        out = root / (target + " output")

        def run(action, *args, error=None, without_target=False, driver=cli, libraries=None, output=out):
            command = [driver, "project", action, "example", "--package", "client",
                       "--pack", (libraries or pack).name]
            if not without_target:
                command += ["--target", target]
            if action == "build":
                command += ["--target-dir", output.name]
            result = subprocess.run([*command, *args], cwd=root, env=env, capture_output=True,
                                    timeout=240, text=True)
            if error:
                assert result.returncode and error in result.stderr, result.stderr
            else:
                assert not result.returncode, result.stderr
            return result.stderr

        options = ["--sdk-root", export.name]
        run("prepare", *options, without_target=True, error="requires an explicit --target")
        run("prepare", *options)
        meta = (pack / "pack.json").read_text(encoding="utf-8")
        assert export.name not in meta and json.loads(meta)["toolchain"]["target_sdk"]
        export = export.rename(root / (target + " moved platform"))
        pack = pack.rename(root / (target + " moved libraries"))
        options = ["--sdk-root", export.name]
        run("build", "--bundled", error="requires a matching --sdk-root")
        log = run("build", *options)
        assert "Compiling measure" not in log and "Compiling client" in log
        binary = out / target / "debug" / ("client.exe" if "windows" in target else "client")
        check_target(binary, target)
        if target == "x86_64-pc-windows-gnu":
            image = binary.read_bytes()
            assert b"RustV resource fixture" in image
            assert b"GetFileVersionInfoSizeW\0" in image and b"timeGetTime\0" in image
            assert b"version.dll\0" in image.lower() and b"winmm.dll\0" in image.lower()
            assert not list(out.rglob("*.rustv-*.def"))
        stamp = binary.stat().st_mtime_ns
        assert "Compiling " not in run("build", *options)
        assert binary.stat().st_mtime_ns == stamp
        assert not (out / ".native-pack/home/registry").exists()

        # An otherwise identical export can enumerate files in a different
        # order. Preserve the original dependency proof and isolate outputs.
        manifest = export / target / "sdk.version"
        prior = manifest.read_bytes()
        proof = pack / "target-sdk.version"
        assert proof.read_bytes() == prior
        lines = prior.splitlines(keepends=True)
        entries = [i for i, line in enumerate(lines) if line[64:66] == b"  "]
        first, last = entries[0], entries[-1]
        lines[first], lines[last] = lines[last], lines[first]
        changed = b"".join(lines)
        assert changed != prior
        manifest.write_bytes(changed)
        try:
            run("build", *options, error="separate target directory")
            upgraded = root / (target + " refreshed output")
            proof.unlink()
            run("build", *options, error="requires a matching --sdk-root", output=upgraded)
            proof.write_bytes(prior.replace(b"target-std\n", b""))
            log = run("build", *options, output=upgraded)
            assert "Compiling client" in log and "Compiling measure" not in log
            check_target(upgraded / binary.relative_to(out), target)
            assert "Compiling " not in run("build", *options, output=upgraded)
        finally:
            manifest.write_bytes(prior)
            proof.write_bytes(prior)
        assert "Compiling " not in run("build", *options)
        assert binary.stat().st_mtime_ns == stamp

        # The producing kit can use its own prebuilt target before exporting.
        # The thin kit must not guess the sysroot for a different installation.
        installed = kit / "targets" if (kit / "targets").is_dir() else kit
        local = ["--sdk-root", installed]
        if (tools / "lib/rustlib" / target / "lib").is_dir():
            run("build", *local, error="targets --export")
            original = kit / cli.name
            second = root / (target + " installed libraries")
            scratch = root / (target + " installed output")
            # Select this kit's own runtime just by choosing its embedded
            # toolchain and a foreign target. Never infer another kit's root.
            run("prepare", "--bundled", driver=original, libraries=second)
            actual = json.loads((second / "pack.json").read_bytes())
            assert actual["toolchain"]["target_sdk"] == json.loads(meta)["toolchain"]["target_sdk"]
            # Use the pack prepared from the export with the installed target.
            log = run("build", "--bundled", driver=original, output=scratch)
            assert "Compiling measure" not in log and "Compiling client" in log
            direct = scratch / binary.relative_to(out)
            check_target(direct, target)
            if target == "x86_64-pc-windows-gnu":
                assert b"RustV resource fixture" in direct.read_bytes()
            stamp_before = direct.stat().st_mtime_ns
            assert "Compiling " not in run("build", *local, driver=original, output=scratch)
            assert "Compiling " not in run("build", "--bundled", driver=original, output=scratch)
            assert direct.stat().st_mtime_ns == stamp_before
            own = root / (target + " installed reuse")
            run("build", "--bundled", driver=original, libraries=second, output=own)
            check_target(own / binary.relative_to(out), target)
            assert not (scratch / ".native-pack/home/registry").exists()
            # Also use the installed-target pack after moving to the thin kit.
            log = run("build", *options, libraries=second, output=root / (target + " consumer"))
            assert "Compiling measure" not in log and "Compiling client" in log
            print(target, "used installed and detached targets interchangeably", flush=True)

        # Check a changed standard library inventory even on a warm build.
        extra = export / target / "target-std/changed"
        extra.write_bytes(b"new input")
        run("build", *options, error="requires a matching --sdk-root")
        extra.unlink()
        version = export / target / "VERSION"
        saved = version.read_bytes()
        version.write_bytes(b"0.0.0\n")
        run("build", *options, error="incompatible host or compiler version")
        version.write_bytes(saved)
        if not target.endswith("-apple-darwin"):
            manifest = (export / target / "sdk.version").read_text(encoding="utf-8")
            names = (["resinator" + SUFFIX, "dlltool" + SUFFIX] if "windows" in target else
                     [next(line.split("  runtime/")[1] for line in manifest.splitlines()
                           if "  runtime/" in line)])
            for name in names:
                runtime = export / target / "runtime" / name
                original_size = runtime.stat().st_size
                runtime.chmod(runtime.stat().st_mode | 0o200)
                with runtime.open("ab") as f:
                    f.write(b"changed runtime")
                run("build", *options, error="runtime digest mismatch")
                with runtime.open("r+b") as f:
                    f.truncate(original_size)
        assert binary.stat().st_mtime_ns == stamp
        print(target, "built with relocated libraries and a detached target", flush=True)


if __name__ == "__main__":
    if len(sys.argv) < 3:
        sys.exit("usage: native_pack_export.py PREBUILT_KIT FOREIGN_TARGET ...")
    sdk = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory(prefix="native exports ") as folder:
        test = Path(folder).resolve()
        scratch = test / "discovery"
        scratch.mkdir()
        discovery(sdk, scratch)
        compatibility(sdk, scratch)
        exercise(sdk, test, sys.argv[2:])
