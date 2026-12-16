"""Check associativity and precedence in long expressions across bootstrap stages."""
from pathlib import Path
import subprocess
import tempfile

from module_examples import program

root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as tmp:
    source = Path(tmp) / "mixed.rv"
    output = Path(tmp) / "mixed.rs"
    # Rebinding the output buffer in each loop iteration must transfer it.
    # A clone here copies the growing expression once per operator.
    for n in range(3):
        driver = root / "build" / f"rustv{n}"
        subprocess.run([driver, "emit-sync", "--inline", root / "compiler/instructions.rv",
                        root / "compiler/expressions.rv", "-o", output], check=True)
        renderer = output.read_text().split("fn rv_binary_expression(", 1)[1].split("pub use ", 1)[0]
        assert "Clone::clone(&p_out)" not in renderer
        for step in ("open", "middle", "close"):
            assert f"rv_binary_{step}(p_out," in renderer
    comparisons = root / "tests/comparison_reads.rv"
    program(Path(tmp), comparisons, "last first left\n")
    for n in range(3):
        driver = root / "build" / f"rustv{n}"
        subprocess.run([driver, "emit-module", comparisons, "-o", output], check=True)
        body = output.read_text()
        direct = body.split("fn rv_same(", 1)[1].split("\n}", 1)[0]
        assert "Clone::clone" not in direct, direct
        assert "p_a.p_label == p_b.p_label" in direct and "p_a.p_bounds.1 >= 7u64" in direct
        assert "Clone::clone(&p_a.p_label) != Box::pin(rv_edit" in body
        assert "Clone::clone(&p_values) != RvList::new" in body
    count = 512
    source.write_text("fn calculate(int n, bool ready) -> bool { return 1" + " - n * 3" * count + " == 0 || ready && false; }")
    arithmetic = "(" * count + "1u64" + " - (p_n * 3u64))" * count
    expected = f"return (({arithmetic} == 0u64) || (p_ready && false));"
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
struct Reading(text label);
struct Report(option<Reading> sample);
fn present<T>(option<T> item) -> bool { return item != none(); }
fn measured() -> option<Reading> {
    print("once");
    return some(Reading("x"));
}
fn main() -> int {
    let report = Report(some(Reading("ready")));
    let absent: option<Reading> = none();
    if report.sample == none() || none() != absent { return 1; }
    if none() == report.sample || absent != none() { return 2; }
    if !present(report.sample) || present(absent) { return 3; }
    if ((none()) == measured()) || false && measured() != none() { return 4; }
    if none() == some(none() == some(42)) || none() != (absent) { return 5; }
    if none() != none() || !(none() == (none())) { return 6; }
    let cells = [absent, report.sample];
    if cells[1] == none() || none() != cells[0] { return 7; }
    if (if true { report.sample } else { absent }) == none() { return 8; }
    if 1 + 2 * 3 - 4 + 1 << 1 + 1 != 16 || absent != none() && none() == report.sample { return 9; }
    if let some(entry) = report.sample { print(entry.label); }
    return 0;
}
""")
    lowered = []
    for n in range(3):
        driver = root / "build" / f"rustv{n}"
        subprocess.run([driver, "emit-module", source, "-o", output], check=True)
        body = output.read_text()
        assert "Option::is_none(&(p_report.p_sample))" in body
        assert "Option::is_some(&(p_item))" in body
        lowered.append(body)
        app = Path(tmp) / "presence"
        subprocess.run([driver, "build", source, "-o", app], check=True)
        assert subprocess.check_output([app], text=True).splitlines() == ["once", "ready"]
    assert len(set(lowered)) == 1, "stages disagree on option tests"

    # A pair of arbitrary options still needs equality on its payload.
    for initializer in ['some(R("x"))', 'none()']:
        source.write_text('struct R(text key); fn main() { let a: option<R> = '
                          + initializer + '; let same = a == a; }')
        for n in range(3):
            driver = root / "build" / f"rustv{n}"
            result = subprocess.run([driver, "build", source, "-o", app], capture_output=True)
            assert result.returncode != 0 and b"add `eq`" in result.stderr, result.stderr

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
