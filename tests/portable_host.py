# SPDX-License-Identifier: GPL-3.0-only
"""Compile Rust crate roots and synchronous modules using only an installed kit."""

import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from multi_target import run, snapshot
from portable_sdk import SUFFIX, check_target


def exercise(sdk, driver, work):
    targets = run(driver, work, "targets")
    assert targets and "--rust-host" in "\n".join(run(driver, work, "--help"))
    inventory = run(driver, work, "sdk-crates")
    assert inventory == sorted(set(inventory)), inventory
    # Consumers like head may close their input before the list is complete.
    reader, writer = os.pipe()
    os.close(reader)
    with os.fdopen(writer, "wb") as pipe:
        subprocess.run([driver, "sdk-crates"], cwd=work, stdout=pipe, check=True, timeout=30)
    for target in targets:
        for name in ("serde", "serde_json"):
            assert f"{target} {name}" in inventory
    variants = run(driver, work, "sdk-crates", "--variants")
    assert variants == sorted(set(variants)), variants
    for target in targets:
        for name in ("serde", "serde_json"):
            assert sum(line.startswith(f"{target} {name}#") for line in variants) == 1
    versions = run(driver, work, "sdk-crates", "--versions")
    assert versions == sorted(set(versions)), versions
    first = targets[0]
    pack = sdk / "targets" / first if (sdk / "targets").is_dir() else sdk
    manifest = (pack / "sdk.version").read_text(encoding="utf-8")
    host = next(line.split()[1] for line in manifest.splitlines() if line.startswith("host: "))
    primary = host if host in targets else first
    suffix = ".exe" if "-windows-" in primary else ""
    source = work / "main file.rs"
    other = work / "other.rs"
    module = work / "tool.rv"
    helper = work / "helper.rv"
    note = work / "note.txt"
    out = work / "out dir"
    source.write_text('''#![forbid(unsafe_code)]
mod other;
include!(env!("RUSTV_MODULE"));
#[derive(serde::Serialize)]
struct Report { value: u64, note: &'static str }
fn report() -> Report {
    Report { value: rustv::rv_total(other::start()), note: include_str!("note.txt") }
}
fn main() { println!("{}", serde_json::to_string(&report()).unwrap()); }
#[test]
fn mixed() { assert_eq!(report().value, 42); }
''', encoding="utf-8")
    note.write_text("hello", encoding="utf-8")
    other.write_text('pub fn start() -> u64 { 40 }\n', encoding="utf-8")
    module.write_text('fn total(int value) -> int { return value + step(); }\n', encoding="utf-8")
    # Standalone byte iteration needs neither a runtime nor a host dependency.
    helper.write_text('use std bytes;\nfn step() -> int {\n'
                      '    let mut n = 0;\n'
                      '    for row in bytes.iter_first_lines(b"a\\nb", 2) { n += 1; }\n'
                      '    return n;\n}\n', encoding="utf-8")
    mixed = ["build", "--rust-host", source, "--sdk-only", "--sdk-crate", "serde",
             "--sdk-crate", "serde_json", "--deny-warnings"]
    # A new kit can resolve the same version with different target hashes.
    # Older packs without version records still support unqualified linkage.
    cross = mixed.copy()
    choices = {line.split()[1] for line in versions if line.startswith(f"{first} serde_json@")}
    for target in targets:
        choices &= {line.split()[1] for line in versions if line.startswith(f"{target} serde_json@")}
    if choices:
        selected, = choices
        cross[cross.index("serde_json")] = selected
    run(driver, work, *cross, "--all-targets", "--jobs", "2", "--out-dir", out,
        module, helper, "-o", "report")
    for target in targets:
        program = out / target / ("report.exe" if "-windows-" in target else "report")
        check_target(program, target)
        if target == host:
            assert json.loads(subprocess.check_output([program], timeout=20)) == {"value": 42, "note": "hello"}
    before = snapshot(out)
    assert len(before) == len(targets)

    # Relative mod and asset paths stay relative to the crate root.
    output = work / ("program" + suffix)
    chosen = ["--target", primary]
    # Select a real artifact, with the bare crate name still available to Rust.
    selected, = [line.split()[1] for line in variants if line.startswith(f"{primary} serde_json#")]
    exact = [selected if arg == "serde_json" else arg for arg in mixed]
    run(driver, work, *exact, *chosen, "--test", helper, module, "-o", output)
    check_target(output, primary)
    if primary == host:
        subprocess.run([output], check=True, timeout=20)
    note.write_text("second", encoding="utf-8")
    other.write_text('pub fn start() -> u64 { 47 }\n', encoding="utf-8")
    run(driver, work, *mixed, *chosen, "-O", module, helper, "-o", output)
    check_target(output, primary)
    if primary == host:
        assert json.loads(subprocess.check_output([output], timeout=20)) == {"value": 49, "note": "second"}

    plain = work / "plain.rs"
    plain.write_text('fn main(){ assert!(option_env!("RUSTV_MODULE").is_none()); }\n', encoding="utf-8")
    run(driver, work, "build", *chosen, "--rust-host", plain, "-o", output, RUSTV_MODULE="unused")
    if primary == host:
        subprocess.run([output], check=True, timeout=20)
    original = output.read_bytes()
    # Native roots use backend incremental compilation, never binary cache
    # hits. The same module file can be translated into any of the packs.
    cache = work / "incremental work"
    edited = work / "edited"
    env = {"RUSTV_INCREMENTAL_DIR": cache.name}
    run(driver, work, *mixed, "--all-targets", "--out-dir", edited,
        module, helper, "-o", "report", **env)
    assert {p.name for p in cache.iterdir()} == set(targets)
    for target in targets:
        slots = cache / target / "rust-host"
        slot, = slots.iterdir()
        assert any(p.is_file() for p in slot.rglob("*"))

    def rebuild(expected, text):
        run(driver, work, *mixed, *chosen, "--out-dir", edited, module, helper, "-o", "report", **env)
        program = edited / primary / ("report" + suffix)
        check_target(program, primary)
        if primary == host:
            assert json.loads(subprocess.check_output([program], timeout=20)) == {"value": expected, "note": text}

    rebuild(49, "second")
    # A second process owns the usual module name. Never read, overwrite
    # or delete its file when compiling the next revision.
    slot, = (cache / primary / "rust-host").iterdir()
    busy = slot / "rustv-module.rs"
    busy.write_bytes(b"compile_error!(\"busy\");\n")
    helper.write_text("fn step() -> int { return 3; }\n", encoding="utf-8")
    rebuild(50, "second")
    assert busy.read_bytes() == b"compile_error!(\"busy\");\n"
    busy.unlink()
    note.write_text("revised", encoding="utf-8")
    rebuild(50, "revised")
    other.write_text('pub fn start() -> u64 { 39 }\n', encoding="utf-8")
    rebuild(42, "revised")
    run(driver, work, *mixed, *chosen, "--test", module, helper, "-o", work / ("tests" + suffix), **env)
    run(driver, work, "build", *chosen, "--rust-host", plain, "-o", work / ("plain" + suffix), **env)
    assert len(list((cache / primary / "rust-host").iterdir())) == 3
    saved = snapshot(edited)
    other.write_text("pub fn start() -> u64 { false }\n", encoding="utf-8")
    run(driver, work, *mixed, *chosen, "--out-dir", edited, module, helper, "-o", "report",
        fail="Rust host compiler failed", **env)
    assert saved == snapshot(edited)
    assert not list(cache.rglob("*.rs"))
    other.write_text('pub fn start() -> u64 { 40 }\n', encoding="utf-8")
    rebuild(43, "revised")
    assert not list(cache.rglob("*.rs"))
    for args, error in [
        (["--rust-host", plain, "--cache-dir", work / "cache"], "--cache-dir"),
        (["--rust-host", module], "ending in .rs"),
        (["--rust-host", plain, "--sdk-crate", "unknown_package"], "no precompiled SDK crate"),
        (["--rust-host", plain, "--sdk-crate", "serde", "--sdk-crate", "serde"], "duplicate SDK crate"),
        (["--rust-host", plain, "--sdk-crate", "serde_json", "--sdk-crate", selected], "duplicate SDK crate"),
        (["--rust-host", plain, "--sdk-crate", selected, "--sdk-crate", "serde_json#ff"], "duplicate SDK crate"),
        (["--rust-host", plain, "--sdk-crate", "serde=foo"], "invalid SDK crate"),
        *[(["--rust-host", plain, "--sdk-crate", item], "invalid SDK crate")
          for item in ("#bad", "serde#", "serde##ff", "serde#ff#ff", "serde#zz", "serde#../ff",
                       "serde@", "serde@2", "serde@1.0", "serde@1.*.0", "serde@1.0.0#ff",
                       "serde@1.0.0+", "serde@1.0.0+build+bad", "serde@1.0.0-/bad")],
        (["--rust-host", plain, "--sdk-crate", "../lib"], "invalid SDK crate"),
        (["--rust-host", plain, other], "synchronous .rv"),
        (["--sdk-crate", "serde"], "expected --rust-host"),
        (["--test"], "expected --rust-host"),
        (["--deny-warnings"], "expected --rust-host"),
    ]:
        run(driver, work, "build", *chosen, *args, "-o", output, fail=error)
    for alias in [source, module]:
        run(driver, work, *mixed, *chosen, module, helper, "-o", alias, fail="output aliases source")
    plain.write_text("fn main() { let unused = 1; }\n", encoding="utf-8")
    run(driver, work, "build", *chosen, "--rust-host", plain, "--deny-warnings", "-o", output,
        fail="Rust host compiler failed")
    plain.write_text("fn main() {}\n", encoding="utf-8")
    bad = work / "bad.rv"
    bad.write_text("fn broken(", encoding="utf-8")
    run(driver, work, "build", *chosen, "--rust-host", plain, bad, "-o", output, fail="rustv:")
    assert original == output.read_bytes()

    # An ambiguous package must be diagnosed before a backend runs.
    fixture = work / "ambiguous"
    deps = fixture / "stdlib-deps"
    deps.mkdir(parents=True)
    for tag in ("aabb", "ccdd"):
        (deps / f"libdemo-{tag}.rlib").touch()
    for name in ("librustv_std.rlib", "librustv_modules.rlib"):
        (fixture / name).touch()
    shutil.copy2(pack / "VERSION", fixture / "VERSION")
    (fixture / "sdk.version").write_text(manifest.replace("prebuilt-runtime\n", ""), encoding="utf-8")
    for name in ("libone-11.rlib", "libtwo-invalid.rlib", "libnot-a-crate-444.rlib", "libinfo-abcd.rmeta"):
        (deps / name).touch()
    assert run(driver, work, "sdk-crates", "--sdk-root", fixture) == [f"{first} one"]
    assert run(driver, work, "sdk-crates", "--sdk-root", fixture, "--variants") == [
        f"{first} demo#aabb", f"{first} demo#ccdd", f"{first} one#11"]
    assert not run(driver, work, "sdk-crates", "--versions", "--sdk-root", fixture)
    index = deps / "rustv-crates.tsv"
    lines = ("libdemo-aabb.rlib\t1.0.0\nlibdemo-ccdd.rlib\t2.0.0-beta.1+dev\n"
             "libone-11.rlib\t0.1.0\nlibmissing-00.rlib\t2.0.0\n")
    index.write_text(lines, encoding="utf-8")
    listed = ["sdk-crates", "--versions", "--sdk-root", fixture]
    assert run(driver, work, *listed) == [
        f"{first} demo@1.0.0", f"{first} demo@2.0.0-beta.1+dev", f"{first} one@0.1.0"]
    # A version can still carry multiple feature or profile variants.
    index.write_text(lines.replace("2.0.0-beta.1+dev", "1.0.0"), encoding="utf-8")
    assert run(driver, work, *listed) == [f"{first} one@0.1.0"]
    run(driver, work, "build", "--sdk-root", fixture, "--target", first, "--rust-host", plain,
        "--sdk-crate", "demo@1.0.0", "-o", output, fail="ambiguous SDK crate demo@1.0.0")
    for bad in ("libone-11.rlib\t1.0.0", "liba-1.rlib\twrong", "lib../x.rlib\t1.0.0"):
        index.write_text(lines + bad, encoding="utf-8")
        run(driver, work, *listed, fail="invalid SDK crate version record")
    index.unlink()
    run(driver, work, "sdk-crates", "--variants", "--versions", fail="sdk-crates")
    run(driver, work, "sdk-crates", "--variants", "--variants", fail="sdk-crates")
    run(driver, work, "targets", "--variants", fail="targets")
    for item in ("demo#aa", "demo#ccdd0", "one#aabb", "one@0.1.0"):
        run(driver, work, "build", "--sdk-root", fixture, "--target", first, "--rust-host", plain,
            "--sdk-crate", item, "-o", output, fail=f"no precompiled SDK crate {item}")
    run(driver, work, "build", "--sdk-root", fixture, "--target", first, "--rust-host", plain,
        "--sdk-crate", "demo", "-o", output, fail="ambiguous SDK crate")
    if len(targets) > 1:
        foreign = next(t for t in targets if t != primary)
        key = "CARGO_TARGET_" + foreign.replace("-", "_").upper() + "_LINKER"
        run(driver, work, *mixed, *chosen, "--target", foreign, "--out-dir", out,
            module, helper, "-o", "report", fail=foreign, **{key: str(work / "missing-linker")})
    assert before == snapshot(out) and original == output.read_bytes()
    assert not list(work.rglob(".rustv-*"))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 tests/portable_host.py SDK")
    kit = Path(sys.argv[1]).resolve()
    for name in ("rustv0", "rustv1"):
        with tempfile.TemporaryDirectory(prefix="portable host ") as directory:
            exercise(kit, kit / (name + SUFFIX), Path(directory))
        print(name, "passed Rust host checks")
