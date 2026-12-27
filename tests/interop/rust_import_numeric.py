#!/usr/bin/env python3
"""Check scalar Rust import against rustc, including inverse angle error bounds."""
from pathlib import Path
import subprocess
import sys
import tempfile

importer, compiler = (Path(arg).resolve() for arg in sys.argv[1:3])
program = r"""
const LOG_HALF: f64 = -std::f64::consts::LN_2;
const TINY: f32 = 1e-9;
#[inline]
pub fn blend(x: f32, y: f32, amount: f32) -> f32 {
    (1. - amount) * x + amount * y
}
pub fn step(x: f32, y: f32, distance: f32) -> f32 {
    x + (y - x).clamp(-distance, distance)
}
#[inline(always)]
pub fn average(a: f64, b: f64) -> f64 {
    if a > b {
        a + LOG_HALF + (b - a).exp().ln_1p()
    } else {
        b + LOG_HALF + (a - b).exp().ln_1p()
    }
}
#[inline(never)]
pub fn area(x1: f64, x2: f64, y1: f64, y2: f64) -> f64 {
    (x1 - x2).abs() * (y1 + y2) / 2.0
}
pub fn bounded(a: f64, b: f64) -> f64 {
    let mut limit: f64 = -5.0;
    limit -= 0.25;
    a.max(b).clamp(limit, 42.5)
}
pub fn scale(m: f32) -> f32 {
    let mut n: f32 = 1.25;
    n += TINY.ln_1p().exp_m1();
    n * (m.abs().sqrt() + 1.5e-3) + -0.0f32
}
pub fn distance(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt().min(1e100)
}
pub fn class32(n: f32) -> u64 {
    if n.is_nan() { 2 } else if n.is_infinite() { 1 } else { 0 }
}
pub fn class64(n: f64) -> u64 {
    if n.is_nan() { 2 } else if n.is_infinite() { 1 } else { 0 }
}
pub fn magnitude(n: i64) -> u64 { n.unsigned_abs() }
pub fn root(n: u64) -> u64 { n.isqrt() }
pub fn index_root(n: usize) -> usize { n.isqrt() }
pub fn sign(n: i64) -> i64 {
    if n < 0 { -1 } else if n > 0 { 1 } else { 0 }
}
pub fn safe(n: i64) -> Option<i64> { n.checked_add(-1) }
pub fn ratio(n: i64) -> Option<i64> { n.checked_div(-1) }
pub fn quotient(n: i64, d: i64) -> Option<i64> { n.checked_div_euclid(d) }
pub fn modulus(n: i64, d: i64) -> Option<i64> { n.checked_rem_euclid(d) }
pub fn inverse_sine(n: f64) -> f64 { n.asin() }
pub fn inverse_cosine(n: f64) -> f64 { n.acos() }
pub fn angle(n: f64) -> f64 { n.asin() - n.acos() }
pub fn bounds() -> i64 { -9_223_372_036_854_775_808i64 }
pub fn bits(n: i64) -> u64 { n as u64 }
pub fn signed(n: u64) -> i64 { n as i64 }
pub fn cast_float(n: i64) -> f32 { n as f32 }
pub fn cast_real(n: u64) -> f64 { n as f64 }
pub fn cast_usize(v: f64) -> usize { v as usize }
pub fn cast_signed(v: f32) -> i64 { v as i64 }
pub fn truncate(v: f64) -> f32 { v as f32 }
pub fn promote(v: f32) -> f64 { v as f64 }
pub fn random(n: u64) -> u64 {
    n.wrapping_mul(6364136223846793005u64).wrapping_add(1)
}
pub fn convert(math: u8) -> f32 { (math as f32).to_radians().sin() }
pub fn exact() -> f32 { 1.0000000596046447753906250000000000000001 }
pub fn zero() -> f64 { -0.0 }
pub fn minimum() -> i64 { i64::MIN }
pub fn with_units(x: i64) -> i64 {
    let mut value: i64 = -5;
    value += x;
    value % 4
}
pub fn span() -> i64 {
    let mut sum = 0i64;
    for n in -7i64..=4 { sum += n; }
    sum
}
pub fn samples() -> f64 {
    let mut values = vec![1.5f64, -0.25f64, 7.25f64];
    values[1] += 2.0;
    let mut sum = 0.0f64;
    for value in values.iter().copied() { sum += value; }
    sum + values.first().copied().unwrap_or(0.0)
}
pub fn ratio32(n: u64, d: usize) -> f32 { n as f32 / d as f32 }
pub fn half(n: u64) -> u64 { n / 2 }
"""

