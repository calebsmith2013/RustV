# SPDX-License-Identifier: GPL-3.0-only
"""Checked arithmetic, bit operations and standard generic constraints."""
from pathlib import Path
from tempfile import TemporaryDirectory
import os
import subprocess

from module_examples import ROOT, STAGES, SUFFIX, program, run

SOURCE = ROOT / "tests/integer_math.rv"


def emit(work, path, *options):
    emitted = set()
    dest = work / "portable.rs"
    for stage in STAGES:
        subprocess.run([stage, "emit-sync", *options, path, "-o", dest], check=True, timeout=60)
        emitted.add(dest.read_bytes())
    assert len(emitted) == 1, path
    return dest


def invalid(work, code, message):
    path = work / "bad.rv"
    path.write_text("use std math as m; " + code + " fn main() {}\n", encoding="utf-8")
    reports = set()
    for stage in STAGES:
        for mode in (["check", "--fast", path], ["emit-sync", path, "-o", work / "bad.rs"]):
            proc = subprocess.run([stage, *mode], cwd=work, capture_output=True, text=True,
                                  env=dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0"), timeout=30)
            assert proc.returncode == 1 and message in proc.stderr, (stage, proc)
            assert "panicked" not in proc.stderr and "RvInteger" not in proc.stderr, proc.stderr
            reports.add(proc.stderr)
    assert len(reports) == 1, reports


with TemporaryDirectory(prefix="RustV integer math ") as tmp:
    work = Path(tmp)
    for stage in STAGES:
        assert run(work, SOURCE, stage) == "integer math ok\n", stage
    invalid(work, "fn f(f32 x) { m.count_ones(x); }", "the `integer` bound requires an integer type")
    invalid(work, "fn f<T: number>(T x) -> T { m.saturating_add(x, x) }", "declare `T: integer`")
    invalid(work, "fn f() { m.abs_diff(-1i64, 1); }", "expected `i64`, found `int`")
    invalid(work, "fn f() { m.rotate_left(1i64, 1i64); }", "expected `int`, found `i64`")
    invalid(work, "fn f() { int_text(1i64); }", "expected `int`, found `i64`")
    invalid(work, "fn f() { parse_i64(false); }", "expected `text`, found `bool`")
    conversions = SOURCE.with_name("integer_text.rv")
    program(work, conversions, "integer text ok\n")
    code = emit(work, conversions).read_text(encoding="utf-8")
    for call in ("RvRead::rv_int_text(p_right)", "RvRead::rv_i64_text(p_left)",
                 "RvRead::rv_parse_i64(String::as_str(&p_a.p_label))",
                 "RvRead::rv_parse_int(String::as_str(&p_b))"):
        assert call in code, call
    updates = SOURCE.with_name("conditional_updates.rv")
    program(work, updates, "conditional counters ok\n")
    code = emit(work, updates).read_text(encoding="utf-8")
    assert "let rhs = if p_yes { 1u64 } else { 0 }" in code
    assert "let rhs = if p_yes { 2i64 } else { 0 }" in code
    assert "if false {\n{let rhs = 1u64;" in code
    assert "if true {\n{let rhs = 2.5f64;" in code
    overflow = work / "overflow.rv"
    overflow.write_text("""fn main() {
    let mut limit = 18446744073709551615;
    if true { limit += 1; }
    print(int_text(limit));
}
""", encoding="utf-8")
    app = work / ("overflow" + SUFFIX)
    subprocess.run([STAGES[-1], "build", "-O", overflow, "-o", app], check=True, timeout=180)
    result = subprocess.run([app], capture_output=True, timeout=30)
    assert result.returncode and b"overflow" in result.stderr, result
    shadow = work / "shadow.rv"
    shadow.write_text("""fn int_text(int n) -> text { if n == 1 { "one" } else { "other" } }
fn parse_int(text input) -> int { if input == "one" { 1 } else { 0 } }
fn main() -> result<unit> { print(int_text(parse_int("one"))); ok(()) }
""", encoding="utf-8")
    program(work, shadow, "one\n")
    if len(STAGES) > 1:
        host = emit(work, SOURCE)
        with host.open("ab") as stream:
            stream.write(b"\n" + SOURCE.with_suffix(".rs").read_bytes())
        app = work / ("checks" + SUFFIX)
        subprocess.run(["rustc", "--edition=2021", "-Dwarnings", host, "-o", app],
                       check=True, timeout=120)
        subprocess.run([app], check=True, timeout=30)
        bare = work / "bare.rv"
        bare.write_text("""
use native;
use std math as m;
fn combine<T: integer>(T a, T b, int n) -> T {
    let (sum, overflow) = m.overflowing_add(a, b);
    let r = m.rotate_left(if overflow { a } else { sum }, n);
    option_unwrap_or(m.checked_div(r, b), m.saturating_sub(a, b))
}
export fn signed(i64 a, i64 b, int n) -> i64 { combine(a, b, n) }
export fn unsigned(int a, int b, int n) -> int { combine(a, b, n) }
""", encoding="utf-8")
        emit(work, bare, "--slices")
        (work / "bare.rs").write_text('#![no_std]\n#![forbid(unsafe_code)]\ninclude!("portable.rs");\n')
        subprocess.run(["rustc", "--edition=2021", "--crate-type=lib", "--emit=metadata",
                        "-Dwarnings", "bare.rs"], cwd=work, check=True, timeout=90)
        print("Checked 4,096 pairs on each integer type against wide arithmetic and compiled no_std slices")
print("Integer math and standard module constraints passed")
