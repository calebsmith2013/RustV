"""Resolve forward references and report errors at the original RustV use site."""
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
STAGES = [ROOT / "build" / f"rustv{n}" for n in range(3)]
TYPES = """
struct Row(text label, int count);
enum Job { Waiting, Send(Row), Print { text title, bool color } }
enum State { Idle, Ready(Job) }
fn inc(int x) -> int { return x + 1; }
fn add(int x, int y) -> int { return x + y; }
fn apply<T, U>(T v, fn(T) -> U op) -> U { return op(v); }
"""

# @ marks the expected error column. Several branches never execute.
CASES = [
    ('let r = @Row("s");', "Row expects 2 arguments, got 1"),
    ('let r = @Row::{label: "s"};', "missing field count in Row"),
    ('let s = "雪"; let r = Row::{label: s, @hits: 1};', "unknown field hits in Row"),
    ('if false { let r = Row::{@hits: 1, ..row}; }', "unknown field hits in Row"),
    ('let r = Row::{@lable: "s", count: 2};', "unknown field lable in Row\n  = did you mean `label`?"),
    ('let r = Row::{@zebra: 1, apple: 2};', "unknown field zebra in Row"),
    ('let @Row::{label} = row;', "missing field count in Row"),
    ('for Row::{@typo, ..} in [row] {}', "unknown field typo in Row"),
    ('if let some(Row::{@typo, ..}) = some(row) {}', "unknown field typo in Row"),
    ('if let some(Row::{@coun, ..}) = some(row) {}', "unknown field coun in Row\n  = did you mean `count`?"),
    ('let j = @Job::Missing;', "unknown variant Job::Missing"),
    ('let j = Job::@Waiting(row);', "Job::Waiting has no payload"),
    ('let j = @Job::Print;', "Job::Print expects named fields"),
    ('let j = @Job::Print::{color: true};', "missing field title in Job::Print"),
    ('if let @Job::Send(_, _) = job {}', "Job::Send expects 1 argument, got 2"),
    ('if let @Job::Send::{label} = job {}', "Job::Send expects 1 argument in parentheses"),
    ('if let Job::Print::{@typo, ..} = job {}', "unknown field typo in Job::Print"),
    ('if let Job::Print::{@tilte: t, ..} = job {}', "unknown field tilte in Job::Print\n  = did you mean `title`?"),
    ('if let @Row::Unused = row {}', "Row is a record and has no variants"),
    ('if let @Job::{..} = job {}', "expected a variant of Job"),
    ('@match job { Job::Waiting {} }', "match needs an unconditional arm for Job::"),
    ('@match job { Job::Waiting {} Job::Send(_) {} Job::Print::{..} if true {} }',
     "match needs an unconditional arm for Job::Print"),
    ('@match some(job) { none() {} some(Job::Waiting) {} some(Job::Print::{..}) {} }',
     "match needs an unconditional arm for Job::Send"),
    ('@match State::Ready(job) { State::Idle {} State::Ready(Job::Waiting) {} }',
     "match needs an unconditional arm for Job::"),
    ('if false { @inc(1, 2); }', "inc expects 1 argument, got 2"),
    ('seq.map(list<int>(), @add);', "callback add must take 1 argument, got 2"),
    ('seq.fold([1], 0, @inc);', "callback inc must take 2 arguments, got 1"),
    ('seq.pairwise([1], @inc,);', "callback inc must take 2 arguments, got 1"),
    ('seq.map_indexed([1], @inc);', "callback inc must take 2 arguments, got 1"),
    ('seq.generate(0, @add);', "callback add must take 1 argument, got 2"),
    ('seq.min_by([0], @add);', "callback add must take 1 argument, got 2"),
    ('seq.reduce([0], @inc);', "callback inc must take 2 arguments, got 1"),
    ('seq.chunk_by([1], @add);', "callback add must take 1 argument, got 2"),
    ('sorted_by([1], @add);', "callback add must take 1 argument, got 2"),
    ('sorted_with([1], @inc);', "callback inc must take 2 arguments, got 1"),
    ('seq.map([1], |x,y@| x);', "inline callback must take 1 argument, got 2"),
    ('apply(1, |x,y@| x);', "inline callback must take 1 argument, got 2"),
    ('apply(1, @add);', "callback add must take 1 argument, got 2"),
    ('seq.fold([1], 0, |a@| a);', "inline callback must take 2 arguments, got 1"),
    ('seq.map([1], @|| 2);', "inline callback must take 1 argument, got 0"),
    ('seq.map([1], |x| -> @int x);', "inline callback with a return type needs a block"),
    ('seq.map([1], |x| { @x = 2; return x; });', "cannot modify immutable binding x"),
    ('let mut xs = [1]; seq.map(xs, |x| { push(@xs, x); return x; });', "cannot modify immutable binding xs"),
    ('seq.map([1], |x| { let v = x; return v; }); print(@v);', "unknown value v"),
    ('while true { seq.map([1], |x| { @break; }); }', "break outside a loop"),
    ('seq.map([1], |x| x + @missing);', "unknown value missing"),
    ('seq.map([1], |x| @);', "expected an expression before )"),
    ('seq.map([1], |@row| row);', "duplicate binding row"),
    ('seq.map([1], |x| x); print(@x);', "unknown value x"),
    ('let mut a = [1]; seq.map(a, |x| list_pop(@a));', "cannot modify immutable binding a"),
    ('sorted_with([1], |x,@x| x);', "duplicate binding x"),
    ('sorted_by([1], |x @x);', "expected |, got x"),
]

