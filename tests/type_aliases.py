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

print("Generic type aliases, forward references, module privacy, JSON and diagnostics passed")
