# SPDX-License-Identifier: GPL-3.0-only
"""Transparent type aliases across files, modules, generics, JSON and targets."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program, run

with TemporaryDirectory(prefix="RustV aliases ") as folder:
    work = Path(folder)
    program(work, ROOT / "tests/type_aliases.rv", "size 4 5 4\nenabled true\n")
    for stage in STAGES:
        assert run(work, ROOT / "tests/alias_json.rv", stage) == '{"values":[["a",7],["b",9]]}\n'
    package = work / "src"
    package.mkdir()
    library = package / "lib.rv"
    library.write_text("""module reading;
type Tag = text;
pub type Pair<T> = (Tag, T);
pub fn pack<T>(Tag title, T value) -> Pair<T> { (title, value) }
""")
    source = package / "main.rv"
    source.write_text("""use local reading as r;
type Table<T> = list<r.Pair<T>>;
fn main() {
    let data: Table<int> = [r.pack("n", 42)];
    let (label, value): r.Pair<int> = data[0];
    print(f"{label} {value}");
}
""")
    for stage in STAGES:
        assert run(work, package, stage) == "n 42\n"
        formatted = subprocess.check_output([stage, "fmt", "--stdout", source], text=True)
        assert "type Table<T> = list<r.Pair<T>>;" in formatted, formatted

    for body, message in [
        ("type Flag = bool; type Flag = text;", "duplicate type Flag"),
        ("type Item = int; struct Item(int id);", "duplicate type Item"),
        ("type text = int;", "reserved type alias text"),
        ("type Loop = list<Loop>;", "recursive type alias Loop"),
        ("type Left<T> = (T, Right); type Right = Left<int>;", "recursive type alias Right"),
        ("type Label<T> = text;", "unused type parameter T"),
        ("type Project<T: eq> = (T, T);", "type alias parameters cannot have bounds"),
        ("type Label<> = int;", "expected a type parameter"),
        ("type Label = ;", "expected identifier"),
        ("type Cell<T> = (T, T); fn main() { let x = Cell(2, 3); }", "is a type alias"),
        ("type Data = choice; enum choice { Info } fn main() { let x = Data::Info; }", "is a type alias"),
        ("use local reading as r; type Secret = r.Tag;", "reading.Tag is private"),
    ]:
        source.write_text(body)
        errors = []
        for stage in STAGES:
            result = subprocess.run([stage, "emit-module", source, library, "-o", work / "bad.rs"],
                                    capture_output=True, text=True, timeout=30)
            assert result.returncode and message in result.stderr, (stage, body, result)
            errors.append(result.stderr)
        assert len(set(errors)) == 1, errors

    source.write_text("type Pair<T> = (T, T); fn main() { let wrong: Pair<int, text> = (1, 2); }")
    for stage in STAGES:
        result = subprocess.run([stage, "check", source], capture_output=True, text=True, timeout=30)
        assert result.returncode and "argument" in result.stderr and "Pair" in result.stderr, result

    # Both parsers check all type positions, even inside unused functions.
    cases = [
        ("fn f(list<@txt> values) {}", "unknown type txt", "text"),
        ("fn f(fn(@Readng) -> unit visit) {}", "unknown type Readng", "Reading"),
        ("fn f() -> option<@Szie> { none() }", "unknown type Szie", "Size"),
        ("fn f(bool flag) -> @txt { flag }", "unknown type txt", "text"),
        ("type Bad = (@NoSuchType, bool);", "unknown type NoSuchType", None),
        ("fn f() { let x = none::<@txt>(); }", "unknown type txt", "text"),
        ("fn f() { let x = map<int, @Readng>(); }", "unknown type Readng", "Reading"),
        ("fn f() { let x: @Entry<text, int> = (1, 2); }", "Entry expects 1 type argument, got 2", None),
        ("struct Bad(@Entry value);", "Entry expects 1 type argument, got 0", None),
        ("enum Bad { Case(@Reply<text, bool>) }", "Reply expects 1 type argument, got 2", None),
        ("fn f(@Reading<int> value) {}", "Reading expects 0 type arguments, got 1", None),
        ("fn f() { if let some(x): option<@list> = none() {} }", "list expects 1 type argument, got 0", None),
        ("fn f() { let x: @map = 1; }", "map expects 2 type arguments, got 0", None),
        ("fn f() { let x: @result = 1; }", "result expects 1 or 2 type arguments, got 0", None),
        ("fn f(@Cxt value) {} struct Cat(int a); struct Cot(int a);", "unknown type Cxt", None),
    ]
    declarations = """
type Size = int;
type Entry<T> = (Size, T);
struct Reading(text name);
enum Reply<T> { Empty, Value(T) }
fn main() {}
"""
    for marked, message, hint in cases:
        before, after = marked.split("@")
        source.write_text(before + after + declarations)
        reports = []
        for stage in STAGES:
            result = subprocess.run([stage, "check", source], capture_output=True, text=True, timeout=30)
            assert result.returncode != 0, marked
            assert f"main.rv:1:{len(before) + 1}: {message}" in result.stderr, (stage, marked, result.stderr)
            if hint:
                assert f"did you mean `{hint}`?" in result.stderr, result.stderr
            else:
                assert "did you mean" not in result.stderr, result.stderr
            reports.append(result.stderr)
        assert len(set(reports)) == 1, reports

    source.write_text("""fn visit<Entry>(fn(Entry) -> Entry copy, Entry x) -> Entry { copy(x) }
fn take(Entry<(int, bool),> value) {}
fn other(list<Entry<(int, text)>> rows) {}
""" + declarations)
    for stage in STAGES:
        subprocess.run([stage, "check", source], check=True)
    source.write_text("fn f(txt a, Reeding b) -> Szie { 2 }\n" + declarations)
    extra = work / "other.rv"
    extra.write_text("struct Payload(Unknown item);")
    for stage in STAGES:
        result = subprocess.run([stage, "check", extra, source], capture_output=True, text=True, timeout=30)
        for location in ("main.rv:1:6: unknown type txt", "main.rv:1:13: unknown type Reeding",
                         "main.rv:1:27: unknown type Szie", "other.rv:1:16: unknown type Unknown"):
            assert location in result.stderr, (stage, location, result.stderr)
        assert result.stderr.count("did you mean") == 3, result.stderr
    source.write_text("fn f(" + ", ".join(f"Unknown x{i}" for i in range(50)) + ") {}\nfn main() {}")
    for stage in STAGES:
        result = subprocess.run([stage, "check", source], capture_output=True, text=True, timeout=30)
        assert result.stderr.count("unknown type Unknown") == 20, result.stderr

    # Emitted modules can be linked to types supplied by the embedding host.
    source.write_text("fn pass(HostType item) -> HostType { item }\n"
                      "fn empty() -> HostType { HostType::Empty }\n")
    for stage in STAGES:
        for mode in ("emit-module", "emit-sync"):
            subprocess.run([stage, mode, source, "-o", work / "host.rs"], check=True)
print("Generic type aliases, forward references, module privacy, JSON and diagnostics passed")