checks = r"""
mod reference;
mod emitted;
use emitted::rustv as rv;

fn check_angle(x: f64) {
    let a = rv::rv_inverse_sine(x);
    let c = rv::rv_inverse_cosine(x);
    let difference = rv::rv_angle(x);
    if !(-1.0..=1.0).contains(&x) {
        assert!(a.is_nan() && c.is_nan() && difference.is_nan(), "x={x:?}");
        return;
    }
    // RustV uses its own inverse functions. Compare each component
    // before cancellation and require exact subtraction of those results.
    let limit = if x == 0.0 || x.abs() == 1.0 { 0 } else { 4 };
    for (name, got, expected) in [
        ("asin", a, reference::inverse_sine(x)),
        ("acos", c, reference::inverse_cosine(x)),
    ] {
        assert!(got.is_finite() && got.to_bits().abs_diff(expected.to_bits()) <= limit,
                "{name}({x:?}) = {got:?}, expected {expected:?} within {limit} ULPs");
    }
    assert_eq!(difference.to_bits(), (a - c).to_bits(), "x={x:?}");
    let expected = reference::angle(x);
    assert!((difference - expected).abs() <= 4.0 * f64::EPSILON,
            "angle({x:?}) = {difference:?}, expected {expected:?}");
}

fn main() {
    for center in [0.0_f64, 0.5, 0.5778901167472738, std::f64::consts::FRAC_1_SQRT_2, 1.0] {
        let bits = center.to_bits();
        for raw in bits.saturating_sub(1)..=bits + 1 {
            check_angle(f64::from_bits(raw));
            check_angle(-f64::from_bits(raw));
        }
    }
    for n in [0.0, -0.0, f64::INFINITY, f64::NEG_INFINITY, f64::NAN, -f64::NAN] {
        check_angle(n);
        assert_eq!(rv::rv_class32(n as f32), reference::class32(n as f32));
        assert_eq!(rv::rv_class64(n), reference::class64(n));
    }
    assert_eq!(rv::rv_bounds(),i64::MIN);
    assert_eq!(rv::rv_minimum(),i64::MIN);
    assert_eq!(rv::rv_exact().to_bits(),reference::exact().to_bits());
    assert_eq!(rv::rv_zero().to_bits(),reference::zero().to_bits());
    assert_eq!(rv::rv_span(),reference::span());
    assert_eq!(rv::rv_samples().to_bits(),reference::samples().to_bits());
    let mut seed = 371u64;
    for i in 0..100_000 {
        let n = match i {
            0 => i64::MIN, 1 => i64::MAX, 2 => 0, 3 => -1, _ => seed as i64
        };
        let value = n as u64;
        assert_eq!(rv::rv_random(seed),reference::random(seed));
        assert_eq!(rv::rv_root(seed),reference::root(seed));
        assert_eq!(rv::rv_index_root(seed),reference::index_root(seed as usize) as u64);
        assert_eq!(rv::rv_sign(n),reference::sign(n));
        assert_eq!(rv::rv_with_units(n/2),reference::with_units(n/2));
        assert_eq!(rv::rv_safe(n),reference::safe(n));
        assert_eq!(rv::rv_ratio(n),reference::ratio(n));
        for d in [-1,0,1,-60,60,i64::MIN,i64::MAX,seed as i64] {
            assert_eq!(rv::rv_quotient(n,d),reference::quotient(n,d));
            assert_eq!(rv::rv_modulus(n,d),reference::modulus(n,d));
        }
        let unit = (n as f64) / i64::MAX as f64;
        check_angle(unit);
        assert_eq!(rv::rv_magnitude(n),reference::magnitude(n));
        assert_eq!(rv::rv_ratio32(value, 19),reference::ratio32(value, 19));
        assert_eq!(rv::rv_half(value),reference::half(value));
        assert_eq!(rv::rv_bits(n),reference::bits(n));
        assert_eq!(rv::rv_signed(value),reference::signed(value));
        assert_eq!(rv::rv_cast_real(value).to_bits(),reference::cast_real(value).to_bits());
        assert_eq!(rv::rv_cast_float(n).to_bits(),reference::cast_float(n).to_bits());
        assert_eq!(rv::rv_convert(i%256).to_bits(),reference::convert(i as u8).to_bits());
        let a = n as f64 / 1.0e15;
        seed = reference::random(seed);
        let b = seed as f64 / 1.0e15;
        let (x,y,w) = (a as f32,b as f32,(i%101) as f32/100.);
        assert_eq!(rv::rv_step(x,y,w).to_bits(),reference::step(x,y,w).to_bits());
        assert_eq!(rv::rv_blend(x,y,w).to_bits(),reference::blend(x,y,w).to_bits());
        assert_eq!(rv::rv_average(a,b).to_bits(),reference::average(a,b).to_bits());
        assert_eq!(rv::rv_area(a,b,b,a).to_bits(),reference::area(a,b,b,a).to_bits());
        assert_eq!(rv::rv_bounded(a,b).to_bits(),reference::bounded(a,b).to_bits());
        assert_eq!(rv::rv_distance(a,b).to_bits(),reference::distance(a,b).to_bits());
        assert_eq!(rv::rv_scale(x).to_bits(),reference::scale(x).to_bits());
        let (single,double) = (f32::from_bits(seed as u32),f64::from_bits(seed));
        assert_eq!(rv::rv_class32(single), reference::class32(single));
        assert_eq!(rv::rv_class64(double), reference::class64(double));
        assert_eq!(rv::rv_cast_usize(double),reference::cast_usize(double) as u64);
        assert_eq!(rv::rv_cast_signed(single),reference::cast_signed(single));
        if single.is_finite() {
            assert_eq!(rv::rv_promote(single).to_bits(),reference::promote(single).to_bits());
        }
        if double.is_finite() {
            assert_eq!(rv::rv_truncate(double).to_bits(),reference::truncate(double).to_bits());
        }
    }
}
"""

