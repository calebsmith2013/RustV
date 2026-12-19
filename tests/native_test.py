# SPDX-License-Identifier: GPL-3.0-only
"""Prepare binary and library unit tests, move their packs and use an empty Cargo home."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from portable_sdk import check_target


KIT = Path(sys.argv[1] if len(sys.argv) > 1 else "build").resolve()
TARGET = sys.argv[2] if len(sys.argv) > 2 else None
EXE = ".exe" if os.name == "nt" else ""
DRIVER = KIT / ("rustv1" + EXE)


def write(path, content):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(content, encoding="utf-8")


def exercise(base):
    source, project = base / "source", base / "project"
    env = dict(os.environ, CARGO_HOME=str(base / "empty home"), CARGO_NET_OFFLINE="true",
               PYTHONDONTWRITEBYTECODE="1", PACK_EXPECTED="11")
    env["PACK_RAN"] = str(base / "ran")
    write(source / "RustV.toml", "[workspace]\n")
    write(source / "Cargo.toml", """[workspace]
members = ["dual"]
exclude = ["vendor/check-value"]
resolver = "2"
""")
    helper = source / "vendor/check-value"
    write(helper / "Cargo.toml", """[package]
name = "check-value"
version = "1.0.0"
edition = "2021"
""")
    write(helper / "src/lib.rs", "pub fn twice(n: u64) -> u64 { n * 2 }\n")
    write(helper / "build.rs", """fn main() {
    assert!(std::env::var_os("DO_NOT_BUILD_CHECK_VALUE").is_none());
}
""")
    # Binary and library intentionally have the same crate name.
    package = source / "dual"
    write(package / "Cargo.toml", """[package]
name = "dual"
version = "1.0.0"
edition = "2021"
[dev-dependencies]
check-value = { path = "../vendor/check-value" }
""")
    write(package / "src/lib.rs", """pub fn base() -> u64 { 5 }
#[test] fn library_only() { assert_eq!(check_value::twice(base()), 10); }
""")
    write(package / "src/main.rs", """mod policy;
