# SPDX-License-Identifier: GPL-3.0-only
"""Exercise cache hits, invalidation and staging with both portable compilers."""

import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from portable_sdk import SUFFIX, cache_environment, check_cache_entry, check_target


def exercise(sdk, stage, work, primary, other, native):
    packs = work / "target packs"
    # Keep invalidation testing away from the installed SDK.
    for target in (primary, other):
        shutil.copytree(sdk / "targets" / target, packs / target)
    source = work / "main.rv"
    label = work / "label.rv"
    source.write_text("fn main() { print(label()); }\n", encoding="utf-8")
    label.write_text('fn label() -> text { return "one"; }\n', encoding="utf-8")
    cache = work / "build cache"
    output = work / "outputs"
    targets = {primary, other}
    driver = sdk / (stage + SUFFIX)
    env = cache_environment(*targets)

    def exe(target):
        return output / target / ("demo.exe" if "-windows-" in target else "demo")

    def build(expected, *, optimize=False, incremental=False, failure=None, **extra):
        args = [driver, "build", "--sdk-root", packs, "--cache-dir", cache,
                "--all-targets", "--out-dir", output, "--jobs", "1" if failure else "2",
                source, label, "-o", "demo"]
        if optimize:
            args.insert(2, "-O")
        if incremental:
            args.insert(2, "--incremental")
        run = subprocess.run(args, cwd=work, env={**env, **extra}, capture_output=True,
                             timeout=180, text=True)
        if failure is None:
            assert not run.returncode, run.stderr
        else:
            assert run.returncode and failure in run.stderr, run.stderr
        hits = {s.split()[1] for s in run.stderr.splitlines() if s.startswith("reused ")}
        assert expected == hits, (stage, expected, run.stderr)
        assert not list(output.rglob(".rustv-*"))

    def snapshot():
        return {target: hashlib.sha256(exe(target).read_bytes()).digest() for target in targets}

    def check_result(expected):
        # An SDK prepared on a different host (e.g. Windows MSVC) can
        # contain only foreign triples. Never execute them for this test.
        check_target(exe(primary), primary)
        if native:
            assert subprocess.check_output([exe(primary)], text=True, timeout=15) == expected

    build(set())
    for target in targets:
        check_target(exe(target), target)
    original = snapshot()
    shutil.rmtree(output)
    build(targets)
    assert original == snapshot()
    check_result("one\n")

    # An already correct executable should survive a cache hit. Make the
    # timestamp difference observable even on coarse filesystems.
    current = exe(primary)
    os.utime(current, (1_600_000_000, 1_600_000_000))
    before = current.stat()
    build(targets)
    assert current.stat().st_mtime_ns == before.st_mtime_ns, "rewrote identical output"
    assert current.stat().st_ino == before.st_ino
    damaged = bytearray(current.read_bytes())
    damaged[-1] ^= 1
    current.write_bytes(damaged)
    os.utime(current, ns=(before.st_mtime_ns, before.st_mtime_ns))
    build(targets)
    assert original == snapshot(), "accepted changed output with the same size and mtime"
    if os.name == "posix":
        current.chmod(0o600)
        build(targets)
        assert current.stat().st_mode & 0o777 == before.st_mode & 0o777
        alias = work / "other name"
        os.link(current, alias)
        build(targets)
        assert not alias.samefile(current), "retained a writable alias"
        alias.unlink()

    # The ordinary cache still tracks the full source bytes.
    label.write_text('// one\nfn label() -> text { return "one"; }\n', encoding="utf-8")
    build(set())
    check_result("one\n")

    build(set(), optimize=True)
    build(targets, optimize=True)
    build(set())
    asset = work / "message.txt"
    asset.write_text("cat", encoding="utf-8")
    label.write_text('fn label() -> text { return embed_text("message.txt"); }\n', encoding="utf-8")
    build(set())
    build(targets)
    check_result("cat\n")
    stamp = asset.stat().st_mtime_ns
    asset.write_text("dog", encoding="utf-8")
    os.utime(asset, ns=(stamp, stamp))
    build(set())
    check_result("dog\n")
    build(targets)
    build(set(), incremental=True)
    build(targets, incremental=True)
    asset.write_text("owl", encoding="utf-8")
    os.utime(asset, ns=(stamp, stamp))
    build(set(), incremental=True)
    check_result("owl\n")
    label.write_text('fn label() -> text { return "one"; }\n', encoding="utf-8")
    build(set())

    # No size or mtime shortcut on source changes.
    original_time = label.stat().st_mtime_ns
    label.write_text('fn label() -> text { return "two"; }\n', encoding="utf-8")
    os.utime(label, ns=(original_time, original_time))
    build(set())
    check_result("two\n")
    build(targets)
    assert len(list(cache.rglob("*.rvc"))) == len(targets)
    entry, = (cache / "rustv-v1" / primary).glob("*.rvc")
    blob = check_cache_entry(entry, exe(primary))
    # Even a matching digest is insufficient if the payload is empty.
    entry.write_bytes(blob[:32] + hashlib.sha256(blob[64:68]).digest() + blob[64:68])
    build({other})
    check_result("two\n")
    entry.write_bytes(blob[:-1])
    build({other})
    entry.write_bytes(blob[:-1] + bytes([blob[-1] ^ 1]))
    build({other})
    entry.write_bytes(b"truncated")
    build({other})
    entry.write_bytes(blob)
    build(targets)
    assert exe(primary).read_bytes() == blob[68:]

    # SDK metadata and any new candidate library affect only that target.
    with (packs / other / "sdk.version").open("a", encoding="utf-8") as f:
        f.write("\nextra sdk marker\n")
    build({primary})
    candidate = packs / primary / "stdlib-deps" / "unused.txt"
    candidate.write_text("new", encoding="utf-8")
    build({other})
    build(targets)
    # The runtime and its native Windows adapter are inputs to a link too.
    for target in sorted(targets):
        runtime = packs / target / "runtime"
        if runtime.is_dir():
            changed = runtime / "link-input.txt"
            changed.write_bytes(b"new")
            build(targets - {target})
            build(targets)
            changed.unlink()
            build(targets - {target})
            build(targets)
    os.utime(current, (1_600_000_000, 1_600_000_000))
    forced = current.stat().st_mtime_ns
    build(set(), RUSTV_FORCE_REBUILD="1")
    assert current.stat().st_mtime_ns != forced, "force rebuild kept old output"
    build(set(), RUSTV_INCREMENTAL_DIR=str(work / "incremental"))
    build(set(), LD_LIBRARY_PATH=str(work / "other-libs"))
    build(targets)

    # Intermediate compilation and exact executable restores can coexist.
    # The opt-in has its own key, even if a plain build just populated it.
    build(set(), incremental=True)
    build(targets, incremental=True)
    root = cache / "rustv-incremental"
    slots = {}
    for target in targets:
        slot, = (root / target / "rustv-app").iterdir()
        assert any(slot.iterdir())
        slots[target] = slot
    assert not list(root.rglob("*.rs"))
    label.write_text('fn label() -> text { return "three"; }\n', encoding="utf-8")
    build(set(), incremental=True)
    check_result("three\n")
    previous = snapshot()
    for target in targets:
        assert list((root / target / "rustv-app").iterdir()) == [slots[target]]
        exe(target).unlink()
    build(targets, incremental=True)
    assert snapshot() == previous

    # An incremental build translates first. An edit with identical
    # backend inputs should restore both deleted executables.
    formatted = '// π\nfn label() -> text {\n    return  "three"; // same result\n}\n'
    label.write_text(formatted, encoding="utf-8")
    shutil.rmtree(output)
    build(targets, incremental=True)
    assert snapshot() == previous
    check_result("three\n")

    # A parse failure must never select an older successful translation.
    label.write_text(formatted + "fn incomplete() {\n", encoding="utf-8")
    build(set(), incremental=True, failure="label.rv:")
    assert snapshot() == previous
    label.write_text(formatted, encoding="utf-8")
    build(targets, incremental=True)

    # Adding unused imports changes the link inputs. Their order is immaterial.
    imports = "use std text;\nuse std math;\n"
    label.write_text(imports + formatted, encoding="utf-8")
    build(set(), incremental=True)
    label.write_text("use std math;\nuse std text;\n" + formatted, encoding="utf-8")
    build(targets, incremental=True)
    if all((packs / target / "packages/libhost_metrics.rlib").is_file() for target in targets):
        label.write_text(imports + "use sdk host_metrics;\n" + formatted, encoding="utf-8")
        build(set(), incremental=True)
        build(targets, incremental=True)
    # A comment marker inside a string is part of the program.
    label.write_text(formatted.replace('"three"', '"// three"'), encoding="utf-8")
    build(set(), incremental=True)
    check_result("// three\n")
    label.write_text(formatted, encoding="utf-8")
    build(set(), incremental=True)
    check_result("three\n")

    # Lantern builds still include source bytes in the incremental key.
    if all((packs / target / "librustv_lantern.rlib").is_file() for target in targets):
        scene = "use lantern;\n" + formatted
        label.write_text(scene, encoding="utf-8")
        build(set(), incremental=True)
        label.write_text("// scene\n" + scene, encoding="utf-8")
        build(set(), incremental=True)
        build(targets, incremental=True)
        check_result("three\n")
    previous = snapshot()

    # Keep locations on the original RustV file after staging the translation.
    label.write_text("fn label() -> text {\n    return 42;\n}\n", encoding="utf-8")
    build(set(), incremental=True, failure="label.rv:2:12:")
    assert snapshot() == previous
    assert not list(root.rglob("*.rs"))

    # Concurrent jobs and interrupted builds can own this path. Never
    # compile, overwrite or remove that file, even after a failed link.
    busy = slots[primary] / "rustv-module.rs"
    busy.write_bytes(b'compile_error!("busy");\n')
    label.write_text('fn label() -> text { return "two"; }\n', encoding="utf-8")
    build(set(), incremental=True)
    check_result("two\n")
    assert busy.read_bytes() == b'compile_error!("busy");\n'
    busy.unlink()
    build(set(), incremental=True, RUSTV_FORCE_REBUILD="1")
    build(targets, incremental=True)
    build(set(), incremental=True, failure="or RUSTV_INCREMENTAL_DIR", RUSTV_INCREMENTAL_DIR=str(root))
    build(set())
    build(targets)

    # A restored first target cannot leak through a failed second link.
    first, last = sorted(targets)
    exe(first).write_bytes(b"old output to preserve")
    saved = snapshot()
    linker = "CARGO_TARGET_" + last.upper().replace("-", "_") + "_LINKER"
    build({first}, failure=last, **{linker: str(work / "absent")})
    assert saved == snapshot()
    build(targets)
    check_result("two\n")

    # A corrupt installed pack must still fail validation before cache lookup.
    (packs / other / "librustv_std.rlib").unlink()
    build(set(), failure="librustv_std.rlib")
    assert not list(cache.rglob("*.tmp"))
    print(f"{stage} passed cache reuse, corruption, source and SDK edits, and link failure")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 tests/portable_reuse.py MULTI_SDK")
    sdk = Path(sys.argv[1]).resolve()
    packs = sorted((sdk / "targets").glob("*/sdk.version"))
    if len(packs) < 2:
        sys.exit("portable reuse needs at least two installed target packs")
    fields = packs[0].read_text(encoding="utf-8").splitlines()
    host = next(line.split()[1] for line in fields if line.startswith("host: "))
    primary = next((p.parent.name for p in packs if p.parent.name == host), packs[0].parent.name)
    others = [p.parent for p in packs if p.parent.name != primary]
    other = next((p for p in others if (p / "runtime").is_dir()), others[0]).name
    for stage in ("rustv0", "rustv1"):
        with tempfile.TemporaryDirectory(prefix="rustv reuse ") as td:
            exercise(sdk, stage, Path(td), primary, other, primary == host)
