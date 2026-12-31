# SPDX-License-Identifier: GPL-3.0-only
"""Edit a multi-file project and a dependency without discarding unrelated work."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

from module_examples import STAGES, SUFFIX

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "sdk"))
from portable_sdk import cache_environment


def rewrite(path, contents):
    stamp = path.stat()
    path.write_text(contents, encoding="utf-8")
    os.utime(path, ns=(stamp.st_atime_ns, stamp.st_mtime_ns))


def objects(slot):
    # On Linux the backend hard-links reusable objects into the new session.
    # Ignore earlier sessions that are still waiting for garbage collection.
    sessions = [p.parent for p in slot.rglob("work-products.bin")]
    if not sessions:
        return set()
    current = max(sessions, key=lambda p: p.name)
    return {(s.st_dev, s.st_ino, s.st_mtime_ns)
            for file in current.glob("*.o") for s in [file.stat()]}


def exercise(driver, work):
    app, shared, cache = work / "app", work / "shared", work / "cache files"
    output = work / ("sample" + SUFFIX)
    app.mkdir()
    shared.mkdir()
    (app / "RustV.toml").write_text(
        '[package]\nname = "sample"\n[dependencies]\nshared = "../shared"\n')
    (shared / "lib.rv").write_text(
        'module message;\npub fn value() -> text { embed_text("value.txt") }\n')
    asset = shared / "value.txt"
    asset.write_text("hello")
    totals = app / "totals.rv"
    totals.write_text("fn quantity() -> int { 40 + 2 }\n")
    terms = []
    for i in range(1, 13):
        (app / f"seed_{i}.rv").write_text(f"fn scale_{i}(int a) -> int {{ a * {i} }}\n")
        terms.append(f"scale_{i}(quantity())")
    (app / "main.rv").write_text("use local message;\nfn main() { let count = "
                                 + " + ".join(terms) + '; print(f"{message.value()} {count}"); }\n')

    help_text = subprocess.check_output([driver, "--help"], text=True, timeout=30)
    assert "--incremental-dir" in help_text
    portable = "portable SDK" in help_text
    targets = subprocess.check_output([driver, "targets"], text=True).split() if portable else []
    env = cache_environment(*targets)
    ignored = work / "unused"
    flags = ["--incremental-dir", cache]

    def run(*args, fail=None, **extra):
        result = subprocess.run([driver, *args], cwd=work, env=dict(env, **extra),
                                timeout=240, text=True, capture_output=True)
        if fail:
            assert result.returncode and fail in result.stderr, result
        else:
            assert result.returncode == 0, result
        return result.stderr

    def build(expected, *args, directory=app, **extra):
        output.unlink(missing_ok=True)
        log = run("build", *args, directory, "-o", output, **extra)
        assert subprocess.check_output([output], text=True, timeout=30) == expected + "\n"
        return log

    run("check", app, RUSTV_INCREMENTAL_DIR=str(ignored))
    if os.name != "nt":
        invalid = work / os.fsdecode(b"cache-\xff")
        issue = "UTF-8 incremental directory"
        errors = run("check", app, "--incremental-dir", invalid, fail=issue)
        errors += run("build", app, "-o", output, RUSTV_INCREMENTAL_DIR=str(invalid), fail=issue)
        assert "panicked" not in errors and not invalid.exists(), errors
        run("check", app, RUSTV_INCREMENTAL_DIR=str(invalid))
    run("check", app, *flags)
    run("build", *flags, *flags, app, "-o", output, fail="duplicate")
    run("build", "--incremental-dir", "", app, "-o", output, fail="--incremental-dir")
    build("hello 3276", *flags, RUSTV_INCREMENTAL_DIR=str(ignored))
    assert not ignored.exists()
    modules, = cache.rglob("rustv-app")
    checks, = cache.rglob("rustv-check")
    slot, = modules.iterdir()
    assert len(list(checks.iterdir())) == 1 and any(slot.iterdir())
    before = objects(slot)
    rewrite(asset, "world")
    build("world 3276", RUSTV_INCREMENTAL_DIR=str(cache))
    after_asset = objects(slot)
    rewrite(totals, "fn quantity() -> int { 40 + 3 }\n")
    build("world 3354", *flags)
    after_edit = objects(slot)
    # A new first source changes the ordered file list and shifts every index.
    earlier = app / "a.rv"
    earlier.write_text("fn added() -> int { 17 }\n")
    build("world 3354", *flags)
    after_add = objects(slot)
    if sys.platform.startswith("linux") and len(before) > 2:
        reused = [len(old & new) for old, new in
                  [(before, after_asset), (after_asset, after_edit), (after_edit, after_add)]]
        print(driver.name, "objects reused after asset, source and file-list edits", reused)
        assert all(reused) and after_asset != before and after_edit != after_asset
    earlier.unlink()
    run("check", *flags, app)
    assert list(modules.iterdir()) == [slot] and len(list(checks.iterdir())) == 1

    # A failed translation or backend check must still name the original file.
    totals.write_text("fn quantity() -> int { unknown_number() }\n")
    for args in [("check", *flags, app), ("build", *flags, app, "-o", output)]:
        log = run(*args, fail="totals.rv:")
        assert "rustv-module.rs" not in log
    assert not list(cache.rglob("rustv-module.rs"))
    totals.write_text("fn quantity() -> int { 40 + 4 }\n")
    sentinel = slot / "rustv-module.rs"
    sentinel.write_text("busy")
    build("world 3432", *flags)
    assert sentinel.read_text() == "busy"
    sentinel.unlink()
    build("world 3432", "--incremental-dir", ignored, RUSTV_FORCE_REBUILD="1")
    assert not ignored.exists()
    build("world 3432", *flags, "-O")
    assert len(list(modules.iterdir())) == 2
    copy = work / "second"
    shutil.copytree(app, copy)
    build("world 3432", *flags, directory=copy)
    assert len(list(modules.iterdir())) == 3 and not list(cache.rglob("*.rs"))

    if portable:
        links = work / "links"
        options = ["--cache-dir", links, "--incremental"]
        run("build", *flags, *options, app, "-o", output, fail="--incremental-dir")
        assert "reused " not in build("world 3432", *options)
        entry, = links.rglob("*.rvc")
        totals.write_text("fn quantity() -> int { 40 +4 } // formatting\n")
        assert "reused " in build("world 3432", *options)
        totals.write_text("// moved\nfn quantity()->int {40+4}\n")
        assert "reused " not in build("world 3432", *options)
        totals.write_text("// still here\nfn quantity()->int {40+4}\n")
        assert "reused " in build("world 3432", *options)
        earlier.write_text("fn added() -> int { 17 }\n")
        assert "reused " not in build("world 3432", *options)
        rewrite(asset, "again")
        assert "reused " not in build("again 3432", *options)
        earlier.unlink()
        assert "reused " not in build("again 3432", *options)
        assert "reused " in build("again 3432", *options)
        assert list(links.rglob("*.rvc")) == [entry]
        root, = links.rglob("rustv-app")
        assert len(list(root.iterdir())) == 1


for stage in STAGES:
    with tempfile.TemporaryDirectory(prefix="RustV incremental ") as temp:
        exercise(stage, Path(temp))
    print(stage.name, "passed project incremental builds, checks, recovery and isolation")
