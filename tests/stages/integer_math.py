# SPDX-License-Identifier: GPL-3.0-only
"""Checked arithmetic, bit operations and standard generic constraints."""
from decimal import Decimal, localcontext
from pathlib import Path
from tempfile import TemporaryDirectory
import os
import subprocess

from module_examples import ROOT, STAGES, SUFFIX, program, run

SOURCE = ROOT / "tests/programs/math/integer_math.rv"


def check_angle_digits():
    # Machin's identity, with enough terms for all 1,196 retained bits.
    def atan_inverse(divisor):
        x = Decimal(1) / divisor
        total = Decimal(0)
        for n in reversed(range(352)):
            total = Decimal(1) / (2*n + 1) - x*x*total
        return x*total

    with localcontext() as ctx:
        ctx.prec = 480
        remainder = 1 / (8*atan_inverse(5) - 2*atan_inverse(239))
        code = (ROOT / "core/math/angles.rv").read_text(encoding="utf-8")
        for index in range(4, 50):
            remainder *= 1 << 26
            assert f"{index} {{ 0x{int(remainder):07x} }}" in code, index
            remainder -= int(remainder)


check_angle_digits()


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
    invalid(work, "fn f(f32 x) { bit_cast::<int>(x); }", "bit_cast needs equal widths")
    invalid(work, "fn f() { let y = 1u8; bit_cast::<f32>(y); }", "bit_cast needs equal widths")
    invalid(work, "fn f() { bit_cast::<bool>(1u8); }", "bit_cast needs a concrete integer")
    invalid(work, "fn f() { bit_cast::<u32>(false); }", "bit_cast needs an integer or float")
    invalid(work, "fn f() { bit_cast(1); }", "specify a destination type")
    invalid(work, "fn f() { let cast: fn(f32) -> u32 = bit_cast; }", "unknown value bit_cast")
    invalid(work, "fn f(f32 x) -> int { bit_cast::<u32>(x) }", "expected `int`, found `u32`")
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
    limits = work / "limits.rv"
    for lower, upper in [("2f64", "1f64"), ("math.sqrt64(-1f64)", "0f64"),
                         ("0f64", "math.sqrt64(-1f64)")]:
        limits.write_text("use std math;\nfn main() { print(int_text(math.bits64("
                          f"math.clamp64(0f64, {lower}, {upper})))); }}\n", encoding="utf-8")
        subprocess.run([STAGES[-1], "build", limits, "-o", app], check=True, timeout=180)
        failed = subprocess.run([app], capture_output=True, timeout=30)
        assert failed.returncode and b"invalid clamp bounds" in failed.stderr, failed
    shadow = work / "shadow.rv"
    shadow.write_text("""fn int_text(int n) -> text { if n == 1 { "one" } else { "other" } }
fn parse_int(text input) -> int { if input == "one" { 1 } else { 0 } }
fn main() -> result<unit> { print(int_text(parse_int("one"))); ok(()) }
""", encoding="utf-8")
    program(work, shadow, "one\n")
    if len(STAGES) > 1:
        host = emit(work, SOURCE)
        reference = SOURCE.with_name("integer_math_reference.rv")
        with host.open("ab") as stream:
            stream.write(b"\n" + subprocess.check_output(
                [STAGES[0], "project", "lower", reference], timeout=90))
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
export fn level(f64 x) -> f64 { m.log2_64(x) + m.ln_1p64(x) }
export fn growth(f64 x) -> f64 { m.exp_m1_64(x) + m.sinh64(x) }
export fn angle(f64 a, f64 b) -> f64 { m.atan2_64(a, b) }
export fn turn(f64 x) -> f64 { m.cos64(x) + m.sin64(x) + m.tan64(x) }
export fn raise(f64 a, f64 b) -> f64 { m.pow64(a, b) }
export fn length(f32 a) -> f32 { sqrt(a) }
export fn norm(f64 a, f64 b) -> f64 { m.sqrt64(m.hypot64(a, b)) }
export fn signed(i64 a, i64 b, int n) -> i64 { combine(a, b, n) }
export fn unsigned(int a, int b, int n) -> int { combine(a, b, n) }
export fn encode(f32 value) -> int { m.half_bits(value) }
export fn nearest(f64 x, f64 limit) -> f64 { m.min64(limit, m.round64(x)) }
export fn upper(f32 x) -> f32 { m.ceil(x) }
export fn scale(int n) -> int { option_unwrap_or(m.mul_div(n, 2, 3), 0) }
""", encoding="utf-8")
        emit(work, bare, "--slices")
        (work / "bare.rs").write_text('#![no_std]\n#![forbid(unsafe_code)]\ninclude!("portable.rs");\n')
        subprocess.run(["rustc", "--edition=2021", "--crate-type=lib", "--emit=metadata",
                        "-Dwarnings", "bare.rs"], cwd=work, check=True, timeout=90)
        print("Checked 4,096 pairs on each integer type against wide arithmetic, all 16-bit float encodings and no_std slices")
print("Integer math and standard module constraints passed")
