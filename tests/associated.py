# SPDX-License-Identifier: GPL-3.0-only
"""Associated constructors, defaults, declaration order and access control."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program, run


with TemporaryDirectory(prefix="RustV associated ") as tmp:
    work = Path(tmp)
    source = ROOT / "tests/associated.rv"
    program(work, source, "health\nname\nKal Sam 7 Kal\n")
    project = work / "shop"
    project.mkdir()
    main = project / "main.rv"
    lib = project / "prices.rv"
    lib.write_text("""module prices;
pub struct Price(int amount);
impl Price {
    pub fn of(int amount) -> Self { Self.create(amount) }
    fn create(int amount) -> Self { Price(amount) }
    pub fn doubled(self) -> Self { Self.of(self.amount * 2) }
}
""")
    for stage in STAGES:
        code = subprocess.check_output([stage, "fmt", "--stdout", source], text=True)
        formatted = work / "formatted.rv"
        formatted.write_text(code)
        assert subprocess.check_output([stage, "fmt", "--stdout", formatted], text=True) == code
        subprocess.run([stage, "check", "--fast", formatted], check=True)
        main.write_text("""use local prices as p;
fn main() { print(int_text(p.Price.of(7).doubled().amount)); }
""")
        assert run(work, project, stage) == "14\n"
        for expr, error in [
            ("p.Price.create(5)", "prices.Price.create is private"),
            ("p.Price.doubled()", "needs a value"),
            ("p.Price(2).of(8)", "associated function"),
            ("p.Price.off(8)", "did you mean `of`"),
            ('p.Price.of("8")', "expected `int`, found `text`"),
            ("p.Price.of()", "expects 1 argument"),
        ]:
            main.write_text(f"use local prices as p; fn main() {{ let item = {expr}; }}")
            got = subprocess.run([stage, "check", "--fast", project], text=True, capture_output=True)
            assert got.returncode and error in got.stderr, (stage, expr, error, got.stderr)
        for expr, error in [
            ('Boxed::<int>.wrap("s")', "expected `int`, found `text`"),
            ("Boxed::<int, text>.wrap(7)", "expects 1 type argument"),
            ("Boxed.wrap::<int>(7)", "expects 0 type arguments"),
        ]:
            formatted.write_text("""struct Boxed<T>(T value);
impl<T> Boxed<T> { fn wrap(T value) -> Self { Boxed(value) } }
fn main() { let v = """ + expr + "; }")
            got = subprocess.run([stage, "check", "--fast", formatted], text=True, capture_output=True)
            assert got.returncode and error in got.stderr, (stage, expr, error, got.stderr)
print("Associated functions passed value ordering, defaults, visibility, generics and synchronous hosts")