GOOD = """
use std seq;
fn main() {
    let job = Job::Send(Row("lake", 1));
    let label = match some(job) {
        some(Job::Waiting) | none() { "idle" }
        some(Job::Print::{title, ..}) { title }
        some(Job::Send(Row::{label, ..})) { label }
    };
    print(label);
    let counts = seq.map([1, 2], inc);
    print(int_text(seq.fold(counts, 0, add)));
    sorted_by(counts, inc);
    seq.map(counts, |n| inc(n));
    apply(1, |x| int_text(x));
    match job { Job::Print::{color: true, ..} {} _ {} }
}
"""


def check(stage, root):
    src = root / "app.rv"
    types = root / "types.rv"
    out = root / "out.rs"
    types.write_text(TYPES)
    for body, message in CASES:
        prefix = 'use std seq;\nfn main() {\n    let row = Row("s", 1);\n    let job = Job::Waiting;\n    '
        left, right = body.split("@")
        source = prefix + left + right + "\n}\n"
        location = f"{src}:5:{5 + len(left)}: {message}"
        for mode, files in [("emit-module", [src]), ("emit-sync", [types, src])]:
            src.write_text(source + (TYPES if mode == "emit-module" else ""))
            run = subprocess.run([stage, mode, *files, "-o", out], text=True, capture_output=True)
            assert run.returncode and location in run.stderr, (stage, mode, body, location, run.stderr)

    for source, error in [
        ("struct A(int n, text n);", "duplicate field n in A"),
        ("enum A { B, B(int) }", "duplicate variant A::B"),
        ("enum A { B { int n, text n } }", "duplicate field n in A::B"),
        ("enum A { X } enum A { Y }", "duplicate type A"),
        ("fn f() {} fn f() {}", "duplicate function"),
        ("fn f<>() {}", "expected a type parameter"),
        ("fn f<T,T>() {}", "duplicate type parameter T"),
        ("struct Cell<T,T>(T t);", "duplicate type parameter T"),
        ("enum Choice<bool> { Left(bool) }", "reserved type parameter bool"),
        ("struct Label<Label>(Label s);", "type parameter Label hides the enclosing type"),
        ("enum Choice<> { Empty }", "expected a type parameter"),
        ("fn f<text>(text s) {}", "reserved type parameter text"),
        ("fn f<if>(if s) {}", "reserved type parameter if"),
        ("fn f<T: sum>() {}", "unknown bound sum for T"),
        ("fn main<T>() {}", "main cannot have type parameters"),
        ("enum A { X } enum B { Y } fn f(A a) { match a { A::X {} B::Y {} } }", "same type"),
        ("enum A { X(bool), Y } fn f(A a) { match a { A::X(true) {} A::Y {} } }", "bool matches"),
        ("enum A { X(int), Y } fn f(A a) { match a { A::X(0..3) {} A::X(3..5) {} A::X(1..4) {} _ {} } }",
         "duplicate or unreachable"),
    ]:
        src.write_text(source)
        run = subprocess.run([stage, "emit-module", src, "-o", out], text=True, capture_output=True)
        assert run.returncode and error in run.stderr, (stage, source, run.stderr)

    # Reverse the command-line order and put definitions in a later file.
    # rustv1 sorts by filename to keep source partitions deterministic.
    src.write_text(GOOD)
    app = root / "app"
    subprocess.run([stage, "build", types, src, "-o", app], check=True)
    assert subprocess.check_output([app]) == b"lake\n5\n"
    src.write_text(GOOD + TYPES)
    subprocess.run([stage, "emit-module", src, "-o", out], check=True)
    return out.read_bytes()


with tempfile.TemporaryDirectory() as temp:
    modules = [check(stage, Path(temp)) for stage in STAGES]
    assert modules[0] == modules[1] == modules[2]
