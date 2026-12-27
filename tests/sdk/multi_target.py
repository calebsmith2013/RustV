# SPDX-License-Identifier: GPL-3.0-only
"""Exercise one installed pair of native drivers with at least two target packs."""

import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from portable_sdk import SUFFIX, check_target


def run(driver, work, *args, fail=None, **overrides):
    env = os.environ.copy()
    for key in ("RUSTV_TARGET_DIR", "RUSTV_INCREMENTAL_DIR"):
        env.pop(key, None)
    env.update(overrides)
    result = subprocess.run([driver, *args], cwd=work, env=env, capture_output=True,
                            timeout=180, text=True)
    if fail is None:
        assert result.returncode == 0, result.stderr
    else:
        assert result.returncode != 0 and fail in result.stderr, (args, result.stderr)
    return result.stdout.splitlines()


def snapshot(root):
    return {p.relative_to(root): hashlib.sha256(p.read_bytes()).digest()
            for p in root.rglob("*") if p.is_file()}


def exercise(sdk, stage, work):
    driver = sdk / (stage + SUFFIX)
    root = sdk / "targets"
    targets = sorted(d.name for d in root.iterdir() if d.is_dir())
    assert len(targets) >= 2 and targets == run(driver, work, "targets")
    first, last = targets[0], targets[-1]
    lines = (root / first / "sdk.version").read_text(encoding="utf-8").splitlines()
    host = next(s.split()[1] for s in lines if s.startswith("host: "))
    # Only the native driver and importer are needed, regardless of pack count.
    for target in targets:
        assert not (root / target / (stage + SUFFIX)).exists()

    source = work / "main.rv"
    source.write_text('use std text;\nfn main() { print(text.trim(label())); }\n', encoding="utf-8")
    other = work / "label.rs"
    other.write_text('fn label() -> &\'static str { " test " }\n', encoding="utf-8")
    out = work / "output directory"
    cache = work / "incremental"
    build = ["build", "--all-targets", "--out-dir", out, "--jobs", "2",
             source, other, "-o", "words"]
    run(driver, work, *build, RUSTV_INCREMENTAL_DIR=str(cache))
    for target in targets:
        binary = out / target / ("words.exe" if "-windows-" in target else "words")
        check_target(binary, target)
        assert (cache / target).is_dir()
        if target == host:
            assert subprocess.check_output([binary], text=True, timeout=15) == "test\n"
    before = snapshot(out)
    assert len(before) == len(targets)
    # Two staged links, with one forced failure. Neither old output may change.
    other.write_text('fn label() -> &\'static str { " edited " }\n', encoding="utf-8")
    bad_linker = "CARGO_TARGET_" + last.replace("-", "_").upper() + "_LINKER"
    selected = ["build", "--target", first, "--target", last, "--out-dir", out,
                source, other, "-o", "words"]
    run(driver, work, *selected, fail=last, **{bad_linker: str(work / "missing-linker")})
    assert snapshot(out) == before
    assert not list(out.rglob(".rustv-*"))
    run(driver, work, *selected, RUSTV_TARGET_DIR=str(root))
    after = snapshot(out)
    assert len(after) == len(before)
    assert {p.parts[0] for p in after if after[p] != before[p]} == {first, last}

    solo = work / ("single.exe" if "-windows-" in first else "single")
    run(driver, work, "build", "--sdk-root", root, "--target", first, source, other, "-o", solo)
    check_target(solo, first)
    for flags, message in [
        (["--target", first, "--target", first], "duplicate target"),
        (["--target", first, "--target", last], "require --out-dir"),
        (["--all-targets"], "requires --out-dir"),
        (["--target", "../missing"], "invalid"),
        (["--target", "absent"], "absent"),
        (["--jobs", "0"], "--jobs"),
        (["--jobs", "65"], "--jobs"),
        (["--all-targets", "--target", first], "unexpected"),
        (["--sdk-root", root / first, "--target", last], "expected portable target"),
    ]:
        run(driver, work, "build", *flags, source, other, "-o", solo, fail=message)
    run(driver, work, "build", "--all-targets", "--out-dir", out,
        source, other, "-o", "../words", fail="single file name")
    run(driver, work, "build", "--target", first, source, other, "-o", source,
        fail="output aliases source")
    saved = work / "invalid" / first
    saved.mkdir(parents=True)
    for field in ("target: ", "host: ", "commit-hash: "):
        other_lines = [line for line in lines if not line.startswith(field)]
        for case, message in [
            (lines + [field + "extra"], "duplicate SDK field"),
            (other_lines, "missing SDK field"),
            ([field] + lines, "missing SDK field"),
        ]:
            (saved / "sdk.version").write_bytes(("\r\n".join(case) + "\r\n").encode("utf-8"))
            run(driver, work, "targets", "--sdk-root", saved.parent, fail=message + " " + field.rstrip())
    for prefix in ("host: ", "commit-hash: "):
        invalid = [prefix + "other" if line.startswith(prefix) else line for line in lines]
        (saved / "sdk.version").write_text("\n".join(invalid), encoding="utf-8")
        run(driver, work, "targets", "--sdk-root", saved.parent, fail="incompatible host")
    for kind, reason in [("rust url", "cargo is unavailable in the portable SDK"), ("sdk missing", "package missing")]:
        source.write_text(f"use {kind};\nfn main() {{}}\n", encoding="utf-8")
        run(driver, work, *build, fail=reason)
    assert not (work / ".rustv").exists()
    assert snapshot(out) == after

    # Native entry points and test harnesses also use the selected SDK for
    # each target. Leave --test with the entry point when parsing options.
    entry = work / "native.rv"
    entry.write_text(
        'use rust native;\n'
        'fn count() -> int { 42 }\n'
        'fn main() { println!("{}",count()); }\n'
        '#[test]\nfn check_count() { assert_eq!(count(),42); }\n',
        encoding="utf-8")
    for mode, flags in (("sample", []), ("checks", ["--test"])):
        dest = work / ("native " + mode)
        run(driver, work, "build", "--all-targets", "--out-dir", dest,
            "--native-host", entry, *flags, "-o", mode)
        for target in targets:
            binary = dest / target / (mode + (".exe" if "-windows-" in target else ""))
            check_target(binary, target)
            if target == host:
                result = subprocess.check_output([binary], text=True, timeout=20)
                if flags:
                    assert "1 passed" in result
                else:
                    assert result == "42\n"
    print(f"{stage} checked {len(targets)} targets, edits, errors and staging")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 tests/sdk/multi_target.py MULTI_SDK")
    for stage in ("rustv0", "rustv1"):
        with tempfile.TemporaryDirectory(prefix="rustv multi ") as directory:
            exercise(Path(sys.argv[1]).resolve(), stage, Path(directory))
