# SPDX-License-Identifier: GPL-3.0-only
"""Check value receiver dispatch, namespace access and diagnostics in all stages."""
import subprocess
from tempfile import TemporaryDirectory
from pathlib import Path

from module_examples import ROOT, STAGES, program, run

with TemporaryDirectory(prefix="RustV methods ") as directory:
    work = Path(directory)
    source = ROOT / "tests/methods.rv"
    program(work, source, "receiver\n3\n1\n2\nok! 123\n")
    project = work / "modules"
    project.mkdir()
    main = project / "main.rv"
    main.write_text("""use local shop as s;
fn main() {
    let order = s.Order(5);
    let total = order.charge(tax: 2);
    print(f"{total} {s.charge()}");
}
""", encoding="utf-8")
    (project / "order.rv").write_text("""module shop;
pub struct Order(int price);
pub fn charge() -> int { 9 }
""", encoding="utf-8")
    (project / "impl.rv").write_text("""module shop;
impl Order {
    fn fee(self) -> int { 3 }
    pub fn charge(self, int count = 1, int tax = self.fee()) -> int { self.price * count + tax }
}
""", encoding="utf-8")
    invalid = work / "bad.rv"
    formatted = work / "formatted.rv"
    for stage in STAGES:
        assert run(work, project, stage) == "7 9\n"
        text = subprocess.check_output([stage, "fmt", "--stdout", source], text=True)
        assert "impl<T> Boxed<T>" in text, text
        formatted.write_text(text, encoding="utf-8")
        assert subprocess.check_output([stage, "fmt", "--stdout", formatted], text=True) == text
        subprocess.run([stage, "check", formatted], check=True, timeout=60)
    def rejects(path, message):
        reports = set()
        for stage in STAGES:
            result = subprocess.run([stage, "check", path], capture_output=True, text=True, timeout=60)
            assert result.returncode and message in result.stderr, (stage, path, result.stderr)
            assert "panicked" not in result.stderr and "__rv_local" not in result.stderr, result.stderr
            reports.add(result.stderr)
        assert len(reports) == 1, reports
    main.write_text("use local shop; fn main() { let fee = shop.Order(2).fee(); }")
    rejects(project, "shop.Order.fee is private")
    # Two methods share an argument layout. Only the receiver that is
    # inferred after the closure determines visibility and result type.
    shared = """use local shop;
struct Counter();
impl Counter { fn fee(self) -> text { "free" } }
fn main() {
    let fee = |x| x.fee();
"""
    main.write_text(shared + "    print(fee(Counter()));\n}")
    for stage in STAGES:
        assert run(work, project, stage) == "free\n"
    main.write_text(shared + "    let n = fee(shop.Order(2));\n}")
    rejects(project, "shop.Order.fee is private")
    main.write_text("use local shop; impl shop.Order { fn extra(self) {} } fn main() {}")
    rejects(project, "define methods in the same module")
    for fragment, error in [
        ("impl Missing { fn run(self) {} }", "impl needs a struct or enum"),
        ("impl int { fn run(self) {} }", "impl needs a struct or enum"),
        ("impl V { fn run() {} } fn bad() { V(1).run(); }", "associated function"),
        ("impl V { fn run(self, int x) {} } fn bad() { V.run(3); }", "needs a value"),
        ("impl V { fn run(self, int self) {} }", "duplicate parameter self"),
        ("impl V { fn run(self) {} } impl V { fn run(self) {} }", "duplicate method V.run"),
        ("impl V { fn set(self) { self.x = 2; } }", "immutable"),
        ("impl V { fn move_by(self, int n) {} } fn bad() { V(3).move_by(); }", "expects 1 argument"),
        ("impl V { fn move_by(self) {} } fn bad() { V(3).move_bi(); }", "did you mean `move_by`?"),
        ("impl V { fn run(self) {} } struct X(); fn bad() { X().run(); }", "unknown method run"),
    ]:
        invalid.write_text("struct V(int x);\n" + fragment + "\nfn main() {}", encoding="utf-8")
        rejects(invalid, error)
    print("Methods on records, enums, generics, module visibility and diagnostics passed")
