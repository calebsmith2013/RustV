# SPDX-License-Identifier: GPL-3.0-only
"""Check lowered predicates, cross-module uses and precise diagnostic spans."""
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program, run

BAD = [
    ('fn f<T>(T a) where {}', 'expected a type parameter'),
    ('fn f<T>(T a) where T {}', 'expected :'),
    ('fn f<T>(T a) where X: eq {}', 'unknown type parameter X'),
    ('fn f<T>(T a) where T: {}', 'expected a bound'),
    ('fn f<T>(T a) where T: ord + ord {}', 'duplicate bound ord'),
    ('fn f<T: number>(T a) where T: number {}', 'duplicate bound number'),
    ('fn f<T>(T a) where T: flaat {}', 'unknown bound flaat'),
    ('fn f<T>(T a) where T: integer + float {}', 'float cannot be combined'),
    ('fn f(int a) where T: integer {}', 'where requires'),
    ('fn f<T>(T a) where T: integer {} fn g(){ f("a"); }', 'requires an integer'),
    ('fn f<T>(T a) -> T where T: eq { a + a }', 'T: eq + add'),
    ('struct V<T>(T x) where T: integer; fn g(){ V(false); }', 'requires an integer'),
    ('enum V<T> where T: integer { One(T) } fn g(){ V::One("a"); }', 'requires an integer'),
    ('type V<T> where T: eq = list<T>;', 'type alias parameters cannot have bounds'),
]

with TemporaryDirectory(prefix="RustV predicates ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/where_clauses.rv", "12! 6\n")
    project = work / "app"
    project.mkdir()
    (project / "items.rv").write_text("""module items;
pub trait Name { fn name(self) -> text; }
pub struct Item(text value);
impl Name for Item { fn name(self) -> text { self.value } }
""")
    (project / "main.rv").write_text("""use local items as data;
fn label<T>(T item) -> text where T: data.Name { item.name() }
fn main() { print(label(data.Item("hello"))); }
""")
    file = work / "bad.rv"
    for stage in STAGES:
        assert run(work, project, stage) == "hello\n"
        for snippet, reason in BAD:
            file.write_text(snippet)
            output = subprocess.run([stage, "check", "--fast", "--lib", "--json", file],
                                    text=True, capture_output=True, timeout=20)
            assert output.returncode == 1, (snippet, output)
            issue = json.loads(output.stdout)["diagnostics"][0]
            assert reason in issue["message"], (snippet, issue)
            if "flaat" in snippet:
                assert "float" in str(issue["help"]) and issue["location"]["column"] == snippet.index("flaat") + 1, issue
    print("RustV predicates, combined bounds and source positions agree")
