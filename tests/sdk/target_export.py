# SPDX-License-Identifier: GPL-3.0-only
"""Use a detached prebuilt target with a compiler missing that target's rust-std."""
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from portable_sdk import SUFFIX, cache_environment, check_target


def project_fields(driver, pack, target, env):
    """A Cargo override leaves only the sysroot and an empty linker field."""
    key = "CARGO_TARGET_" + target.replace("-", "_").upper() + "_LINKER"
    output = subprocess.check_output(
        [driver, "project", "--pack-target", pack, target],
        env={**env, key: "caller linker"}, timeout=180)
    assert output == b"\0--sysroot\0" + str(pack / "target-std").encode("utf-8") + b"\0", output


def limit_files():
    """Exercise a deeper export than the POSIX child can keep open."""
    import resource
    soft, hard = resource.getrlimit(resource.RLIMIT_NOFILE)
    if soft == resource.RLIM_INFINITY or soft > 32:
        resource.setrlimit(resource.RLIMIT_NOFILE, (32, hard))


def exercise(sdk, work):
    tools = sdk / "toolchain/rust"
    installed = sdk / "targets"
    manifests = sorted(installed.glob("*/sdk.version")) if installed.is_dir() else [sdk / "sdk.version"]
    lines = manifests[0].read_text(encoding="utf-8").splitlines()
    host, = (v.split()[1] for v in lines if v.startswith("host: "))
    targets = [next(v.split()[1] for v in p.read_text(encoding="utf-8").splitlines()
                    if v.startswith("target: ")) for p in manifests]
    target = next((name for name in targets if name != host), host)
    env = dict(cache_environment(target), PATH="", CARGO_HOME=str(work / "no-cargo"),
               CARGO_NET_OFFLINE="true", ZIG=str(work / "no-zig"))
    if target.endswith("-apple-darwin") and not env.get("SDKROOT"):
        env["SDKROOT"] = subprocess.check_output(
            ["xcrun", "--sdk", "macosx", "--show-sdk-path"], text=True).strip()

    def run(driver, *args, failure=None, preexec_fn=None):
        result = subprocess.run([driver, *args], env=env, cwd=work, timeout=180,
                                text=True, capture_output=True, preexec_fn=preexec_fn)
        if failure:
            assert result.returncode and failure in result.stderr, result.stderr
        else:
            assert not result.returncode, result.stderr
        return result

    # Leave the original kit intact, including on failure.
    thin = work / "native"
    rustlib = tools / "lib/rustlib"

    def skip(directory, entries):
        if Path(directory) == rustlib:
            return [name for name in entries if name != host]
        return []

    shutil.copytree(tools, thin / "toolchain/rust", ignore=skip)
    if host != target:
        assert not (thin / "toolchain/rust/lib/rustlib" / target).exists()
    shutil.copy2(sdk / ("rustv-import" + SUFFIX), thin)
    (work / "value.rv").write_text("fn value() -> int { return 42; }\n", encoding="utf-8")
    (work / "main.rv").write_text("fn main() { print(int_text(value())); }\n", encoding="utf-8")
    (work / "main.rs").write_text('include!(env!("RUSTV_MODULE"));\n'
                                 'fn main() { println!("{}", rustv::rv_value()); }\n', encoding="utf-8")
    (work / "apps.toml").write_text(
        '[[program]]\nname = "plain"\nsources = ["main.rv", "value.rv"]\n'
        '[[program]]\nname = "mixed"\nrust-host = "main.rs"\nsources = ["value.rv"]\n',
        encoding="utf-8")

    for stage in ("rustv0", "rustv1"):
        source = sdk / (stage + SUFFIX)
        driver = Path(shutil.copy2(source, thin))
        assert "--export" in run(source, "--help").stdout
        output = work / "target packs"
        export = ["targets", "--export", output, "--target", target]
        run(source, "targets", "--export", failure="targets --export DIR")
        run(source, *export, "--target", failure="targets --export DIR")
        run(source, *export, "--target", target, failure="duplicate target")
        run(source, *export, "--target", "absent", failure="target not installed")
        run(source, *export, "--sdk-root", sdk, failure="targets --export")
        run(source, "targets", "--export", sdk / "forbidden", failure="outside the SDK")
        assert not output.exists()
        run(source, *export)
        run(source, *export, failure="new export directory")
        assert not (output / "toolchain").exists()
        assert (output / "rust-notices").is_dir()
        for notice in ("LICENSE", "RUNTIME-EXCEPTION.md", "CREDITS.md",
                       "runtime-notices/zig-version.txt"):
            if (sdk / notice).exists():
                assert (output / notice).read_bytes() == (sdk / notice).read_bytes()
        assert run(driver, "targets", "--sdk-root", output).stdout.splitlines() == [target]
        pack = output / target
        project_fields(driver, pack, target, env)
        assert not (pack / source.name).exists()
        lib = pack / "target-std/lib/rustlib" / target / "lib"
        std, = lib.glob("libstd-*.rlib")
        assert "target-std" in (pack / "sdk.version").read_text(encoding="utf-8").splitlines()
        for flag in ("--versions", "--variants"):
            inventory = run(source, "sdk-crates", flag).stdout.splitlines()
            detached = run(driver, "sdk-crates", "--sdk-root", output, flag).stdout.splitlines()
            assert detached == [line for line in inventory if line.startswith(target + " ")]

        def build(hit):
            args = ["build", "--programs", "apps.toml", "--all-targets", "--sdk-root",
                    output.name, "--cache-dir", stage + "-cache", "--out-dir", "out"]
            result = run(driver, *args)
            assert (f"reused {target} " in result.stderr) == hit, result.stderr
            for name in ["plain", "mixed"]:
                app = work / "out" / target / (name + (".exe" if "-windows-" in target else ""))
                check_target(app, target)
                if target == host:
                    assert subprocess.check_output([app], env=env, timeout=15).strip() == b"42"

        build(False)
        build(True)
        (lib / "stamp-test").write_bytes(b"changed")
        build(False)
        std.rename(work / "held.rlib")
        run(driver, "targets", "--sdk-root", pack, failure="missing target standard library")
        run(driver, "build", "--programs", "apps.toml", "--all-targets", "--sdk-root",
            output, "--cache-dir", stage + "-cache", "--out-dir", "out",
            failure="missing target standard library")
        (work / "held.rlib").rename(std)

        # A missing directory should identify the same problem as a missing rlib.
        lib.rename(work / "held-lib")
        run(driver, "targets", "--sdk-root", pack, failure="missing target standard library")
        (work / "held-lib").rename(lib)

        # Re-export the detached pack without relying on foreign host libraries.
        # An incomplete second installation only affects an unfiltered export.
        local = thin / "targets" / target
        local.parent.mkdir(exist_ok=True)
        pack.rename(local)
        shutil.rmtree(output)
        incomplete = local.parent / "incomplete"
        incomplete.mkdir()
        (incomplete / "sdk.version").write_text("", encoding="utf-8")
        run(driver, "targets", "--export", output, failure="missing SDK field")
        assert not output.exists()
        # A detached manifest is also a native project build input. Its
        # byte identity must survive re-export, including the final line.
        file = local / "sdk.version"
        detached = b"\r\n".join(file.read_bytes().splitlines())
        file.write_bytes(detached)
        # The top-level filter must leave all nested dependency names
        # intact. Reject a symlink before publishing a partial export.
        nested = Path("stdlib-deps") / "test export" / "examples"
        (local / nested).mkdir(parents=True)
        (local / nested / "toolchain").write_bytes(b"nested\0data")
        if sys.platform.startswith("linux"):
            opaque = nested / "raw-\udcff"
            (local / opaque).write_bytes(b"opaque")
        if sys.platform != "win32":
            link = local / nested / "link"
            link.symlink_to("toolchain")
            run(driver, *export, failure="expected a regular SDK file:")
            assert not output.exists()
            assert not list(work.glob(".rustv-*"))
            link.unlink()
        deep = sys.platform != "win32" and stage == "rustv1"
        if deep:
            leaf = nested / Path(*(["d"] * 64)) / "item"
            (local / leaf).parent.mkdir(parents=True)
            (local / leaf).write_bytes(b"ok")
            run(driver, *export, preexec_fn=limit_files)
            assert (pack / leaf).read_bytes() == b"ok"
        else:
            run(driver, *export)
        assert (pack / nested / "toolchain").read_bytes() == b"nested\0data"
        if sys.platform.startswith("linux"):
            assert (pack / opaque).read_bytes() == b"opaque"
        shutil.rmtree(local / nested.parent)
        shutil.rmtree(pack / nested.parent)
        assert run(driver, "targets", "--sdk-root", output).stdout.splitlines() == [target]
        assert (pack / "sdk.version").read_bytes() == detached
        assert (pack / "sdk.version").read_text(encoding="utf-8").splitlines().count("target-std") == 1
        assert std.is_file()
        shutil.rmtree(work / (stage + "-cache"))
        build(False)
        shutil.rmtree(incomplete)

        # A failure while staging an installed pack leaves no published tree.
        file.write_text(file.read_text(encoding="utf-8").replace("prebuilt-runtime", "other"),
                        encoding="utf-8")
        run(driver, "targets", "--export", work / "failed", failure="--prebuilt-runtime")
        assert not (work / "failed").exists()
        shutil.rmtree(local)
        assert not (work / "no-cargo").exists()
        assert not list(work.glob(".rustv-*"))
        shutil.rmtree(output)
        print(stage, "used a detached pack for", target)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 tests/sdk/target_export.py PREBUILT_SDK")
    with tempfile.TemporaryDirectory(prefix="RustV detached ") as directory:
        exercise(Path(sys.argv[1]).resolve(), Path(directory))
