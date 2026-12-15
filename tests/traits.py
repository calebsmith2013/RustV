# SPDX-License-Identifier: GPL-3.0-only
"""User-defined bounds, method promises and separate module implementations."""
from pathlib import Path
from tempfile import TemporaryDirectory
import subprocess

from module_examples import ROOT, STAGES, program, run


with TemporaryDirectory(prefix="RustV traits ") as directory:
    work = Path(directory)
    source = ROOT / "tests/traits.rv"
    program(work, source, "tea 7\ntea 7\ntea/-\n")
    project = work / "shop"
    project.mkdir()
    (project / "labels.rv").write_text("""module labels;
pub trait Labeled { fn label(self, text prefix) -> text; }
""", encoding="utf-8")
    (project / "orders.rv").write_text("""module orders;
use local labels as tags;
pub struct Order(text name);
impl tags.Labeled for Order {
    fn label(self, text prefix) -> text { prefix + self.name }
}
""", encoding="utf-8")
    (project / "main.rv").write_text("""use local orders;
use local labels;
fn describe<T: labels.Labeled>(T item) -> text { item.label(prefix: "order ") }
fn main() {
    let tea = orders.Order("tea");
    print(describe(tea));
    print(tea.label(prefix: "hot "));
}
""", encoding="utf-8")
    formatted = work / "roundtrip.rv"
    for stage in STAGES:
        assert run(work, project, stage) == "order tea\nhot tea\n"
        text = subprocess.check_output([stage, "fmt", "--stdout", source], text=True)
        formatted.write_text(text, encoding="utf-8")
        assert subprocess.check_output([stage, "fmt", "--stdout", formatted], text=True) == text
        subprocess.run([stage, "check", formatted], check=True)
    path = work / "bad.rv"
    prefix = """trait Size { fn size(self, int extra) -> int; }
struct Boxed(int n);
"""
    for fragment, error in [
        ("impl Size for Boxed {}", "missing method size for trait Size"),
        ("impl Size for Boxed { fn extra(self) {} }", "method extra is not part of trait Size"),
        ("impl Size for Boxed { fn size(self) -> int { 0 } }", "Size.size expects 1 argument"),
        ("impl Size for Boxed { fn size(self, int n) -> int { n } }", "needs parameter extra at position 1"),
        ("impl Sise for Boxed {}", "did you mean `Size`?"),
        ("fn test<T: Size + Size>(T b) {}", "duplicate bound Size for T"),
        ("trait Twice { fn value(self, int n = 2); }", "trait methods cannot have parameter defaults"),
        ("trait Size {}", "duplicate trait Size"),
        ("trait Bad { fn get() -> int; }", "a method needs self"),
        ("trait Empty {} impl Empty for Boxed {} impl Empty for Boxed {}", "duplicate implementation of Empty"),
        ("fn cost<T: Size>(T b) { b.missing(); }", "no bound on T provides method missing"),
        ("fn need<T: Size>(T value) {} fn bad() { need(Boxed(3)); }", "Boxed: Size"),
        ("impl Size for Boxed { fn size(self, int extra) -> bool { true } }", "size"),
    ]:
        path.write_text(prefix + fragment + "\nfn main() {}", encoding="utf-8")
        errors = set()
        for stage in STAGES:
            got = subprocess.run([stage, "check", path], text=True, capture_output=True, timeout=60)
            assert got.returncode and error in got.stderr, (stage, fragment, error, got.stderr)
            assert "panicked" not in got.stderr and "rv_Boxed" not in got.stderr, got.stderr
            errors.add(got.stderr)
        assert len(errors) == 1, errors
    print("Traits, multiple bounds, Self, generic impls, local modules and 13 errors passed")
