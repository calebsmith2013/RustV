# SPDX-License-Identifier: GPL-3.0-only
"""Qualify the relocated release kit on its advertised host."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tempfile

from portable_sdk import cache_environment, check_cache_entry


ROOT = Path(__file__).resolve().parents[1]
SUFFIX = ".exe" if os.name == "nt" else ""


def standalone_examples(driver, work):
    # Fast checks know signatures even for modules absent from a portable
    # kit. Link the single-file examples with the installed libraries.
    sources = sorted((ROOT / "examples").glob("*.rv"))
    assert sources
    app = work / ("example" + SUFFIX)
    for source in sources:
        subprocess.run([driver, "build", "--sdk-only", source, "-o", app],
                       cwd=work, check=True, timeout=180)
        assert app.is_file(), source
        app.unlink()
    print(f"{driver.name} linked {len(sources)} standalone examples with the portable SDK", flush=True)


def cached_link(driver, target, work):
    # A platform pack linked by a foreign driver cannot test the native
    # driver's permission field. Read and restore an entry on each host.
    cache = work / (driver.stem + " cache")
    source, program = work / "cached.rv", work / ("cached" + SUFFIX)
    source.write_text('fn main() { print("restored"); }\n', encoding="utf-8")
    command = [driver, "build", "--sdk-only", "--cache-dir", cache, source, "-o", program]
    env = cache_environment(target)
    subprocess.run(command, cwd=work, check=True, timeout=180, env=env)
    entry, = (cache / "rustv-v1" / target).glob("*.rvc")
    blob = check_cache_entry(entry, program)
    program.unlink()
    result = subprocess.run(command, cwd=work, check=True, timeout=180, env=env,
                            capture_output=True, text=True)
    assert f"reused {target} " in result.stderr, result.stderr
    assert program.read_bytes() == blob[68:]
    assert subprocess.check_output([program], cwd=work, text=True, timeout=15) == "restored\n"


def qualify(kit, target):
    version = (ROOT / "VERSION").read_text().strip()
    identity = (kit / "sdk.version").read_text().splitlines()
    assert f"host: {target}" in identity and f"target: {target}" in identity, identity
    assert (kit / "VERSION").read_text().strip() == version
    compiler = kit / "toolchain/rust/bin" / ("rustc" + SUFFIX)
    assert subprocess.check_output([compiler, "-vV"], text=True).splitlines() == identity[:identity.index(f"target: {target}")]
    for line in identity[identity.index("portable") + 1:]:
        digest, path = line.split("  ", 1)
        with (kit / path).open("rb") as source:
            assert hashlib.file_digest(source, "sha256").hexdigest() == digest, path
    drivers = [kit / (stage + SUFFIX) for stage in ("rustv0", "rustv1")]
    for driver in drivers:
        assert subprocess.check_output([driver, "--version"], text=True).strip() == f"rustv {version}"
        assert subprocess.check_output([driver, "targets"], text=True).strip() == target
        assert subprocess.check_output([driver, "--lantern"], text=True).strip() == "Lantern core"
    for suite, arguments in [("portable_sdk", [kit]), ("portable_data", [kit]),
                             ("reproducible", [drivers[1]]), ("incremental", [drivers[1]]),
                             ("project_docs", drivers), ("language_programs", [drivers[1]]),
                             ("lantern_tests", [drivers[1]]),
                             ("zip_writer", [kit]), ("sqlite_snapshot", drivers),
                             ("sqlite_store", drivers), ("local_http", drivers)]:
        subprocess.run([sys.executable, ROOT / "tests" / (suite + ".py"), *arguments],
                       cwd=ROOT, check=True, timeout=1200)
    # Exercise the installed importer and a multi-file application in a path with spaces.
    with tempfile.TemporaryDirectory(prefix="RustV portable ") as tmp:
        work = Path(tmp)
        standalone_examples(drivers[1], work)
        (work / "main.rv").write_text('fn main() { print(int_text(increment(41))); }\n', encoding="utf-8")
        (work / "other.rs").write_text('fn increment(n: u64) -> u64 { n + 1 }\n',
                                       encoding="utf-8")
        binary = work / ("mixed" + SUFFIX)
        for driver in drivers:
            if "prebuilt-runtime" not in identity:
                dest = work / "extra targets"
                result = subprocess.run([driver, "targets", "--export", dest, "--target", target],
                                        cwd=work, capture_output=True, text=True, timeout=30)
                assert result.returncode and "--prebuilt-runtime" in result.stderr, result.stderr
                assert not dest.exists()
            cached_link(driver, target, work)
            subprocess.run([driver, "build", "--sdk-only", "main.rv", "other.rs", "-o", binary],
                           cwd=work, check=True, timeout=180)
            assert subprocess.check_output([binary], cwd=work, text=True, timeout=15) == "42\n"
    for test in ("portable_host", "portable_programs"):
        subprocess.run([sys.executable, ROOT / "tests" / (test + ".py"), kit],
                       cwd=ROOT, check=True, timeout=1200)
    print(f"RustV {version} verified on {target}")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: python tests/portable_release.py KIT HOST")
    directory = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory(dir=directory.parent, prefix="release test ") as staging:
        moved = Path(staging) / "RustV SDK"
        directory.rename(moved)
        try:
            qualify(moved, sys.argv[2])
        finally:
            moved.rename(directory)