fn main() {}
#[test] fn binary_only() {
    std::fs::write(std::env::var_os("PACK_RAN").unwrap(), "yes").unwrap();
    let expected = std::env::var("PACK_EXPECTED").unwrap().parse::<u64>().unwrap();
    assert_eq!(policy::rustv::rv_next(check_value::twice(dual::base())), expected);
}
#[test] fn different_filter() {}
""")
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=source, env=env, check=True)
    subprocess.run([DRIVER, "project", "import", source, "-o", project], env=env, check=True)
    policy = project / "dual/src/policy.rv"
    write(policy, "fn next(int n) -> int { return n + 1; }\n")

    def run(action, pack, *args, output=None, error=None):
        command = [DRIVER, "project", action, project, "--pack", pack, "--package", "dual", *args]
        if output:
            command.extend(["--target-dir", output])
        if env.get("RUSTV_TEST_BUNDLED"):
            command.append("--bundled")
        if TARGET:
            command.extend(["--target", TARGET])
        result = subprocess.run(command, env=env, capture_output=True, text=True, timeout=180)
        text = result.stdout + result.stderr
        if error:
            assert result.returncode and error in text, text
        else:
            assert result.returncode == 0, text
        return text

    lib, binary = ("--test-lib",), ("--test-bin", "dual")
    run("prepare", base / "bad", *lib, "--package", "dual", error="select one --package")
    run("prepare", base / "bad", *lib, "--filter", "name", error="--filter requires test")
    packs = base / "prepared"
    for kind, flags in [("lib", lib), ("bin", binary)]:
        pack = packs / kind
        log = run("prepare", pack, *flags)
        assert "Compiling check-value " in log
        plan = json.loads((pack / "pack.json").read_bytes())
        assert plan["toolchain"]["test"] == ("lib" if kind == "lib" else "bin:dual")
        assert "dual/dual.test" in plan["units"]
    assert not Path(env["PACK_RAN"]).exists()
    packs = packs.rename(base / "moved packs")
    shutil.rmtree(source)
    env.update(CARGO_HOME=str(base / "consumer home"), DO_NOT_BUILD_CHECK_VALUE="1")
    output = base / "test output"
    pack = packs / "bin"
    run("build", pack, output=output, error="native pack mismatch")
    run("build", pack, *lib, output=output, error="native pack mismatch")
    run("build", pack, "--test-bin", "other", output=output, error="native pack mismatch")
    run("test", pack, output=output, error="test requires")
    run("test", pack, *binary, "--filter", "--ignored", output=output, error="--filter")
    assert not output.exists()
    log = run("build", pack, *binary, output=output)
    assert "Compiling dual " in log and "Compiling check-value " not in log
    assert not Path(env["PACK_RAN"]).exists()

    def harness(folder):
        profile = folder / (TARGET or "") / "debug"
        suffix = (".exe" if "windows" in TARGET else "") if TARGET else EXE
        # Cargo can use the shared deps directory or per-unit output
        # directories. Do not count debug symbols inside dSYM bundles.
        programs = [p for pattern in ("deps/dual-*", "build/dual/*/out/dual-*")
                    for p in profile.glob(pattern) if p.suffix == suffix and p.is_file()]
        assert len(programs) == 1, programs
        if TARGET:
            check_target(programs[0], TARGET)
        return programs[0]

    test = harness(output)
    before = test.stat().st_mtime_ns
    assert "Compiling " not in run("build", pack, *binary, output=output)
    assert test.stat().st_mtime_ns == before
    lib_output = base / "library output"
    if TARGET:
        run("build", packs / "lib", *lib, output=lib_output)
        harness(lib_output)
        host = subprocess.check_output(["rustc", "-vV"], text=True)
        if f"host: {TARGET}" not in host.splitlines():
            run("test", pack, *binary, output=output, error="use build to compile tests")
        assert not Path(env["PACK_RAN"]).exists()
    else:
        log = run("test", pack, *binary, "--filter", "binary_only", output=output)
        assert "1 passed" in log and "1 filtered out" in log and "Compiling " not in log
        assert Path(env["PACK_RAN"]).read_text() == "yes"
        log = run("test", packs / "lib", *lib, "--filter", "library_only", output=lib_output)
        assert "library_only ... ok" in log and "Compiling check-value " not in log
        write(policy, "fn next(int n) -> int { return n + 2; }\n")
        env["PACK_EXPECTED"] = "12"
        log = run("test", pack, *binary, "--filter", "binary_only", output=output)
        assert "Compiling dual " in log and "1 passed" in log and "Compiling check-value " not in log
    for folder in (output, lib_output):
        assert not (folder / ".native-pack/home/registry").exists()
    assert not (Path(env["CARGO_HOME"]) / "registry").exists()
    # A normal build omits development dependencies. Deriving a harness
    # from it must fail even when that declaration is target-specific.
    reuse = "--test-from-build"
    run("prepare", base / "bad", *lib, reuse, error="--test-from-build requires")
    run("build", pack, reuse, output=output, error="--test-from-build requires")
    run("build", pack, *binary, reuse, output=output, error="mismatch: toolchain")
    manifest = project / "dual/Cargo.toml"
    contents = manifest.read_text(encoding="utf-8")
    for i, group in enumerate(("dev-dependencies", "target.'cfg(unix)'.dev-dependencies")):
        write(manifest, contents.replace("[dev-dependencies]", f"[{group}]"))
        regular = base / f"without dev {i}"
        run("prepare", regular)
        run("build", regular, *binary, reuse, output=base / "no output", error="dedicated test pack")
        assert not (base / "no output/.native-pack").exists()

    # The regular dependencies now cover both targets. Use distinct
    # artifacts despite the shared name and leave the moved pack untouched.
    write(manifest, contents.replace("[dev-dependencies]", "[dependencies]"))
    del env["DO_NOT_BUILD_CHECK_VALUE"]
    regular = base / "for reuse"
    log = run("prepare", regular)
    assert "Compiling check-value " in log
    regular = regular.rename(base / "moved build")
    env["DO_NOT_BUILD_CHECK_VALUE"] = "1"
    plan = (regular / "pack.json").read_bytes()
    records = json.loads(plan)["units"]
    assert "dual/dual.test" not in records
    run("build", regular, *lib, output=base / "missing option", error="mismatch: toolchain")
    run("build", regular, "--test-bin", "other", reuse, output=base / "unknown",
        error="expected a regular build binding")
    for kind, flags, name in [("lib", lib, "library_only"), ("bin", binary, "binary_only")]:
        target = base / f"derived {kind}"
        log = run("build", regular, *flags, reuse, output=target)
        assert "Compiling check-value " not in log
        executable = harness(target)
        stamp = executable.stat().st_mtime_ns
        cache = target / ".native-pack"
        unit = (cache / "units/dual/dual.test").read_bytes().decode().split("\0")
        assert unit == records[f"dual/dual.{kind}"]
        assert "Compiling " not in run("build", regular, *flags, reuse, output=target)
        if not TARGET:
            log = run("test", regular, *flags, reuse, "--filter", name, output=target)
            assert f"{name} ... ok" in log and "Compiling " not in log
        assert executable.stat().st_mtime_ns == stamp
        assert not (cache / "home/registry").exists()
        run("build", regular, output=target, error="separate target directory")
        other = lib if kind == "bin" else binary
        run("build", regular, *other, reuse, output=target, error="separate target directory")
    assert (regular / "pack.json").read_bytes() == plan
    assert not (Path(env["CARGO_HOME"]) / "registry").exists()
    print("Verified dedicated and reused unit test packs for", TARGET or "the host")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="RustV packed tests ") as temp:
        exercise(Path(temp).resolve())
