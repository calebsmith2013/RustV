# SPDX-License-Identifier: GPL-3.0-only
"""Cross-file trait relationships, transitive bounds and concrete cycles."""
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program, run

NO_BACKEND = dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0")


def invalid(code, expected, forbidden=None):
    src = work / "invalid.rv"
    src.write_text(code + "\nfn main() {}\n", encoding="utf-8")
    for mode in ("check", "emit-module", "emit-sync"):
        reports = set()
        for stage in STAGES:
            args = ["check", "--fast", src] if mode == "check" else [mode, src, "-o", work / "invalid.rs"]
            result = subprocess.run([stage, *args], env=NO_BACKEND, text=True, capture_output=True, timeout=45)
            assert result.returncode == 1 and expected in result.stderr, (code, expected, result)
            assert "panicked" not in result.stderr, result
            assert not forbidden or forbidden not in result.stderr, result
            reports.add(result.stderr)
        assert len(reports) == 1, reports


with TemporaryDirectory(prefix="RustV inherited traits ") as tmp:
    work = Path(tmp)
    program(work, Path(__file__).with_suffix(".rv"), "inherited traits ok\n")
    guide = (ROOT / "docs/language.md").read_text(encoding="utf-8")
    example = work / "ticket.rv"
    example.write_text(guide.split("#### Supertraits", 1)[1].split("```rustv\n", 1)[1].split("```", 1)[0],
                       encoding="utf-8")
    for stage in STAGES:
        assert run(work, example, stage) == "4\n", stage

    package = work / "label"
    package.mkdir()
    base = package / "measure.rv"
    base.write_text("""module measure;
pub trait Metric { fn value(self) -> int; }
trait Hidden {}
pub trait Scored: Metric { fn score(self) -> int { self.value() + 3 } }
""", encoding="utf-8")
    model = package / "model.rv"
    model.write_text("""module model;
use local measure as m;
pub trait Weighted: m.Scored {
    fn weighted(self, int scale) -> int { self.score() * scale }
}
pub struct Row(int n);
impl Weighted for Row {}
impl m.Metric for Row { fn value(self) -> int { self.n } }
impl m.Scored for Row {}
""", encoding="utf-8")
    main = package / "main.rv"
    main.write_text("""use local model as data;
fn report<T: data.Weighted>(T x) -> int { x.value() + x.weighted(scale: 2) }
fn main() { print(int_text(report(data.Row(4)))); }
""", encoding="utf-8")
    valid = model.read_text(encoding="utf-8")
    for stage in STAGES:
        model.write_text(valid, encoding="utf-8")
        subprocess.run([stage, "check", "--fast", package], env=NO_BACKEND, check=True, timeout=45)
        assert run(work, package, stage) == "18\n"
        model.write_text(valid.replace("impl m.Scored for Row {}", ""), encoding="utf-8")
        result = subprocess.run([stage, "check", "--fast", "--json", package], capture_output=True,
                                env=NO_BACKEND, text=True, timeout=45)
        assert result.returncode == 1, result
        (error,) = json.loads(result.stdout)["diagnostics"]
        assert error["code"] == "E0277" and "Scored" in error["message"], error
        assert error["location"]["line"] == 7 and error["related"][0]["location"]["line"] == 3, error
        model.write_text(valid.replace("m.Scored {", "m.Hidden {"), encoding="utf-8")
        result = subprocess.run([stage, "check", "--fast", package], capture_output=True,
                                env=NO_BACKEND, text=True, timeout=45)
        assert result.returncode == 1 and "private" in result.stderr, result

    for code, expected in [
        ("trait A: A {}", "trait inheritance cycle: A -> A"),
        ("trait C: A {} trait B: C {} trait A: B {}", "A -> B -> C -> A"),
        ("trait Parent {} trait Child: Parnt {}", "did you mean `Parent`"),
        ("trait A {} trait B: A + A {}", "duplicate bound A for B"),
        ("trait A {} trait B: A + {}", "expected identifier"),
        ("trait A {} trait B: A {} struct V(); impl B for V {}", "`V: A`"),
        ("trait Ranked: ord {} struct X(int n); impl Ranked for X {}", "totally ordered"),
        ("trait A {} trait B: A {} struct V<T>(T x); impl<T: ord> A for V<T> {} impl<T> B for V<T> {}",
         "declare `T: ord`"),
        ("trait A {} trait B: A {} struct V(); impl A for V {} fn f<T:B>(T x) {} fn g() { f(V()); }", "`V: B`"),
        ("trait Price: ord {} trait Ratio: float {} trait Both: Price + Ratio {}", "float cannot be combined"),
        ("trait Price: ord {} fn f<T: Price + float>(T n) {}", "float cannot be combined"),
        ("trait A { fn x(self); } trait B { fn x(self); } trait C: A + B {} fn f<T:C>(T v) { v.x(); }",
         "ambiguous method x on T"),
        ("trait A { fn x(self); } trait B { fn x(self); } trait C: A + B { fn y(self) { self.x(); } }",
         "ambiguous method x on C"),
    ]:
        invalid(code, expected)

    invalid("trait Price: ord {} fn precise<T:float>(T t) {} fn g<T:Price>(T t) { precise(t); }",
            "the `Price` bound on T excludes `float`", "declare")
    invalid("trait Price: ord {} trait Ratio: float {} fn precise<T: Ratio>(T t) {} fn g<T:Price>(T t) { precise(t); }",
            "the `Price` bound on T excludes `Ratio`", "declare")
    invalid("trait A {} trait B: A + ord {} fn f<T:B>(T t) {} fn g<T:send + A + eq>(T t) { f(t); }",
            "declare `T: send + B`")

    # Hints must respect inherited restrictions and reject cycles.
    invalid("trait Price: ord {} fn f<T: Price + flot>(T n) {}", "unknown bound flot", "did you mean `float`")
    invalid("trait Ratio: float {} trait Price: ord + Rati {}", "unknown bound Rati", "did you mean `Ratio`")
    invalid("trait Ready: Read {} trait Readable: Ready {}", "unknown bound Read", "did you mean")

    # Repeated diamonds have exponentially many paths but few declarations.
    deep = work / "deep.rv"
    source = ["trait Root: ord { fn base(self) -> int; }"]
    previous = "Root"
    for i in range(256):
        source += [f"trait L{i}: {previous} {{}}", f"trait R{i}: {previous} {{}}", f"trait J{i}: L{i} + R{i} {{}}"]
        previous = f"J{i}"
    source += [f"fn inspect<T: {previous}>(T a, T b) -> int {{ if a < b {{ a.base() }} else {{ b.base() }} }}",
               "fn main() {}"]
    deep.write_text("\n".join(source), encoding="utf-8")
    for stage in STAGES:
        subprocess.run([stage, "check", "--fast", deep], check=True, env=NO_BACKEND, timeout=45)
print("Inherited traits passed, including cross-module defaults, related locations and 256 nested diamonds")