bad = [
    "fn invalid() -> i64 { 9223372036854775808i64 }",
    "fn invalid() -> i64 { -9223372036854775809 }",
    "fn invalid() -> f32 { 1e40 }",
    "fn invalid() -> f64 { 1e320 }",
    "fn invalid(x: f32) -> f32 { 3f64 * x }",
    "fn invalid(x: f32) -> f64 { x }",
    "fn invalid(x: f64) -> f64 { x.min(1.0f32) }",
    "fn invalid() -> f32 { 7 }",
    "fn invalid(x: f32) -> bool { x as bool }",
    "fn invalid(x: i64) -> u8 { x as u8 }",
    "fn invalid(x: u64) -> i64 { x + -1i64 }",
    "fn invalid(x: f32) -> f32 { x.sin(2.0) }",
    "#[inline(test)] fn invalid() -> f64 { 0.0 }",
    "#[cfg(any())] fn invalid() -> f64 { 0.0 }",
]

with tempfile.TemporaryDirectory(prefix="rustv-numbers-") as tmp:
    root = Path(tmp)
    source = root / "reference.rs"
    source.write_text(program)
    translated = subprocess.check_output([importer, source])
    assert b"use std math;" in translated and b"use rust native" not in translated
    rv = root / "functions.rv"
    rv.write_bytes(translated)
    subprocess.run([compiler, "emit-sync", rv, "-o", root/"emitted.rs"], check=True)
    (root / "checks.rs").write_text(checks)
    subprocess.run(["rustc", "--edition=2021", "-O", "-Adead_code", "checks.rs"], cwd=root, check=True)
    subprocess.run([root / "checks"], check=True)
    for sample in bad:
        source.write_text(sample)
        result = subprocess.run([importer, source], capture_output=True)
        assert result.returncode and not result.stdout and b"reference.rs:1:" in result.stderr, sample
    print(f"Scalar imports matched rustc for 100000 values and rejected {len(bad)} invalid or unsupported cases")
