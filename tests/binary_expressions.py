"""Check associativity and precedence in long expressions across bootstrap stages."""
from pathlib import Path
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as tmp:
    source = Path(tmp) / "mixed.rv"
    output = Path(tmp) / "mixed.rs"
    count = 512
    source.write_text("fn calculate() -> bool { return 1" + " - 2 * 3" * count + " == 0 || true && false; }")
    arithmetic = "(" * count + "1u64" + " - (2u64 * 3u64))" * count
    expected = f"return (({arithmetic} == 0u64) || (true && false));"
    for n in range(3):
        subprocess.run([root / "build" / f"rustv{n}", "emit-module", source, "-o", output], check=True)
        assert expected in output.read_text(), f"stage {n} changed operator grouping"

    source.write_text("""
fn main() -> int {
    let value = "alpha";
    if value == "beta" || "beta" == value || "alpha" != value { return 1; }
    if "alpha" < value || value != "alphabet"[..5] { return 2; }
    let other = if value == "alpha" { "yes" } else { "no" };
    if other != "yes" { return 3; }
    return 0;
}
""")
    for n in range(3):
        driver = root / "build" / f"rustv{n}"
        subprocess.run([driver, "emit-module", source, "-o", output], check=True)
        body = output.read_text()
        assert 'String::from("beta")' not in body, body
        assert 'String::from("alphabet")' in body and 'String::from("yes")' in body, body
        app = Path(tmp) / "compare"
        subprocess.run([driver, "build", source, "-o", app], check=True)
        subprocess.run([app], check=True)

    source.write_text("""
fn count() -> int { print("once"); return 65; }
fn main() {
    let value: list<list<int>> = [[0xA5, 3]];
    let digits = value[0];
    print(int_text(digits[0] >> 4));
    print(int_text(digits[0] & 15));
    print(int_text(~0));
    print(int_text(~0 << 63));
    print(int_text(16 >> 1 >> 2));
    print(int_text(1 << 1 + 2 * 3));
    print(int_text(0 | 7 ^ 2 & 1 << 1));
    print(int_text(1 << 64));
    print(int_text(4 >> count()));
    if 2 | 8 == 10 && (1 << 63) << 1 == 0 { print("pass"); }
}
""")
    lowered = []
    for n in range(3):
        driver = root / "build" / f"rustv{n}"
        app = Path(tmp) / "bits"
        subprocess.run([driver, "emit-module", source, "-o", output], check=True)
        lowered.append(output.read_text())
        subprocess.run([driver, "build", source, "-o", app], check=True)
        actual = subprocess.check_output([app], text=True).splitlines()
        assert actual == ["10", "5", str(2**64 - 1), str(2**63), "2", "128",
                          "5", "1", "once", "2", "pass"], actual
    assert len(set(lowered)) == 1, "stages disagree on bit operations"

    lowered = []
    text_sum = root / "tests" / "text_sum.rv"
    for n in range(3):
        driver = root / "build" / f"rustv{n}"
        app = Path(tmp) / "concatenate"
        subprocess.run([driver, "emit-module", text_sum, "-o", output], check=True)
        lowered.append(output.read_text())
        subprocess.run([driver, "build", text_sum, "-o", app], check=True)
        actual = subprocess.check_output([app], text=True, encoding="utf-8")
        assert actual == "index\nsuffix\n雨\n[雨雨 13] swaps\n[雨雨 13] swaps!\n雨雨雨\n", actual
    assert len(set(lowered)) == 1, "stages disagree on text addition"

    for expr in ["true | false", "~true", "0 >> 1.5", "1.0 & 1", "false ^ 3",
                 '"a" + 2', '2 + "b"', "true + false", '"a" - "b"']:
        source.write_text(f"fn main() {{ let value = {expr}; }}")
        result = subprocess.run([driver, "build", source, "-o", app], capture_output=True)
        assert result.returncode != 0, expr
