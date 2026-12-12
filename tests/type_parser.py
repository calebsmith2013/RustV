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
    assert "RvList<Option<RvMap<String,std::result::Result<u64,bool>>>>" in modules[0]
    assert "std::result::Result<RvList<rv_Payload>,String>" in modules[0]

    # The marker is the first offending token (or the EOF position).
    cases = [
        ("use std task; fn f(task.Group@) {}", "expected <, got )"),
        ("fn f(map_value_view<int @bool> m) {}", "expected ,, got bool"),
        ("fn f(map<int @bool> m) {}", "expected ,, got bool"),
        ("fn f(list<option<int>@) {}", "expected >, got )"),
        ("fn f(result<text,@> x) {}", "expected identifier, got >"),
        ("use std json;\nfn f(json.@3 x) {}", "expected identifier, got 3"),
        ("use rust other;\nfn f(other.path.@) {}", "expected identifier, got )"),
        ("struct Item(\n    list<map<int, @", "unexpected end of file"),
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
