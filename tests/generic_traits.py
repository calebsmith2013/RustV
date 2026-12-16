# SPDX-License-Identifier: GPL-3.0-only
"""Bound arguments connect method inputs and outputs across generic signatures."""
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program, run

BAD = [
    ('fn test() { let a = select(Label("a"), false); }', 'expected `int`, found `bool`'),
    ('fn test() { let a: int = select(Label("a"), 12); }', 'expected `int`, found `text`'),
    ('fn test() { let a: int = select(Last("a"), ["a"]); }', 'expected `int`, found `text`'),
    ('fn test() { let a = select(Last("a"), [1]); }', 'expected `text`, found `int`'),
    ('fn test<T: Convert>(T x) {}', 'expects 2 type arguments, got 0'),
    ('fn test<T: Convert<int>>(T x) {}', 'expects 2 type arguments, got 1'),
    ('fn test<T: Convert<int,text>>(T x) -> int { x.convert(1) }', 'expected `int`, found `text`'),
    ('fn test<T: Convert<int,text>>(T x) -> text { x.convert("a") }', 'expected `int`, found `text`'),
    ('fn test<T: Convert<int,text>>(T x) -> int { select(x, 12) }', 'expected `int`, found `text`'),
    ('fn test<T: Convert<int,text>>(T x) { let y = select(x, true); }', 'expected `int`, found `bool`'),
    ('fn test<T: Convert<int,Unknown>>(T x) {}', 'unknown type Unknown'),
    ('struct Row(); impl Convert<int, text> for Row { fn convert(self, text value) -> text {value} }', 'parameter value expects `int`, found `text`'),
    ('struct Row(); impl Convert<int, text> for Row { fn convert(self, int value) -> int {value} }', 'return type expects `text`, found `int`'),
    ('struct Row(); impl Convert for Row { fn convert(self, int value) -> text {"a"} }', 'expects 2 type arguments, got 0'),
    ('trait N<T: number> {} struct Row(); impl N<bool> for Row {}', 'requires an integer or float'),
    ('trait N<T: number> {} fn read<T: N<bool>>(T item) {}', 'requires an integer or float'),
    ('trait N<T: number> {} fn read<U, T: N<U>>(T item) {}', 'U: number'),
    ('struct D<T: Convert<int, text>>(T value); fn f(D<Last<text>> a) {}', 'expected `int`, found `list<text>`'),
    ('trait N<T> {} struct Row(); impl N<int> for Row {} fn f<T: N<text>>(T x) {} fn g() { f(Row()); }', 'expected `text`, found `int`'),
]

with TemporaryDirectory(prefix="RustV generic traits ") as tmp:
    work = Path(tmp)
    source = ROOT / "tests/generic_traits.rv"
    program(work, source, "#2 #3 #4 2 9\n")
    template = source.read_text().split("fn main()")[0]
    project = work / "app"
    project.mkdir()
    (project / "convert.rv").write_text("""module convert;
pub trait From<T> { fn adapt(self, T x) -> text; }
""")
    (project / "names.rv").write_text("""module names;
use local convert;
pub struct Format(text prefix);
impl convert.From<int> for Format {
    fn adapt(self, int x) -> text { self.prefix + int_text(x) }
}
""")
    (project / "main.rv").write_text("""use local convert as traits;
use local names;
fn write<T, C>(C f, T n) -> text where C: traits.From<T> { f.adapt(n) }
fn main() { print(write(names.Format("id-"), 27)); }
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
    print(f"Generic trait arguments, cross-module uses, defaults and {len(BAD)} errors agree")
