# SPDX-License-Identifier: GPL-3.0-only
"""Use-site bounds, including constraints forwarded through type aliases."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

from module_examples import STAGES


def check(source, *expected, library=""):
    path.write_text(source, encoding="utf-8")
    args = [path]
    if library:
        lib.write_text(library, encoding="utf-8")
        args.append(lib)
    baseline = None
    for driver in STAGES:
        command = [driver, "check", "--fast", "--lib", "--json", *args]
        result = subprocess.run(command, text=True, env=dict(os.environ, PATH=""),
                                capture_output=True, timeout=60)
        assert result.returncode == int(bool(expected)) and not result.stderr, result
        issues = json.loads(result.stdout)["diagnostics"]
        if baseline is None:
            baseline = issues
        assert issues == baseline, (driver, issues, baseline)
    assert len(baseline) == len(expected), (source[:300], baseline[:5])
    for issue, (start, token, message) in zip(baseline, expected, strict=True):
        span = issue["location"]
        offset = len(source[:start].encode())
        assert issue["code"] == "E0277" and message in issue["message"], issue
        assert (span["start"], span["end"]) == (offset, offset + len(token.encode())), issue
    return baseline


with tempfile.TemporaryDirectory(prefix="RustV requirements ") as folder:
    work = Path(folder)
    path = work / "a.rv"
    lib = work / "later.rv"
    header = """use std graph;
use std collections as c;
use std iter;
struct Pair<T: ord>(T left, T right);
enum Number<T: number> { Missing, Found(T) }
type Reverse<A, B> = (A, Pair<B>);
type Unwrap<T> = Reverse<text, list<T>>;
type Edge<K> = list<graph.Graph<K>>;
"""
    good = """struct Data<U: ord>(Pair<U> pair);
impl<K: ord> Pair<K> { fn read(self) -> K { self.left } }
fn valid(Pair<(int, text)> keys, graph.Graph<int> roads, c.MultiMap<int, f64> names) {}
fn generic<T: ord + send>(Pair<T> keys, iter.Iter<T> sources) {}
fn nested(result<Number<f64>> item) {}
fn callback(fn((int, text)) -> Pair<(int, bool)> visit) {}
fn alias(Reverse<f64, text> item, Unwrap<int> keys, Edge<int> graph) {}
fn local() { let keys = list<Pair<int>>(); }
"""
    check(header + good)
    bad = header + """// 🌼 original byte offsets
struct Data<U>(Pair<U> pair);
impl<K> Pair<K> { fn read(self) -> K { self.left } }
fn wrong(Pair<f64> keys, graph.Graph<f32> roads, c.MultiMap<f64, int> names) {}
fn generic<T>(Pair<T> keys, iter.Iter<T> sources) {}
fn nested(result<Number<text>> item) {}
fn callback(fn((int, text)) -> Pair<f64> visit) {}
fn alias(Reverse<f64, f64> item, Unwrap<f64> keys, Edge<f64> graph) {}
fn local() { let keys = list<Pair<f64>>(); }
"""

    def at(marker, token, problem="totally ordered"):
        return bad.index(marker + token, len(header)) + len(marker), token, problem

    check(bad,
          at("Pair<", "U", "U: ord"), at("Pair<", "K", "K: ord"),
          at("Pair<", "f64"), at("graph.Graph<", "f32"), at("MultiMap<", "f64"),
          at("Pair<", "T", "T: ord"), at("iter.Iter<", "T", "T: send"),
          at("Number<", "text", "number"), at("-> Pair<", "f64"), at("Reverse<f64, ", "f64"),
          at("Unwrap<", "f64"), at("Edge<", "f64"), at("list<Pair<", "f64"))

    for container in ["map<K, text>", "set<K>", "map_key_view<K, int>", "map_value_view<K, f32>"]:
        good = f"fn read<K: ord>({container} input) {{}}"
        check(good)
        bad = f"fn read<K>({container} input) {{}}"
        check(bad, (bad.index("<K", 11) + 1, "K", "K: ord"))
        bad = f"type Keys<K> = {container}; fn read(Keys<f64> input) {{}}"
        check(bad, (bad.index("f64"), "f64", "totally ordered"))

    # The implementation adds an ordering constraint after substituting
    # the type parameter supplied by the caller.
    source = """trait Rating { fn score(self) -> int; }
struct Rated<T: Rating>(T item);
struct Item<T>(T value);
impl<T: ord> Rating for Item<T> { fn score(self) -> int { 1 } }
fn accept(Rated<Item<int>> item) {}
"""
    check(source)
    bad = source + "fn reject(Rated<Item<f64>> item, Rated<int> plain) {}"
    check(bad, (bad.index("Item<f64>"), "Item", "totally ordered"),
          (bad.index("int> plain"), "int", "Rating"))

    library = """module store;
pub enum Plan<K: ord> { Empty, Saved(K) }
pub type Saved<T> = option<Plan<T>>;
"""
    source = "use local store as s; fn load(s.Saved<f64> value) {}"
    issue, = check(source, (source.index("f64"), "f64", "totally ordered"), library=library)
    definition, = issue["related"]
    location = definition["location"]
    assert Path(location["path"]) == lib and location["start"] == library.index("Plan"), definition
    assert definition["message"] == "enum defined here", definition

    aliases = "".join(f"type A{i}<T> = A{i+1}<T>;\n" for i in range(1024))
    aliases += "type A1024<T> = Pair<T>;\nstruct Pair<T: ord>(T a, T b);\n"
    check(aliases + "fn read(A0<int> value) {}")
    bad = aliases + "fn read(A0<f64> value) {}"
    check(bad, (bad.index("f64"), "f64", "totally ordered"))
    # Unused templates should not expand, even when they carry constraints.
    branches = "struct Key<T: ord>(T item);\ntype Tree0<T> = Key<T>;\n"
    branches += "".join(f"type Tree{i}<T> = (Tree{i-1}<list<T>>, Tree{i-1}<option<T>>);\n"
                        for i in range(1, 24))
    check(branches + "fn read(Tree4<int> value) {}")
print("Checked type bounds on declarations, aliases, callbacks, imported modules and deep chains")
