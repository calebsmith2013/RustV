# SPDX-License-Identifier: GPL-3.0-only
"""Numeric bounds on type declarations, operators, ranges and interpolation."""
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


def rejected(work, source, message):
    path = work / "bad.rv"
    path.write_text(source + "\nfn main() {}\n", encoding="utf-8")
    reports = set()
    for stage in STAGES:
        for mode in (["check", "--fast", path], ["emit-sync", path, "-o", work / "bad.rs"]):
            result = subprocess.run([stage, *mode], capture_output=True, text=True, timeout=30,
                                    env=dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0"))
            assert result.returncode == 1 and message in result.stderr, (source, stage, message, result)
            assert "panicked" not in result.stderr and "RvInteger" not in result.stderr, result
            reports.add(result.stderr)
    assert len(reports) == 1, reports


with TemporaryDirectory(prefix="RustV numeric bounds ") as temp:
    work = Path(temp)
    program(work, ROOT / "tests/numeric_bounds.rv", "numeric bounds ok\n")

    for bound, value, reason in (("integer", "false", "an integer type"),
                                 ("integer", "0.25", "an integer type"),
                                 ("float", "1i64", "f32 or f64"),
                                 ("signed", "2", "a signed integer or float")):
        rejected(work, f"fn f<T: {bound}>(T x) {{}} fn call() {{ f({value}); }}",
                 f"the `{bound}` bound requires {reason}")
    for bound in ("integer", "signed", "float"):
        rejected(work, f"trait {bound} {{}}", f"reserved trait name {bound}")
        rejected(work, f"fn f<T: {bound} + {bound}>() {{}}", f"duplicate bound {bound} for T")
    for bounds in ("ord + float", "float + ord", "integer + float", "float + integer"):
        rejected(work, f"fn f<T: {bounds}>() {{}}", "float cannot be combined with integer, ord or hash for T")
    rejected(work, "struct Word<T: integer>(T x); fn f(Word<f32> x) {}", "the `integer` bound requires")
    rejected(work, "fn f<T: signed>(T x) -> T { ~x }", "declare `T: signed + integer`")
    rejected(work, "fn f<T>(T x) -> T { x ^ x }", "declare `T: integer`")
    rejected(work, "fn f<T: number>(mut T x) { x >>= 2; }", "declare `T: integer`")
    rejected(work, "fn f<T: number>(T x) -> T { -x }", "declare `T: signed`")
    rejected(work, "fn f<T: integer>(T x) -> T { x << x }", "expected `int`, found `T`")
    rejected(work, "fn f<T>(T x, T y) { for i in x..=y {} }", "declare `T: integer`")
    rejected(work, 'fn f<T: show + number>(T x) -> text { f"{x:x}" }', "declare `T: show + integer`")
    rejected(work, 'fn f<T: signed>(T x) -> text { f"{x:.2}" }', "declare `T: float`")
    rejected(work, 'fn f<T: integer>(T x) -> text { f"{x:.2}" }', "the `integer` bound on T excludes `float`")
    rejected(work, "fn f<T: float>(T x) -> T { x >> 1 }", "the `float` bound on T excludes `integer`")
    rejected(work, "fn f<T: float>(T x) -> set<T> { set<T>() }", "the `float` bound on T excludes `ord`")

    # A slice module can use these operations on bare targets.
    path = work / "bare.rv"
    path.write_text("""
use native;
fn combine<T: integer>(T x, T y) -> T {
    let mut v = x;
    for i in x..=y { v ^= i; }
    v
}
fn negate<T: signed>(T x) -> T { -x }
fn flip<T: float>(T x) -> T { negate(x) }
export fn check(int x, int y) -> int { combine(x, y) }
export fn reverse(f64 x) -> f64 { flip(x) }
""", encoding="utf-8")
    emitted = set()
    for stage in STAGES:
        dest = work / "portable.rs"
        subprocess.run([stage, "emit-sync", "--slices", path, "-o", dest], check=True, timeout=60)
        emitted.add(dest.read_bytes())
    assert len(emitted) == 1
    (work / "bare.rs").write_text('#![no_std]\n#![forbid(unsafe_code)]\ninclude!("portable.rs");\n')
    subprocess.run(["rustc", "--edition=2021", "--crate-type=lib", "--emit=metadata",
                    "-Dwarnings", "bare.rs"], cwd=work, check=True, timeout=90)
print("Checked generic integer ranges, masks, signed values, floats, formatting and freestanding code")
