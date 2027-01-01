"""Module aliases stay local to each file and leave field names alone."""
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
with tempfile.TemporaryDirectory() as folder:
    work = Path(folder)
    source = work / "aliases.rv"
    other = work / "other.rv"
    binary = work / "app"
    module = work / "aliases.rs"

    def run(*args, error=None):
        proc = subprocess.run([compiler, *args], cwd=work, capture_output=True, timeout=90)
        if error:
            assert proc.returncode and error in proc.stderr.decode(), (args, proc)
        else:
            assert proc.returncode == 0, (args, proc)
        return proc

    previous = None
    for index in range(3):
        compiler = ROOT / f"build/rustv{index}"
        program = ROOT / "tests/programs/types/aliases.rv"
        run("build", program, "-o", binary)
        assert subprocess.check_output([binary]) == b"art.Vec2 ink sky\n"
        run("emit-module", program, "-o", module)
        if previous is not None:
            assert module.read_bytes() == previous
        previous = module.read_bytes()
        source.write_text('use std text as x; fn label() -> text { return x.lower("Local"); }')
        other.write_text('use std math as x; fn main() { if x.abs(-1.0) == 1.0 { print(label()); } }')
        run("build", source, other, "-o", binary)
        assert subprocess.check_output([binary]) == b"local\n"
        other.write_text('fn main() { print(x.lower("Local")); }')
        run("build", source, other, "-o", binary, error="unknown value x")
        source.write_text('''use lantern as gfx;
use std math as m;
fn aim(list<gfx.Vec2> path) -> f32 { return m.abs(gfx.length(path[0])); }''')
        run("emit-sync", source, "-o", module)
        assert "lantern::rv_Vec2" in module.read_text()
        source.write_text("use native as n; export fn count(n.View bytes) -> int { return n.length(bytes); }")
        run("emit-header", source, "-o", module)
        assert "rv_count(RustV_View p_bytes)" in module.read_text()
        # The factory can follow its caller, or live in another source.
        source.write_text("""use lantern as g;
fn main() -> result<unit> { g.sketch("Check", 2, 2, make_draw()) }
""")
        other.write_text("""use lantern as g;
fn make_draw() -> fn(g.Frame, g.Input) -> result<unit> { paint }
fn paint(g.Frame frame, g.Input input) -> result<unit> { ok(()) }
""")
        run("check", source, other)
        for text, expected in [
            ("use std math as x; use std text as x;", "duplicate or reserved module alias x"),
            ("use std math as text; use std text;", "conflicts with an earlier alias"),
            ("use std text; use std math as text;", "duplicate or reserved module alias text"),
            ("use std text as lantern;", "reserved module alias lantern"),
            ("use lantern as true;", "reserved module alias true"),
            ("use std seq as _;", "reserved module alias _"),
            ("use std seq as ;", "expected identifier"),
            ("use std seq as s; fn f() { s.unknown([1]); }", "unknown sequence operation seq.unknown"),
            ("use std ranodm; fn f() {}", "did you mean `random`?"),
            ("use std lantern; fn f() {}", "import Lantern with `use lantern;`"),
            ("use std seq as s; fn f() { s.filtre([1]); }", "did you mean `filter`?"),
            ("use lantern as art; fn f() { atr.clear(1, 2); }", "did you mean `art`?"),
            ("use lantern as art; fn f() { let x = atr.rgb(0, 1, 2); }", "did you mean `art`?"),
            ("fn f() { let x = math.abs(1.2); }", "add `use std math;`"),
            ("fn f() { let points = 2; print(ponits); }", "did you mean `points`?"),
            ("fn f() { let mut points = 2; ponits += 3; }", "did you mean `points`?"),
            ("use lantern as g; fn f() { g.sketch(1); }", "lantern.sketch expects a title"),
            ("use lantern as g; fn paint() {} fn f() { g.sketch(\"A\", 2, 2, paint); }",
             "callback paint must take 2 arguments"),
            ("use lantern as g; fn f() { g.sketch(\"A\", 2, 2, paint()); }", "callback by name"),
            ('use lantern as g; fn f() { g.sketch("A", 2, 2, paint()); } '
             'fn paint(g.Frame frame, g.Input event) -> result<unit> { ok(()) }', "callback by name"),
            ('use std seq; fn f() { seq.map([1], wrong(3)); }', "pass the callback"),
            ('fn f() { apply(3, double()); } fn double(int n) -> int { n * 2 } '
             'fn apply(int n, fn(int) -> int f) -> int { f(n) }', "pass a function by name"),
        ]:
            source.write_text(text)
            run("emit-module", source, "-o", module, error=expected)
        for text in (
            "fn f() { let a = 1; print(b); }",
            "fn f() { let north = 1; let worth = 2; print(forth); }",
            "fn f() { if true { let north = 1; } print(nroth); }",
        ):
            source.write_text(text)
            assert b"did you mean" not in run("emit-module", source, "-o", module, error="unknown value").stderr
        # Consume an engine, an alias or a misplaced delimiter before
        # reporting the conflict. EOF belongs just beyond the last token.
        for body, position in [
            ("use lantern engine;\nuse lantern engine;", "2:13: duplicate engine import"),
            ("use std math as x;\nuse std text as x;", "2:17: duplicate or reserved module alias x"),
            ("use std math as", "1:16: unexpected end of file"),
            ("use std math\nfn f() {}", "2:1: expected ;, got fn"),
        ]:
            source.write_text(body)
            run("emit-sync", source, "-o", module, error=f"aliases.rv:{position}")
        source.write_text("use lantern as g; fn f() { g.sketch(); }")
        run("emit-sync", source, "-o", module, error="lantern.sketch needs the async runtime")
print("File-local imports, module callbacks, nested types and diagnostics matched all compiler stages")
