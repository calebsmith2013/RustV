# SPDX-License-Identifier: GPL-3.0-only
"""Check native workspace discovery, dependency graphs, locks and test isolation."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[2]
DRIVERS = [Path(p).resolve() for p in sys.argv[1:]] or [ROOT / f"build/rustv{i}" for i in range(3)]

with TemporaryDirectory(prefix="RustV workspace ") as tmp:
    base = Path(tmp)
    root = base / "team dir"
    manifest = root / "RustV.toml"
    core = root / "lib" / "math tools"
    engine = root / "lib" / "engine"
    app = root / "app"
    data = root / "data"
    for folder in [core, engine, app]:
        (folder / "src").mkdir(parents=True)
        (folder / "tests/fixtures").mkdir(parents=True)
    data.mkdir()
    definition = '[workspace]\nmembers = ["lib/math tools", "app", "lib/engine"]\n'
    manifest.write_text(definition)
    (data / "extra.rv").write_text('fn label() -> text { "ok" }\n')
    (core / "RustV.toml").write_text('[package]\nname = "math"\n')
    (core / "src/lib.rv").write_text("fn twice(int n) -> int { n + n }\n")
    engine_config = '[package]\nname = "model"\n[dependencies]\nmath = "../math tools"\n'
    (engine / "RustV.toml").write_text(engine_config)
    (engine / "src/lib.rv").write_text("fn score() -> int { twice(21) }\n")
    (app / "RustV.toml").write_text(
        '[package]\nname = "editor"\n[dependencies]\nmodel = "../lib/engine"\n'
        'math = "../lib/math tools"\nextra = "../data/extra.rv"\n')
    main = app / "src/main.rv"
    original = 'fn main() { print(label()); print(int_text(score())); }\n'
    main.write_text(original)
    for package, name in [(core, "math"), (app, "editor"), (engine, "model")]:
        (package / "tests/fixtures/id.txt").write_bytes(name.encode())
        (package / "tests/package.rv").write_text(
            "use std test;\nfn test_owner() -> result<unit> {\n"
            f'    test.equal(test.fixture("id.txt")?, "{name}");\n    ok(())\n}}\n')
    (app / "tests/app.rv").write_text(
        'use std test;\nfn test_model() { test.equal(score(), 42); }\n')

    def run(*args, driver=None, cwd=root, error=None, no_backend=False):
        env = os.environ.copy()
        if no_backend:
            env["PATH"] = str(base / "empty")
        result = subprocess.run([driver or DRIVERS[-1], *args], cwd=cwd,
                                capture_output=True, encoding="utf8", env=env, timeout=180)
        if error is None:
            assert result.returncode == 0, (args, result)
        else:
            assert result.returncode and error in result.stderr, (args, error, result)
        return result

    for driver in DRIVERS:
        run("check", "--fast", "--workspace", driver=driver, cwd=app / "src", no_backend=True)
        run("check", "--fast", "--workspace", manifest, driver=driver, cwd=base)
        run("check", "--fast", error="is a workspace", driver=driver)
        listing = run("sources", "--workspace", driver=driver).stdout
        assert listing.index("math\n") < listing.index("editor\n") < listing.index("model\n")
        assert listing.count("entry ") == 3 and listing.count("dependency ") == 4, listing
        result = run("test", "--workspace", "--list", cwd=engine / "tests/fixtures", driver=driver)
        assert result.stdout.count("test_owner") == 3 and result.stdout.count("test_model") == 1
        result = run("test", "--workspace", "--list", "--filter", "model", driver=driver)
        assert result.stdout.startswith("test_model") and "test_owner" not in result.stdout
        run("test", "--workspace", "--list", "--filter", "absent", driver=driver,
            error='no cases matched "absent"')
        expected = [
            {"from": "app", "alias": "extra", "path": "data/extra.rv"},
            {"from": "app", "alias": "math", "path": "lib/math tools"},
            {"from": "app", "alias": "model", "path": "lib/engine"},
            {"from": "lib/engine", "alias": "math", "path": "lib/math tools"},
        ]
        tree = json.loads(run("tree", "--workspace", "--json", "--package", "editor",
                              driver=driver).stdout)
        assert tree == {"packages": [{"name": "editor", "path": "app", "edges": expected}]}, tree
        tree = run("tree", app, driver=driver).stdout
        assert tree.startswith("editor (.)\n") and "    math (../lib/math tools) (*)\n" in tree, tree
        run("tree", "--json", "--json", app, error="usage: rustv tree", driver=driver)
        run("tree", "--unknown", app, error="usage: rustv tree", driver=driver)
        report = run("tree", "--json", "--workspace", driver=driver).stdout
        packages = json.loads(report)["packages"]
        assert [package["name"] for package in packages] == ["math", "editor", "model"]
        assert packages[1]["edges"] == expected
        run("lock", "--workspace", driver=driver)
        run("lock", "--check", "--workspace", driver=driver)
        assert not (root / "RustV.lock").exists()
        run("check", "--fast", "--locked", "--workspace", driver=driver, no_backend=True)
        run("check", "--workspace", "--package", "missing", error="unknown package", driver=driver)
        run("sources", "--workspace", "--package", "missing",
            error="Members include editor, math, model", driver=driver)
        run("sources", "--workspace", "--package", "editor", "--package", "math",
            error="duplicate --package", driver=driver)
        run("sources", "--workspace", "app", "lib", error="expected --workspace", driver=driver)

    selected = run("sources", "--workspace", "--package", "editor").stdout
    assert selected.count("entry ") == 1 and selected.count("dependency ") == 3
    run("check", "--workspace", "--locked")
    run("check", "--workspace", "--package", "math", "--incremental-dir", base / "cache")
    run("check", "--workspace", "--fast", "--incremental-dir", base, error="full checks")
    result = run("test", "--workspace", "--locked")
    assert result.stdout.count("ok  test_owner") == 3 and "ok  test_model" in result.stdout
    report = base / "all.info"
    combined = run("test", "--workspace", "--lcov", report)
    assert combined.stdout.count("RustV line coverage") == 1 and "0/3 lines" in combined.stdout, combined
    assert report.read_text().count("end_of_record") == 3
    run("test", "--workspace", "--lcov", report, "--package", "model", "--min-coverage", "1",
        error="coverage below the required 1%")
    assert report.read_text().count("end_of_record") == 1
    assert "engine" in report.read_text() and "math tools" not in report.read_text()
    previous = report.read_bytes()
    run("test", "--workspace", "--lcov", report, "--filter", "missing", error="no cases matched")
    assert report.read_bytes() == previous
    run("test", "--package", "model", error="needs --workspace")
    run("lock", "--workspace", "--locked", error="lock --check")
    run("sources", "--workspace", "--workspace", error="expected --workspace")

    # The manifest order is intentional. A test in the first package writes
    # a new regular source that would be used by both later packages.
    mutating = core / "tests/mutate.rv"
    mutating.write_text('use std fs;\nfn test_change() -> result<unit> {\n'
                        '    fs.create_text(path("src/during.rv"), "// new source")?;\n'
                        '    ok(())\n}\n')
    result = run("test", "--workspace", "--locked", "--lcov", report, error="out of date")
    assert report.read_bytes() == previous
    assert "ok  test_change" in result.stdout and "ok  test_model" not in result.stdout
    assert "2 of 3 workspace packages failed" in result.stderr
    mutating.unlink()
    (core / "src/during.rv").unlink()

    # Independent errors are all reported, even when the first member fails.
    case = core / "tests/bad.rv"
    case.write_text('fn test_first() -> result<unit> { err("deliberate") }\n')
    result = run("test", "--workspace", "--lcov", report, error="1 of 3 workspace packages failed: math")
    assert report.read_text().count("end_of_record") == 3
    assert "ok  test_model" in result.stdout and "FAILED  test_first" in result.stderr
    case.unlink()
    main.write_text("fn main() { let int a = true; }\n")
    broken = engine / "src/bad.rv"
    broken.write_text('fn other() -> int { "oops" }\n')
    result = run("check", "--fast", "--workspace", error="2 of 3 workspace packages failed")
    assert "editor:" in result.stderr and "model:" in result.stderr, result
    run("check", "--fast", "--workspace", "--package", "math")
    broken.unlink()
    main.write_text(original)

    # A failed preflight must leave earlier locks unchanged and run zero cases.
    source = core / "src/lib.rv"
    source.write_text(source.read_text() + "// changed\n")
    first = app / "RustV.lock"
    old = first.read_bytes()
    last = engine / "RustV.lock"
    saved = last.read_bytes()
    last.write_text("unrelated")
    run("lock", "--workspace", error="unrecognized")
    assert first.read_bytes() == old and last.read_bytes() == b"unrelated"
    assert not list(app.glob(".rustv-*"))
    last.write_bytes(saved)
    for command in ["test", "sources", "check", "tree"]:
        result = run(command, "--workspace", "--locked", error="out of date")
        assert not result.stdout, result
    run("lock", "--workspace", "--package", "editor")
    run("lock", "--workspace", "--check", error="out of date")
    run("lock", "--workspace")
    moved = base / "relocated"
    shutil.copytree(root, moved)
    run("check", "--locked", "--fast", "--workspace", cwd=moved / "app/src")
    run("lock", "--workspace", "--check", cwd=moved)
    assert run("tree", "--workspace", "--json", cwd=moved).stdout == run("tree", "--workspace", "--json").stdout

    child = engine / "tests"
    (child / ".git").write_text("gitdir: fake")
    run("check", "--fast", "--workspace", cwd=child, error="no [workspace]")
    run("check", "--fast", "--workspace", root, cwd=child)
    (child / ".git").unlink()
    (engine / "RustV.toml").write_text(engine_config.replace('name = "model"', 'name = "math"'))
    run("tree", "--workspace", error="duplicate package name")
    (engine / "RustV.toml").write_text(engine_config + 'editor = "../../app"\n')
    run("check", "--workspace", "--fast", error="local dependency cycle")
    (engine / "RustV.toml").write_text(engine_config)
    if os.name != "nt":
        (root / "alias").symlink_to(root / "lib", target_is_directory=True)
        manifest.write_text('[workspace]\nmembers = ["alias/engine"]\n')
        run("tree", "--workspace", error="member directory")
    for value, message in [
        ('[]', 'between 1 and 256'), ('"app"', 'between 1 and 256'),
        ('["app","app"]', 'duplicate workspace member'),
        ('["../team dir"]', 'relative directories'), ('["/etc"]', 'relative directories'),
        ('["Z:/lib"]', 'relative directories'), ('["."]', 'relative directories'),
        ('["data"]', 'needs its own'), ('["missing"]', 'member directory'),
        ('["app"]\n[package]\nname="bad"', 'workspace manifest key'),
        ('["app"]\nsiblings=["other"]', 'unknown workspace key'),
    ]:
        manifest.write_text(f"[workspace]\nmembers = {value}\n")
        run("tree", "--workspace", error=message)
    manifest.write_text('[workspace]\nsiblings=["old"]\n')
    run("tree", "--workspace", error="rustv project check")
print("Native workspace checks, dependency trees, isolated tests, lock staging and relocation passed")
