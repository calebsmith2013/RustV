# SPDX-License-Identifier: GPL-3.0-only
"""Keep receiver and trait types attached to calls before host compilation."""
from pathlib import Path
from tempfile import TemporaryDirectory
import os
import subprocess

from module_examples import STAGES, program


def reject(work, source, *errors):
    src = work / "bad.rv"
    src.write_text(source + "\nfn main() {}\n")
    reports = set()
    for stage in STAGES:
        for mode in (["check", "--fast"], ["check"], ["emit-module"], ["emit-sync"]):
            command = [stage, *mode, src]
            if mode[0].startswith("emit"):
                command.extend(["-o", src.with_suffix(".rs")])
            got = subprocess.run(command, text=True, capture_output=True, timeout=30,
                                 env=dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0"))
            assert got.returncode and "panicked" not in got.stderr, (command, got)
            for message in errors:
                assert message in got.stderr, (command, message, got.stderr)
            reports.add(got.stderr)
    assert len(reports) == 1, reports


with TemporaryDirectory(prefix="RustV receivers ") as directory:
    work = Path(directory)
    boxed = """struct Boxed<T>(T value);
impl<V> Boxed<V> {
    fn get(self) -> V { self.value }
    fn replace(self, V value) -> Self { Boxed(value) }
    fn keep(self) -> Self { self }
    fn apply<U>(self, fn(V) -> U visit) -> U { visit(self.value) }
}
"""
    reject(work, boxed + """fn bad() {
    let a: text = Boxed(3).get();
    let b = Boxed(3).replace("wrong");
    let c: bool = Boxed(3).keep().value;
    let d: text = Boxed(false).apply(|flag| flag);
}
""", "expected `text`, found `int`", "expected `int`, found `text`",
           "expected `bool`, found `int`", "expected `text`, found `bool`")
    reject(work, """struct Row(text name);
impl Row {
    fn first(self) -> int { self.name }
    fn other(self) -> Self { 7 }
}
""", "expected `int`, found `text`", "expected `Row`, found `int`")
    for implementation, problem in [
        ("fn size(self, int extra) -> bool { true }", "return type"),
        ("fn size(self, bool extra) -> int { 2 }", "parameter extra"),
        ("fn size<T>(self, int extra) -> int { 1 }", "type parameters"),
    ]:
        reject(work, f"""struct Row(int count);
impl SizedRow for Row {{ {implementation} }}
trait SizedRow {{ fn size(self, int extra) -> int; }}
""", "SizedRow.size", problem)
    reject(work, """trait Reader: send { fn read(self) -> int; }
struct Row(int value);
impl Reader for Row { fn read(self) -> int { self.value } }
fn unbounded<S>(S item) -> int {
    let read = |x| x.read();
    read(item)
}
fn unrelated() {
    let read = |x| x.read();
    let first = read(true);
    let another = [2].read();
}
""", "no bound on S provides method read", "unknown method read on `bool`",
           "unknown method read on `list`", ":5:22: error[E0599]", ":9:22: error[E0599]")
    good = work / "main.rv"
    good.write_text(boxed + """trait Keep {
    fn repeat(self, list<Self> values) -> Self;
    fn choose<X>(self, X a, X b) -> X;
}
type Count = int;
struct Row(Count value);
impl Keep for Row {
    fn repeat(self, list<Row> values) -> Row { self }
    fn choose<Y>(self, Y a, Y b) -> Y { b }
}
fn main() -> result<unit> {
    let a = Boxed(1).replace(2).keep();
    let b = Boxed("word").apply(|v| v + "s");
    let c = Row(5).repeat([Row(3)]).choose(4, 7);
    print(f"{a.value} {b} {c}");
    ok(())
}
""")
    program(work, good, "2 words 7\n")
print("Generic receiver substitutions, Self, renamed slots and trait signature checks passed")
