"""Compare import scope and type spelling across bootstrap stages."""
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as temp:
    folder = Path(temp)
    output = folder / "app"
    generated = folder / "module.rs"
    a, b = folder / "a.rv", folder / "b.rv"
    previous = None
    for stage in range(3):
        driver = ROOT / f"build/rustv{stage}"

        def call(*args, error=None):
            result = subprocess.run([driver, *args], capture_output=True, timeout=90, text=True)
            if error:
                assert result.returncode and error in result.stderr, (args, result)
            else:
                assert not result.returncode, (args, result)

        source = ROOT / "tests/import_paths.rv"
        call("build", source, "-o", output)
        assert subprocess.check_output([output]) == b"art.Vec2 north\n"
        call("emit-module", source, "-o", generated)
        if previous is not None:
            assert generated.read_bytes() == previous
        previous = generated.read_bytes()
        assert b"rustv_modules::sdl::Rect" in previous and b"lantern::rv_Vec2" in previous

        a.write_text('use std text as x; fn title() -> text { return x.lower("LOCAL"); }')
        b.write_text('use std math as x; fn main() { if x.abs(-1.0) == 1.0 { print(title()); } }')
        call("build", a, b, "-o", output)
        assert subprocess.check_output([output]) == b"local\n"
        b.write_text('fn main() { print(x.lower("Other")); }')
        call("build", a, b, "-o", output, error="unknown value x")

        a.write_text("use lantern as ui; use std math as m; " +
                     "fn norm(list<ui.Vec2> points) -> f32 { return m.abs(ui.length(points[0])); }")
        call("emit-sync", a, "-o", generated)
        assert "lantern::rv_Vec2" in generated.read_text()
        a.write_text("use native as n; export fn count(n.View bytes) -> int { return n.length(bytes); }")
        call("emit-header", a, "-o", generated)
        assert "rv_count(RustV_View p_bytes)" in generated.read_text()
        for source, why in [
            ("use std math as x; use std text as x;", "duplicate or reserved module alias x"),
            ("use std math as text; use std text;", "conflicts with an earlier alias"),
            ("use std text; use std math as text;", "reserved module alias text"),
            ("use std text as lantern;", "reserved module alias lantern"),
            ("use lantern as true;", "reserved module alias true"),
            ("use std math as _;", "reserved module alias _"),
            ("use std math as ;", "expected identifier"),
        ]:
            a.write_text(source)
            call("emit-module", a, "-o", generated, error=why)
print("Three stages agreed on file-local aliases, callbacks, qualified types, fields and native buffers")
