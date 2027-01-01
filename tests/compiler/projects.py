# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the public CLI with explicit, discovered and local-dependency projects."""
from pathlib import Path
import os
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
driver = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "build/rustv").resolve()

with tempfile.TemporaryDirectory(prefix="RustV projects ") as tmp:
    work = Path(tmp)

    def run(*args, cwd=work, error=None):
        result = subprocess.run([driver, *args], cwd=cwd, capture_output=True, text=True, timeout=120)
        if error is None:
            assert result.returncode == 0, (args, result)
        else:
            assert result.returncode and error in result.stderr, (args, error, result)
        return result.stdout.strip()

    root = work / "tea room"
    run("new", root)
    manifest = root / "RustV.toml"
    original = manifest.read_text()
    assert 'name = "tea_room"' in original
    assert run("run", cwd=root) == "Hello, RustV!"
    run("new", root, error="cannot create")
    assert manifest.read_text() == original
    app = root / "main.rv"
    app.write_text('fn main() { print(int_text(score(20))); }\n')
    helper = root / "points.rv"
    helper.write_text("fn score(int n) -> int { return n * 2; }\n")
    for file in ["broken_test.rv", ".ignore.rv", "broken.test.rv"]:
        (root / file).write_text("invalid")
    run("check", app, error="score")
    run("check", app, helper)
    run("check", root)
    run("check", manifest)
    listing = run("sources", root)
    assert "entry " in listing and "points.rv" in listing and "broken" not in listing
    assert run("run", root) == "40"
    run("build", cwd=root)
    binary = root / ".rustv/build" / ("tea_room.exe" if os.name == "nt" else "tea_room")
    assert subprocess.check_output([binary], text=True).strip() == "40"
    run("build", root, "-o", manifest, error="aliases")
    assert manifest.read_text() == original
    run("build", root, "-o", helper, error="aliases")
    assert "fn score" in helper.read_text()
    run("new", "--lib", "counter")
    dep = work / "counter/lib.rv"
    run("check", "--lib", dep.parent)
    manifest.write_text(original + '\nsources = ["points.rv"]\n[dependencies]\n'
                        'counter = {path = "../counter"}\n')
    (root / "old.rv").write_text("invalid")
    helper.write_text("fn score(int n) -> int { return double(n) + 2; }\n")
    assert "dependency " in run("sources", root)
    sub = root / "nested"
    sub.mkdir()
    assert run("run", cwd=sub) == "42"
    (work / "counter/RustV.toml").write_text('[dependencies]\nback = "../tea room"\n')
    run("check", root, error="cycle")
    chain = [root.resolve(), (work / "counter").resolve(), root.resolve()]
    run("sources", root, error="local dependency cycle: " + " -> ".join(map(str, chain)))

    # Visit shared directories once, resolve aliases by first encounter and
    # preserve the error order of the independent Rust seed.
    graph = work / "project walk"
    for directory in ["app", "left", "right", "shared.rv"]:
        package = graph / directory
        package.mkdir(parents=True)
        (package / "lib.rv").write_text("// " + directory + "\n")
    tree = graph / "app"
    deps = tree / "RustV.toml"
    deps.write_text('[dependencies]\nz = "../right"\na = "../left"\n')
    for side in ["left", "right"]:
        (graph / side / "RustV.toml").write_text('[dependencies]\nchild = "../shared.rv"\n')
    listing = run("sources", tree).splitlines()[1:]
    assert [Path(row.split(" ", 1)[1]).parent.name for row in listing] == [
        "app", "left", "shared.rv", "right"
    ], listing
    assert [row.split()[0] for row in listing] == ["entry"] + ["dependency"] * 3
    (graph / "shared.rv/RustV.toml").write_text('[dependencies]\nloop = "../left"\n')
    deps.write_text('[dependencies]\nz = "missing"\na = "../left"\n')
    chain = [tree, graph / "left", graph / "shared.rv", graph / "left"]
    run("sources", tree, error="local dependency cycle: " + " -> ".join(str(p.resolve()) for p in chain))
    (graph / "file.txt").write_text("\n")
    deps.write_text('[dependencies]\na = "../file.txt"\n')
    run("sources", tree, error="dependency a must point to a .rv file or project directory")

    for value, error in [
        ('name = "bad"', "duplicate"),
        ('entry = "../counter/lib.rv"', "relative"),
        ('sorces = []', "unknown package key"),
        ('sources = ["not-found.rv"]', "not-found.rv"),
        ('[dependencies]\nabsent = "missing"', "absent"),
        ('[dependencies]\ninvalid = { git = "example" }', "dependency key"),
    ]:
        manifest.write_text(original + value + "\n")
        run("check", root, error=error)
    # The compiler stops after the first extra byte, including in the
    # middle of an otherwise valid comment.
    manifest.write_text("#" * 65537)
    run("sources", root, error="exceeds 64 KiB")
    manifest.write_text("#" * 65536)
    assert run("sources", root).startswith("tea_room\n")
    manifest.write_text(original)
    # Canonical aliases in an explicit source list count as one input.
    limit = work / "source count"
    limit.mkdir()
    (limit / "main.rv").write_text("fn main() {}")
    (limit / "part.rv").write_text("")
    (limit / "src").mkdir()
    (limit / "src/extra.rv").write_text("")
    (limit / "RustV.toml").write_text(
        '[package]\nsources=["part.rv","part.rv","src//extra.rv","src/./extra.rv"]\n')
    listing = run("sources", limit)
    assert listing.count("part.rv") == listing.count("extra.rv") == 1
    single = work / "plain"
    single.mkdir()
    (single / "main.rv").write_text('fn main() { print(tag()); }')
    (single / "helper.rv").write_text('fn tag() -> text { return "ready"; }')
    if os.name != "nt":
        (single / "ignore.rv").symlink_to(root / "old.rv")
    assert run("run", single) == "ready"
    # A src-only library has the same entry, tests and fixtures when
    # selected from the root, from src, or from its tests directory.
    layout = work / "layout"
    source = layout / "src"
    cases = layout / "tests"
    source.mkdir(parents=True)
    (cases / "fixtures").mkdir(parents=True)
    (source / "lib.rv").write_text('fn tag() -> text { return "ready"; }\n')
    (cases / "fixtures/label.txt").write_bytes(b"ready")
    (cases / "title.rv").write_text('''use std test;
fn test_title() -> result<unit> {
    test.equal(tag(), test.fixture("label.txt")?);
    return ok(());
}
''')
    for cwd in [layout, source, cases]:
        listing = run("sources", cwd=cwd).replace("\\", "/")
        assert listing.startswith("layout\nentry ") and listing.endswith("/src/lib.rv"), listing
        assert run("test", "--list", cwd=cwd).startswith("test_title")
    assert "1 passed" in run("test", cwd=source)
    (layout / "RustV.toml").write_text('[package]\nname = "nested"\n[dependencies]\ncounter = "../counter/lib.rv"\n')
    for cwd in [source, cases]:
        listing = run("sources", cwd=cwd)
        assert listing.startswith("nested\n") and "dependency " in listing, listing
    isolated = layout / "separate"
    isolated.mkdir()
    (isolated / ".git").write_text("gitdir: unused")
    run("sources", cwd=isolated, error="select a .rv file or project")
    (isolated / "main.rv").write_text("fn main() {}")
    assert run("sources", cwd=isolated).startswith("separate\n")
    # Explicitly prefer the nested application. Its tests still belong to
    # the parent manifest until a worktree boundary intervenes.
    inner = layout / "unit 🚀"
    nested_tests = inner / "tests"
    nested_tests.mkdir(parents=True)
    (inner / "main.rv").write_text("fn main() {}")
    assert run("sources", cwd=inner).startswith("unit__\n")
    assert run("sources", cwd=nested_tests).startswith("nested\n")
    (inner / ".git").write_text("gitdir: unused")
    assert run("sources", cwd=nested_tests).startswith("unit__\n")
    (nested_tests / ".git").mkdir()
    run("sources", cwd=nested_tests, error="select a .rv file or project")
    (nested_tests / "RustV.toml").write_text('[package]\nname = "cases"\n')
    (nested_tests / "lib.rv").write_text("fn check() {}")
    assert run("sources", cwd=nested_tests).startswith("cases\n")
    run("new", "--lantern", "--template", "garden", "song")
    game = work / "song/main.rv"
    original_game = game.read_text()
    head = "fn main() -> result<unit> {"
    assert head in original_game
    game.write_text(original_game.replace(head, head + "\n    let points = score(21);"))
    (game.parent / "score.rv").write_text("fn score(int n) -> int { return n * 2; }\n")
    run("check", game.parent)
    run("check", cwd=game.parent)
    print("Project commands passed discovery, default paths, manifests, local dependencies, cycles and output protection.")
