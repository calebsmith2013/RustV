# SPDX-License-Identifier: GPL-3.0-only
"""Qualified local names, shared private declarations, imports and diagnostics."""
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
driver = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "build/rustv").resolve()
example = ROOT / "examples/modules"
expected = "Day 32 / Night 26\nBase 13\nCoins 5\n"

with tempfile.TemporaryDirectory(prefix="RustV local imports ") as tmp:
    root = Path(tmp)

    def run(*args, error=None, cwd=root):
        result = subprocess.run([driver, *args], cwd=cwd, text=True, capture_output=True, timeout=120)
        if error:
            assert result.returncode and error in result.stderr, (args, error, result)
            assert error == "reserved for local modules" or "__rv_local_" not in result.stderr, result
        else:
            assert result.returncode == 0, (args, result)
        return result.stderr if error else result.stdout

    assert run("run", example) == expected
    assert "night.test_score" in run("test", example, "--filter", "night.")
    sources = sorted(example.glob("*.rv"))
    run("emit-module", *sources, "-o", "a.rs")
    run("emit-module", *reversed(sources), "-o", "b.rs")
    assert (root / "a.rs").read_bytes() == (root / "b.rs").read_bytes()
    # Test a package boundary with both an alias and a cross-file constant.
    dep = root / "common"
    dep.mkdir()
    (dep / "lib.rv").write_text('''module pantry;
pub const EXTRA: int = 2;
pub struct Parcel<T>(T score);
pub fn get<T>(Parcel<T> parcel) -> T { return parcel.score; }
fn score() -> int { return 1; }
pub fn apply(int n, fn(int) -> int action) -> int { return action(n) + score(); }
''')
    (root / "RustV.toml").write_text('[dependencies]\ncommon = "./common"\n')
    main = root / "main.rv"
    good = '''use local pantry as supply;
use local order;
use std test;
fn main() {
    let row = supply.Parcel(39);
    test.equal(supply.get(row), 39);
    test.equal(order.add(supply.get(row)), 42);
    test.equal(order.field(), 3);
    test.equal(order.named(), 11);
    test.equal(order.same_name(), 23);
    test.equal(order.Paired((17, true)).score.0, 17);
    test.equal(order.score(), 1);
    print(f"{supply.EXTRA} packs");
}
'''
    main.write_text(good)
    order = root / "order.rv"
    order.write_text('''module order;
use local pantry as food;
use std text as supply;
pub struct Record(int score);
pub struct Paired((int, bool) score);
pub fn score() -> int { return 1; }
pub fn same_name() -> int {
    let score = Record(23);
    return score.score;
}
pub fn add(int n) -> int { return food.apply(n, |x| x + food.EXTRA); }
pub fn field() -> int {
    let row = Record(3);
    let label = supply.ascii_lower("SCORE");
    return row.score;
}
pub fn named() -> int {
    let score = 11;
    let row = Record::{score};
    let Record::{score: other} = row;
    return other;
}
''')
    assert run("run") == "2 packs\n"
    run("fmt")
    run("fmt", "--check")
    assert run("run") == "2 packs\n"
    for bad, message in [
        ("use local panrty;", "did you mean " + chr(96) + "pantry" + chr(96)),
        ("use local pantry as p;\nuse local order as p;", "module alias p"),
        ("use local pantry as p;\nuse std text as p;", "module alias p"),
        ("use std text as p;\nuse local pantry as p;", "module alias p"),
        ("use local pantry as lantern;", "reserved module alias"),
        ("use local pantry as p", "expected ;"),
        ("use local pantry;\nfn main() { pantry.score(); }", "pantry.score is private"),
        ("use local pantry;\nfn main() { pantry.aplpy(); }", "did you mean " + chr(96) + "apply" + chr(96)),
        ("use local pantry;\nfn main() { print(int_text(pantry.EXTRA)); }\nfn __rv_local_6_pantry_score() {}", "reserved for local modules"),
        ("use local pantry;\nfn main() { pantry.apply(1); }", "pantry.apply"),
    ]:
        main.write_text(bad)
        err = run("check", error=message)
        assert "main.rv:" in err, err
        if "is private" in message:
            assert ":2:20:" in err and "pub" in err, err
    main.write_text(good)
    duplicate = root / "duplicate.rv"
    duplicate.write_text("module order;\npub fn score() {}")
    run("check", error="duplicate declaration order.score")
    duplicate.write_text("module order;\nfn test_score() -> bool { return score() == 1; }")
    (root / "tests").mkdir()
    (root / "tests/more.rv").write_text("module other; fn test_score() -> bool { return true; }")
    assert "2 passed, 0 failed" in run("test")
    duplicate.write_text("module order;\npub fn broken() -> int { return score(1); }")
    run("check", error="order.score")
    duplicate.write_text("module ;")
    run("check", error="expected a module name")
    duplicate.unlink()
    main.write_text('use local order;\nfn main(){ print(order.Record(2)); }\n')
    run("check", error="order.Record")
    print(driver.name, "local imports, privacy, generic records, callbacks, aliases and isolated cases passed")
