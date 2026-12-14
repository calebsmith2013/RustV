"""Text interpolation uses ordinary RustV expressions and original source coordinates."""
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
tests = [
    ('f"{}"', "{", "expected an expression"),
    ('f"spare }}"', "", None),
    ('f"a }"', "}", "unmatched }"),
    ('f"雪 {1"', "{", "unclosed field"),
    ('f"x {0, 1}"', ",", "one expression per"),
    ('f"x {1 + }"', "}", "expected an expression before the end of the interpolation field"),
    ('f"x {(1}"', "}", "expected ) before the end of the interpolation field"),
    ('f"x {fail(). }"', "}", "before the end of the interpolation field"),
    ('f"🦀 {missing}"', "missing", "unknown value missing"),
    (r'f"\u{96ea} {text_join([\"a\"], missing)}"', "missing", "unknown value missing"),
    (r'f"\u{96ea} {text_join(["a}:雪//", "\""], missing)}"', "missing", "unknown value missing"),
    ('f"{f"{text_join(["ñ"], unknown)}"}"', "unknown", "unknown value unknown"),
    ('f"{text_join(["x"], ", "):2048}"', ":2048", "width must be between"),
    (r'f"{text_join(["\j"], ", ")}"', r'"\j"', "invalid escape"),
    ('f"{fail(bad: 1)}"', "bad", "unknown parameter bad"),
    ('f"{{{{ {""} }}}}"', "", None),
    ('f"{":"}"; // f"{incomplete"', "", None),
    ('f"{' * 24 + '1' + '}"' * 24, "", None),
    ('f"{' * 25 + '1' + '}"' * 25, 'f"{1', "nested too deeply"),
    ('f"a {fail(8)}"', "fail", "expects"),
    ('f"x {1e500}"', "1e500", "f32 exceeds native range"),
    ('f"x {7:}"', ":", "invalid interpolation format"),
    ('f"x {7:1025}"', ":", "width must be between"),
    ('f"x {7:000}"', ":", "width must be between"),
    ('f"x {7:^06}"', ":", "either alignment or zero"),
    ('f"x {1.0:.}"', ":", "precision needs digits"),
    ('f"x {1.0:.21}"', ":", "precision must be between"),
    ('f"x {1.0:.*}"', ":", "precision needs digits"),
    ('f"x {1.0:.3x}"', ":", "precision needs digits"),
    ('f"x {7:x?}"', ":", "invalid interpolation format"),
    ('f"x {7:>4$}"', ":", "invalid interpolation format"),
    ('f"x {7:{2}}"', ":", "invalid interpolation format"),
    ('f"{{ {2} }}"', "", None),
    ('"f{literal}"', "", None),
]
with tempfile.TemporaryDirectory() as tmp:
    source, module, app = [Path(tmp) / f for f in ("test.rv", "test.rs", "app")]
    previous = None
    for stage in range(3):
        driver = ROOT / f"build/rustv{stage}"
        program = ROOT / "tests/interpolation.rv"
        subprocess.run([driver, "emit-module", program, "-o", module], check=True)
        if previous is not None:
            assert module.read_bytes() == previous
        previous = module.read_bytes()
        subprocess.run([driver, "build", program, "-o", app], check=True)
        assert subprocess.check_output([app]).decode() == "mark 2\nmark 3\n{雪} 8/9 4 6\n"
        formatted = subprocess.check_output([driver, "fmt", "--stdout", program])
        source.write_bytes(formatted)
        assert subprocess.check_output([driver, "fmt", "--stdout", source]) == formatted
        subprocess.run([driver, "emit-module", source, "-o", module], check=True)
        assert module.read_bytes() == previous
        for item, mark, failure in tests:
            prefix = '    let label = '
            source.write_text("fn fail() -> int { return 0; }\nfn main() {\n" + prefix + item + ";\n}\n")
            proc = subprocess.run([driver, "emit-module", source, "-o", module], capture_output=True, text=True)
            if not failure:
                assert not proc.returncode, (item, proc)
            else:
                position = len(prefix) + item.index(mark) + 1
                assert proc.returncode and failure in proc.stderr and f":3:{position}:" in proc.stderr, (item, proc)
print("Interpolated fields, value order, escaping and diagnostic positions passed three stages")
