# SPDX-License-Identifier: GPL-3.0-only
"""Explicit and partially inferred type arguments, compiled across all stages."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program, run

with TemporaryDirectory(prefix="RustV type arguments ") as folder:
    work = Path(folder)
    program(work, ROOT / "tests/inferred_types.rv", "sum 8 v\n")
    source = ROOT / "tests/type_arguments.rv"
    program(work, source, "x 11 12 11\n")
    for stage in STAGES:
        formatted = subprocess.check_output([stage, "fmt", "--stdout", source], text=True)
        assert "Boxed::<list<(text, int)>>(rows)" in formatted
        assert "Status::<int>::Done::" in formatted
        again = work / "formatted.rv"
        again.write_text(formatted)
        assert subprocess.check_output([stage, "fmt", "--stdout", again], text=True) == formatted
        assert run(work, ROOT / "tests/type_arguments_json.rv", stage) == "requests 7 hits 5 misses 2\n"

    project = work / "data"
    project.mkdir()
    (project / "operations.rv").write_text("""module ops;
pub fn empty<T>() -> list<T> { list<T>() }
pub struct Holder<U>(U value);
""")
    (project / "main.rv").write_text("""use local ops as o;
fn main() {
    let list_value = o.empty::<int>();
    let hold = o.Holder::<list<int>>(list_value);
    print(int_text(list_len(hold.value)));
}
""")
    for stage in STAGES:
        assert run(work, project, stage) == "0\n"

    bad = work / "invalid.rv"
    for statement, message in [
        ("let v: Twice<_> = (true, 4);", "expected"),
        ("let v = pair::<list<_>, option<bool>>([3], some(1));", "expected"),
        ("let mut xs: list<_> = [3]; push(xs, true);", "expected"),
        ("let v: " + "list<" * 100 + "int" + ">" * 100 + " = 1;", "type nesting exceeds 96 levels"),
        ("pair::<>(1, 2);", "expected at least one type argument"),
        ("pair::<int>(1, 2);", "pair expects 2 type arguments, got 1"),
        ("pair::<int, int, bool>(1, 2);", "pair expects 2 type arguments, got 3"),
        ("pair::<int, text>(3, true);", "found `bool`"),
        ("pair::<int, txt>(3, true);", "txt"),
        ("pair::<int, int>;", "expected a call or constructor"),
        ("none::<int, int>();", "none expects 1 type argument"),
        ("ok::<int, int, int>(1);", "ok expects 1 or 2 type arguments"),
        ("json.decode::<int, text>(\"1\");", "JSON decoding expects 1 type argument"),
        ("let mut a = empty::<text>(); push(a, 3);", "expected"),
        ("let v = Boxed::<text>(3);", "expected"),
        ("let v = State::<int, text>::Empty;", "State expects 1 type argument"),
        ("let v = size::<bool>();", "size expects 0 type arguments"),
    ]:
        bad.write_text("""use std json;
fn main() { """ + statement + """ }
type Twice<T> = (T, T);
struct Boxed<T>(T value);
enum State<T> { Empty, Val(T) }
fn pair<A, B>(A a, B b) -> (A, B) { (a, b) }
fn empty<T>() -> list<T> { list<T>() }
fn size() -> int { 3 }
""")
        errors = []
        for stage in STAGES:
            failure = subprocess.run([stage, "check", bad], capture_output=True, text=True, timeout=40)
            assert failure.returncode and message in failure.stderr, (statement, stage, failure.stderr)
            assert "invalid.rv:2:" in failure.stderr, (statement, failure.stderr)
            errors.append(failure.stderr)
        assert len(set(errors)) == 1, errors
    for declaration, message in [
        ("type Label = (text, _);", "a declaration needs a concrete type"),
        ("fn f(list<_> items) {}", "a declaration needs a concrete type"),
        ("fn f() -> _ { 3 }", "a declaration needs a concrete type"),
        ("struct Item(_ value);", "a declaration needs a concrete type"),
        ("enum State { Item(_) }", "a declaration needs a concrete type"),
        ("fn f(fn(_) -> unit visit) {}", "a declaration needs a concrete type"),
        ("fn f<if>() {}", "reserved type parameter if"),
        ("fn f<A: ord, B, A: eq>() {}", "duplicate type parameter A"),
        ("enum Key<Key> { Empty }", "hides the enclosing type"),
        ("struct Boxed<T: ord U>(T x);", "expected >, got U"),
    ]:
        bad.write_text(declaration + "\nfn main() {}\n")
        errors = []
        for stage in STAGES:
            failure = subprocess.run([stage, "check", bad], capture_output=True, text=True, timeout=40)
            assert failure.returncode and message in failure.stderr, (declaration, stage, failure.stderr)
            errors.append(failure.stderr)
        assert len(set(errors)) == 1, errors
print("Explicit types, partial inference, callbacks, constructors and JSON decoders passed")
