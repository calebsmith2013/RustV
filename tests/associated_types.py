# SPDX-License-Identifier: GPL-3.0-only
"""Associated types retain the receiver identity across method and free calls."""
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program, run

BAD = [
    ('trait Wrong<Self> {}', 'reserved type parameter Self'),
    ('fn a<S: Source>(bool v) -> S::Item { v.read() }', 'unknown method read on `bool`'),
    ('fn a() { let v: (text, text) = read(Double(Cell(3))); }', 'expected `text`, found `int`'),
    ('fn a() { let u: text = read(Cell(3)); }', 'expected `text`, found `int`'),
    ('fn a() { let u: text = required(Cell(3)); }', 'expected `text`, found `int`'),
    ('fn a() { let u: list<int> = both(Cell("a")); }', 'expected `int`, found `text`'),
    ('fn a<S: Source>(S v) -> text { v.read() }', 'expected `text`, found `S::Item`'),
    ('fn a<S: Source>(S v) -> S::Missing { v.read() }', 'no unique associated type Missing'),
    ('fn a<T>(T x) -> T::Item { x }', 'no unique associated type Item'),
    ('fn a<S: Source<Item = int>>(S v) -> text { v.read() }', 'expected `text`, found `int`'),
    ('fn a<S: Source<Missing = int>>(S v) {}', 'associated type Missing'),
    ('fn a<S: Source<Item=int, Item=int>>(S v) {}', 'duplicate associated type Item'),
    ('fn a<S: Source<int>>(S v) {}', 'expects 0 type arguments'),
    ('struct V(); impl Source for V { fn read(self) -> int {1} }', 'missing associated type Item'),
    ('struct V(); impl Source for V { type Item=int;type Item=text; fn read(self) -> int {1} }', 'duplicate associated type Item'),
    ('struct V(); impl Source for V { type Other=int; fn read(self) -> int {1} }', 'associated type Other is not part'),
    ('struct V(); impl Source for V { type Item=int; fn read(self) -> text {""} }', 'return type expects `int`, found `text`'),
    ('struct V(); impl Source for V { type Item=int; fn read(self) -> Self::Item {""} }', 'expected `int`, found `text`'),
    ('struct V(); impl V { type Item=int; }', 'an associated type needs a trait'),
    ('trait D {type A;type A;}', 'duplicate associated type A'),
    ('struct V(); impl Transform<int> for V { type Output = list<int>; fn apply(self, int input) -> Self::Output { [input] } }', 'interpolation requires'),
    ('struct V<T>(T v); impl<T> Transform<int> for V<T> { type Output = T; fn apply(self, int input) -> Self::Output { self.v } }', 'declare `T: show`'),
    ('fn a<T: Source<Item = text>>(T x) {} fn b() { a(Cell(3)); }', 'expected `text`, found `int`'),
    ('fn a<T: Source<Item = text>>(T x) {} fn b<S: Source>(S v) { a(v); }', 'expected `text`, found `S::Item`'),
    ('fn a<S: Source>(S v) -> int { read(v) }', 'expected `int`, found `S::Item`'),
    ('struct V(); impl Source for V { type Item=Self::Item; fn read(self) -> int {1} }', 'associated type Self::Item needs'),
    ('trait Bad {type X; fn a(self) -> Self::Oops;}', 'no unique associated type Oops'),
    ('fn a<T: Source>(T v) -> T::Item { v.read() + v.read() }', 'associated type T::Item requires `add`'),
]

with TemporaryDirectory(prefix="RustV associated types ") as tmp:
    work = Path(tmp)
    source = ROOT / "tests/associated_types.rv"
    program(work, source, "7 hi 4 65 x12\n")
    template = source.read_text().split("fn main()")[0]
    project = work / "app"
    project.mkdir()
    (project / "values.rv").write_text("""module values;
pub trait Value { type Output; fn value(self) -> Self::Output; }
pub struct Name(text label);
impl Value for Name {
    type Output = text;
    fn value(self) -> Self::Output { self.label }
}
""")
    (project / "main.rv").write_text("""use local values as v;
fn resolve<T>(T f) -> T::Output where T: v.Value { f.value() }
fn main() { print(resolve(v.Name("id-27"))); }
""")
    file = work / "bad.rv"
    for stage in STAGES:
        assert run(work, project, stage) == "id-27\n"
    for snippet, reason in BAD:
        file.write_text(template + snippet)
        errors = []
        for stage in STAGES:
            output = subprocess.run([stage, "check", "--fast", "--lib", "--json", file],
                                    text=True, capture_output=True, timeout=25)
            assert output.returncode == 1, (snippet, output)
            issues = json.loads(output.stdout)["diagnostics"]
            assert reason in issues[0]["message"], (snippet, issues)
            assert issues[0]["location"]["line"] > template.count("\n"), (snippet, issues)
            errors.append(issues)
        assert all(row == errors[0] for row in errors), (snippet, errors)
    print(f"Associated types, cross-module uses, defaults and {len(BAD)} errors agree")
