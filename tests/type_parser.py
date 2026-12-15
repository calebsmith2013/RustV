"""Compare the generated type spellings and diagnostic cursors across bootstrap stages."""

import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
STAGES = [ROOT / "build" / f"rustv{n}" for n in range(3)]

with tempfile.TemporaryDirectory() as directory:
    source = Path(directory) / "types.rv"
    output = Path(directory) / "module.rs"

    source.write_text("fn main() {}\n")
    for stage in STAGES:
        subprocess.run([stage, "emit-module", source, "-o", output], check=True)
        stamp = 1_500_000_000_000_000_000
        os.utime(output, ns=(stamp, stamp))
        subprocess.run([stage, "emit-module", source, "-o", output], check=True)
        assert output.stat().st_mtime_ns == stamp, stage

    def emit(stage):
        return subprocess.run(
            [stage, "emit-module", source, "-o", output], capture_output=True, text=True
        )

    source.write_text(
        """struct Payload(list<option<map<text,result<int,bool>>>> items);
fn views(map_key_view<text,list<int>> keys, map_value_view<text,int> values) {}
fn sets(set<list<int>> rows, list<map<int,set<text>>> groups) {}
fn pass(result<list<Payload>> values) -> result<list<Payload>> { return values; }
"""
    )
    modules = []
    for stage in STAGES:
        run = emit(stage)
        assert run.returncode == 0, run.stderr
        modules.append(output.read_text())
    assert modules[0] == modules[1] == modules[2]
    assert "RvMapKeys<String,RvList<u64>>" in modules[0]
    assert "RvMapValues<String,u64>" in modules[0]
    assert "RvSet<RvList<u64>>" in modules[0]
    assert "RvList<RvMap<u64,RvSet<String>>>" in modules[0]
    assert "RvList<Option<RvMap<String,std::result::Result<u64,bool>>>>" in modules[0]
    assert "std::result::Result<RvList<rv_Payload>,String>" in modules[0]

    # The marker is the first offending token (or the EOF position).
    cases = [
        ("fn f(@,) {}", "expected identifier, got ,"),
        ("fn f(int n,@,) {}", "expected identifier, got ,"),
        ("fn main() { print(@,); }", "expected an expression before ,"),
        ("fn main() { print(1,@,); }", "expected an expression before ,"),
        ("fn main() { let x = 3 + @; }", "expected an expression before ;"),
        ("fn main() { let x = (3,@,); }", "expected an expression before ,"),
        ("fn main() { let x = none(@,); }", "expected ), got ,"),
        ("fn main() { let x = some(2@,,); }", "expected ), got ,"),
        ("fn main() { let mut a = [3]; push(a,4@,,); }", "expected ), got ,"),
        ("fn main() { if let some(@,) = some(1) {} }", "expected a pattern, got ,"),
        ("use std seq; fn main() { seq.map([1]@); }", "seq.map expects 2 arguments"),
        ("use std seq; fn main() { seq.try_fold([1],0@); }", "seq.try_fold expects 3 arguments"),
        ("use std seq; fn main() { seq.unique([1], 2@); }", "seq.unique expects 1 argument"),
        ("use std seq; fn main() { seq.chunks([1]@); }", "seq.chunks expects 2 arguments"),
        ("use std seq; fn main() { seq.windows([1]@); }", "seq.windows expects 2 arguments"),
        ("use std seq; fn main() { seq.generate(5@); }", "seq.generate expects 2 arguments"),
        ("use std seq; fn main() { seq.scan([1], 0@); }", "seq.scan expects 3 arguments"),
        ("use std seq; fn main() { seq.@unknown(1); }", "unknown sequence operation seq.unknown"),
        ("use std option; fn main() { option.@fitler(some(1)); }", "unknown option operation option.fitler\n  = did you mean `filter`?"),
        ("use std result; fn main() { result.@transopse(1); }", "unknown result operation result.transopse\n  = did you mean `transpose`?"),
        ("use std option; fn main() { option.zip(some(1)@); }", "option.zip expects 2 arguments"),
        ("use std result; fn main() { result.zip_with(ok(1), ok(2)@); }", "result.zip_with expects 3 arguments"),
        ("use std result; fn main() { result.partition(@); }", "result.partition expects 1 argument"),
        ("use std option; fn main() { option.zip_with(some(1)@); }", "option.zip_with expects 3 arguments"),
        ("use std task; fn f(task.Group@) {}", "expected <, got )"),
        ("fn f(map_value_view<int @bool> m) {}", "expected ,, got bool"),
        ("fn f(map<int @bool> m) {}", "expected ,, got bool"),
        ("fn f(list<option<int>@) {}", "expected >, got )"),
        ("fn f(set<int@,text> items) {}", "expected >, got ,"),
        ("fn f(set<@> items) {}", "expected identifier, got >"),
        ("fn f(result<text,@> x) {}", "expected identifier, got >"),
        ("fn f(list<@Row.item> values) {}", "unknown type module Row"),
        ("fn f<T>(@T.value item) {}", "unknown type module T"),
        ("fn f<T>(T x) -> @T.value { x }", "unknown type module T"),
        ("use std json as data; fn f(@daat.Value v) {}", "unknown type module daat\n  = did you mean `data`?"),
        ("fn f(@json.Value v) {}", "unknown type module json\n  = add `use std json;` at the top of this file"),
        ("fn main() { let a = none::<@json.Value>(); }", "unknown type module json\n  = add `use std json;` at the top of this file"),
        ("use std json;\nfn f(json.@3 x) {}", "expected identifier, got 3"),
        ("use rust other;\nfn f(other.path.@) {}", "expected identifier, got )"),
        ("struct Item(\n    list<map<int, @", "unexpected end of file"),
        ("fn collect<A: ord, @", "unexpected end of file"),
        ("fn f(fn((text, int), @", "unexpected end of file"),
        ("fn main() { let x: (@", "unexpected end of file"),
        ("fn main() { let x: (int, @", "unexpected end of file"),
        ("fn main() { let x = none::<list<int>, @", "unexpected end of file"),
        ("fn main() { let x = (1, 2); x.@", "unexpected end of file"),
        ("fn main() { let x = @try", "unknown value try"),
    ]
    for marked, message in cases:
        prefix, suffix = marked.split("@")
        source.write_text(prefix + suffix)
        line = prefix.count("\n") + 1
        column = len(prefix.rsplit("\n", 1)[-1]) + 1
        for stage in STAGES:
            run = emit(stage)
            assert run.returncode != 0
            assert f"{source}:{line}:{column}: {message}" in run.stderr, run.stderr

    # Type and value constructors can cross source-unit boundaries in later
    # stages. Unit, positional and named enum payloads retain their types.
    source.write_text("""struct Pair(int first, int second);
enum Outcome { Empty, Message(text), Count { int first, int second } }
fn number(Outcome x) -> int {
    match x {
        Outcome::Empty { return 0; }
        Outcome::Message(data) { return 1; }
        Outcome::Count::{second: _, first: a} { return a; }
    }
}
fn main() {
    let p = Pair::{second: 9, first: 7};
    print(int_text(number(Outcome::Count::{second: p.second, first: p.first})));
}
""")
    modules = []
    for stage in STAGES:
        run = emit(stage)
        assert run.returncode == 0, run.stderr
        modules.append(output.read_bytes())
        app = Path(directory) / "enums"
        subprocess.run([stage, "build", source, "-o", app], check=True)
        assert subprocess.check_output([app]) == b"7\n"
    assert modules[0] == modules[1] == modules[2]

    source.write_bytes((ROOT / "tests/commas.rv").read_bytes())
    for stage in STAGES:
        app = Path(directory) / "trailing-commas"
        subprocess.run([stage, "build", source, "-o", app], check=True)
        assert subprocess.check_output([app]) == b"score 6\n"
