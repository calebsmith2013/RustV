# SPDX-License-Identifier: GPL-3.0-only
"""Compare derived record and enum ordering with lexicographic tuples."""
from itertools import product
import json
import os
from pathlib import Path
import random
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


def check(source, error=None, extra=None):
    probe = work / "probe.rv"
    probe.write_text(source, encoding="utf-8")
    baseline = None
    for driver in STAGES:
        result = subprocess.run([driver, "check", "--fast", "--lib", "--json", probe,
                                 *([extra] if extra else [])], env=dict(os.environ, PATH=""),
                                capture_output=True, text=True, timeout=45)
        assert result.returncode == int(error is not None) and not result.stderr, result
        issues = json.loads(result.stdout)["diagnostics"]
        if baseline is None:
            baseline = issues
        assert issues == baseline, (issues, baseline)
        if error:
            assert any(error in issue["message"] for issue in issues), (source, issues)


def oracle():
    values = [(0,)] + [(1, i) for i in range(4)] + [(2, x, y) for x, y in product(range(4), repeat=2)]
    rows = list(product(range(3), values))
    rows += rows[::5]
    random.Random(618).shuffle(rows)
    tagged = []
    for group, value in rows:
        if value[0] == 0:
            entry = "Zone::Open"
        elif value[0] == 1:
            entry = f"Zone::Fixed({value[1]})"
        else:
            entry = f"Zone::Point::{{ y: {value[2]}, x: {value[1]} }}"
        tagged.append(f"Key({group}, {entry})")
    ranks = [sorted(set(rows)).index(row) for row in rows]
    source = """ord enum Zone { Open, Fixed(int), Point { int x, int y } }
ord struct Key(int group, Zone place);
fn main() -> result<unit> {
    let data = [VALUES];
    let ranks = [RANKS];
    for i, a in data {
        for j, b in data {
            if (a < b) != (ranks[i] < ranks[j]) || (a == b) != (ranks[i] == ranks[j]) ||
               (a >= b) != (ranks[i] >= ranks[j]) { return err("order"); }
        }
    }
    let mut items = data;
    list_sort(items);
    if !list_is_sorted(items) || set_len(set_from(items)) != COUNT { return err("sort"); }
    print("lexicographic order ok");
    ok(())
}
"""
    return source.replace("VALUES", ", ".join(tagged)).replace(
        "RANKS", ", ".join(map(str, ranks))).replace("COUNT", str(len(set(rows)))), len(rows)**2


with TemporaryDirectory(prefix="RustV ordering ") as folder:
    work = Path(folder)
    fixture = ROOT / "tests/ordered_types.rv"
    program(work, fixture, "ordered records and variants ok\n")
    program(work, ROOT / "tests/ordered_library.rv", "library keys ok\n")
    check("use std geo; fn bad(set<geo.Point> points) {}", "totally ordered")
    check("use std geo; fn bad(geo.Point a, geo.Point b) -> bool { a < b }", "requires a type with an ordering")
    check("use std grid; struct Plain(int n); fn bad(grid.Grid<Plain> g) -> bool { g == g }", "comparable type")
    check("use std graph; fn bad(graph.Graph<int> g) -> bool { g == g }", "comparable type")
    check("use std grid as b; fn same(b.Grid<b.Cell> g) -> bool { g == g }")
    rendered = {subprocess.check_output([stage, "fmt", "--stdout", fixture], text=True) for stage in STAGES}
    formatted, = rendered
    assert "ord enum Ticket" in formatted and "ord struct Tagged<T>" in formatted, formatted
    check(formatted)
    code, count = oracle()
    generated = work / "pairs.rv"
    generated.write_text(code, encoding="utf-8")
    program(work, generated, "lexicographic order ok\n")

    check("ord copy enum Flag { Empty, Set(int) } fn union(set<Flag> values) {}")
    check("ord struct Key<T>(T item); fn compare(Key<f64> a, Key<f64> b) -> bool { a < b }")
    check("ord enum Key<T> { Empty, Filled(T) } fn is_sorted<T: ord>(list<Key<T>> items) -> bool { list_is_sorted(items) }")
    for case in [
        "ord struct Key(f64 value);",
        "ord struct Key<T>(T name, list<option<f32>> values);",
        "ord enum Key { Ready, Broken { f32 item } }",
        "ord enum Key { Broken(option<f64>) }",
        "type Values = list<Plain>; struct Plain(int n); ord struct Key(Values v);",
        "eq struct Plain(int n); ord struct Key(Plain p);",
        "ord struct Key(map<int, text> table);",
        "ord struct Key(fn(int) -> int transform);",
        "ord struct Key<T>(T value); fn bad(set<Key<f64>> values) {}",
        "ord enum Key<T> { Item(T) } fn bad(map<Key<f32>, int> table) {}",
        "ord struct Key<T>(T item); fn bad(Key<f32> a) { let values = set_from([a]); }",
    ]:
        check(case, "totally ordered")
    check("ord struct Key<T>(T value); fn bad<U>(set<Key<U>> values) {}", "declare `U: ord`")
    check("ord fn value() {}", "ord requires a struct or enum declaration")
    lib = work / "keys.rv"
    lib.write_text("module keys; pub ord struct Station(text name); pub copy ord enum Level { First, Last }",
                   encoding="utf-8")
    check("use local keys as k; fn accept(map<k.Station, set<k.Level>> entries) {}", extra=lib)
print(f"Derived ordering passed {count} pairs, generic bounds, recursive and exported keys")
