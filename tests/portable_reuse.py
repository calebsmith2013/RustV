# SPDX-License-Identifier: GPL-3.0-only
"""Exercise cache hits, invalidation and staging with both portable compilers."""

import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from portable_sdk import SUFFIX, check_target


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
    env = os.environ.copy()
    for key in ("RUSTV_FORCE_REBUILD", "RUSTV_INCREMENTAL_DIR", "RUSTV_TARGET_DIR"):
        env.pop(key, None)

    def exe(target):
        return output / target / ("demo.exe" if "-windows-" in target else "demo")

    def build(expected, *, optimize=False, failure=None, **extra):
        args = [driver, "build", "--sdk-root", packs, "--cache-dir", cache,
                "--all-targets", "--out-dir", output, "--jobs", "1" if failure else "2",
                source, label, "-o", "demo"]
        if optimize:
            args.insert(2, "-O")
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
    blob = entry.read_bytes()
    # Check the v1 format independently of the driver's own reader.
    assert blob[64:68] == (exe(primary).stat().st_mode & 0o777 if os.name == "posix"
                          else 0).to_bytes(4, "little")
    assert blob[68:] == exe(primary).read_bytes()
    assert blob[32:64] == hashlib.sha256(blob[64:]).digest()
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
    build(set(), RUSTV_FORCE_REBUILD="1")
    build(set(), RUSTV_INCREMENTAL_DIR=str(work / "incremental"))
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
