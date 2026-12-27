# Calculate with integers and floats

All [integer types](../language.md#fixed-width-integers) support [checked arithmetic](#check-sizes-before-allocating), [saturation and overflow flags](#choose-an-overflow-policy), [wrapping](#wrap-a-64-bit-counter) and [bit operations](#shift-and-rotate-a-word). Both operands must have the same type. Shift and rotation counts always use `int`. Decimal literals default to `f32` and accept the `f64` suffix for double precision. See [numeric precision](../language.md#numeric-precision).

## Check sizes before allocating

For three rows of four cells and two metadata entries, the total is fourteen. Propagate an empty option as a useful error, or supply an explicit fallback when subtracting a larger amount.

```rustv playground
use std math;

fn main() -> result<unit> {
    let cells = option_ok_or(math.checked_mul(3, 4), "area overflow")?;
    let total = option_ok_or(math.checked_add(cells, 2), "size overflow")?;
    print(int_text(total));
    print(int_text(option_unwrap_or(math.checked_sub(total, 20), 0)));
    return ok(());
}
```

```text
14
0
```

Change the fallback in `option_unwrap_or` from `0` to `99`. The second line now prints `99` because 14 minus 20 is outside the unsigned range. Subtract `14` instead and the result is `0`, even with the new fallback.

### `math.checked_mul`

Multiply two integers and return `none()` if the product falls outside their type's range. Multiplication by zero always succeeds.

### `math.checked_add`

Return the sum of two integers if it fits their type. An overflow yields `none()`.

### `math.checked_sub`

Subtract `b` from `a`. If the difference is outside the type's range, the result is `none()`.

## Calculate a percentage with large totals

Multiplying a large counter by 100 can overflow even when the percentage fits in `int`. Use `math.mul_div` to keep all the digits until after the division.

```rustv playground
use std math;

fn percent(int done, int total) {
    if let some(value) = math.mul_div(done, 100, total) {
        print(f"{value}%");
    } else {
        print("unknown");
    }
}

fn main() {
    percent(250_000_000_000_000_000, 1_000_000_000_000_000_000);
    percent(2, 3);
    percent(0, 0);
    print(int_text(math.mul_high(1 << 32, 1 << 32)));
}
```

```text
25%
66%
unknown
1
```

Change `percent(0, 0)` to `percent(0, 3)`. With a known total, the third line changes from `unknown` to `0%`.

### `math.mul_div`

Calculate `value * multiplier / divisor` with a full-width product and round down. Return `none()` if the divisor is zero or the final quotient exceeds the range of `int`. For example, `math.mul_div(~0, 3, 3)` returns `some(~0)` even though the product alone would overflow.

### `math.mul_high`

Return the upper 64 bits of the exact product of two unsigned `int` values. For example, `math.mul_high(1 << 32, 1 << 32)` returns `1`. Use `math.wrapping_mul` for the lower 64 bits.

## Measure the diagonal of a pixel grid

When panel dimensions are integer pixels, a rounded floating-point result
can be one pixel too large. Keep the whole calculation in integers.

```rustv playground
use std math;

fn main() {
    let diagonal = option_unwrap_or(math.hypot_int(640, 480), 0);
    let side = math.isqrt(255);
    print(f"{diagonal} pixel diagonal");
    print(f"{side} by {side} fits in 255 pixels");
}
```

```text
800 pixel diagonal
15 by 15 fits in 255 pixels
```

### `math.isqrt`

Return the largest integer whose square is at most the input. For example,
`math.isqrt(~0)` returns `4294967295` exactly.

### `math.hypot_int`

Return the square root of `x * x + y * y` rounded down. The sum uses
128 bits. The result is `none()` only if the rounded length exceeds
the range of `int`. For example, `math.hypot_int(~0, 1)` returns
`some(~0)` and `math.hypot_int(~0, ~0)` returns `none()`.
Both functions work in freestanding slice modules.

## Wrap a 64-bit counter

Wrapping operations keep the low bits at the input width. For `i64` these bits represent a signed two's complement value. Subtracting one from zero produces the largest `int` and adding one to that value returns zero.

```rustv playground
use std math;

fn main() {
    let last = math.wrapping_sub(0, 1);
    print(int_text(math.wrapping_add(last, 1)));
    print(int_text(math.wrapping_mul(last, 2)));
}
```

```text
0
18446744073709551614
```

### `math.wrapping_sub`

Subtract at the operand width, discarding any borrow. Subtracting one from the smallest value gives the largest value of that type.

### `math.wrapping_add`

Add at the operand width. The carry beyond the highest bit is discarded.

### `math.wrapping_mul`

Keep the low bits of the product at the operand width. Use this when the algorithm explicitly discards high bits of a multiplication.

## Choose an overflow policy

For a running total, saturate at a type limit. For a counter that loops, keep the low bits at the input width and check whether the operation crossed the boundary. Both choices work in a generic function with `T: integer`.

```rustv playground
use std math as m;

fn main() {
    let high = 9223372036854775807i64;
    let low = -9223372036854775808i64;
    let (sum, overflow) = m.overflowing_add(high, 1i64);
    let (left, underflow) = m.overflowing_sub(0, 1);
    let (product, crossed) = m.overflowing_mul(low, -1i64);
    print(f"{sum} {overflow} {m.saturating_add(high, 1i64)}");
    print(f"{left} {underflow} {m.saturating_sub(0, 1)}");
    print(f"{product} {crossed} {m.saturating_mul(low, -1i64)}");
    print(f"{m.abs_diff(low, high)}");
}
```

```text
-9223372036854775808 true 9223372036854775807
18446744073709551615 true 0
-9223372036854775808 true 9223372036854775807
18446744073709551615
```

### `math.saturating_add`

Add two integers. Clamp a sum outside their type's range to the nearest limit.

### `math.saturating_sub`

Subtract `b` from `a` and clamp the difference. For `int` the lower limit is zero.

### `math.saturating_mul`

Multiply and clamp. The smallest `i64` times `-1i64` yields the largest `i64`.

### `math.overflowing_add`

Return the wrapping sum and a flag that is true if the exact sum was out of range.

### `math.overflowing_sub`

Return the wrapping difference and an overflow flag. For `int` the flag indicates a borrow.

### `math.overflowing_mul`

Return the wrapping product and a flag that is true if the exact product was out of range.

### `math.abs_diff`

Return the absolute distance as an unsigned `int`. The full distance from the smallest to the largest `i64` fits.

## Divide negative values

A truncated quotient rounds toward zero. A Euclidean division gives a nonnegative remainder even when the dividend or divisor is negative. All four functions return `none()` for zero divisors and for the smallest `i64` divided by `-1i64`. This includes both remainder functions.

```rustv playground
use std math;

fn main() -> result<unit> {
    let x = -17i64;
    let y = 5i64;
    let q = option_ok_or(math.checked_div(x, y), "division")?;
    let r = option_ok_or(math.checked_rem(x, y), "remainder")?;
    let slots = option_ok_or(math.checked_div_euclid(x, y), "division")?;
    let offset = option_ok_or(math.checked_rem_euclid(x, y), "remainder")?;
    print(f"{q} {r}");
    print(f"{slots} {offset}");
    ok(())
}
```

```text
-3 -2
-4 3
```

### `math.checked_div`

Divide two integers of the same type and return the truncated quotient if valid.

### `math.checked_rem`

Return the remainder paired with `checked_div`. A nonzero remainder has the sign of the dividend.

### `math.checked_div_euclid`

Return the integer quotient that gives a nonnegative remainder. With `int` inputs this agrees with `checked_div`.

### `math.checked_rem_euclid`

Return a remainder in the range from zero up to, but excluding, the magnitude of the divisor.

## Shift and rotate a word

Checked shifts validate the count. Shifting out a set bit is allowed. Rotations use the low six bits of the `int` count, so rotating by 65 has the same effect as rotating by one.

```rustv playground
use std math;

fn main() {
    let high = math.rotate_right(1, 1);
    let sign = option_unwrap_or(math.checked_shr(-8i64, 2), 0i64);
    let invalid = math.checked_shl(1, 64);
    print(f"{high:#x} {math.rotate_left(high, 65)}");
    print(f"{sign}");
    if invalid == none() { print("count too large"); }
}
```

```text
0x8000000000000000 1
-2
count too large
```

### `math.checked_shl`

Shift left, filling low bits with zero. A count at least as large as the input width returns `none()`.

### `math.checked_shr`

Shift right. Signed integers copy the sign bit into the vacated positions. Unsigned integers fill them with zero. A count at least as large as the input width returns `none()`.

### `math.rotate_left`

Move bits left, bringing bits that leave the high end back at the low end.

### `math.rotate_right`

Move bits right, wrapping the low bits around to the high end. Rotating left by the same amount restores the original value.

## Inspect bits

All bits of the input participate, including the sign bit for signed values. For example, `0u16` has 16 leading and 16 trailing zeros.

```rustv playground
use std math as m;

fn main() {
    let mask = 0b1011000;
    print(f"{m.count_ones(mask)} set, {m.count_zeros(mask)} clear");
    print(f"{m.leading_zeros(mask)} leading, {m.trailing_zeros(mask)} trailing");
    print(f"{m.reverse_bits(1i64)}");
}
```

```text
3 set, 61 clear
57 leading, 3 trailing
-9223372036854775808
```

### `math.count_ones`

Count the set bits and return an `int`.

### `math.count_zeros`

Count the clear bits. The two counts add up to the input width.

### `math.leading_zeros`

Count consecutive zero bits starting at the most significant end.

### `math.trailing_zeros`

Count consecutive zero bits starting at the least significant end.

### `math.reverse_bits`

Reverse the order of all input bits and preserve the input type. To reverse only the order of the bytes, use [`swap_bytes64`](#reverse-byte-order).

## Adjust a signed measurement

Keep the signed suffix on integer literals. These operations accept negative values and return options. The quotient truncates toward zero, leaving a remainder with the sign of the dividend.

```rustv playground
use std math;

fn main() -> result<unit> {
    let corrected = option_ok_or(math.add_i64(-8i64, 2i64), "overflow")?;
    let delta = option_ok_or(math.sub_i64(corrected, 1i64), "overflow")?;
    let scaled = option_ok_or(math.mul_i64(delta, 2i64), "overflow")?;
    let q = option_ok_or(math.div_i64(scaled, 3i64), "division")?;
    let r = option_ok_or(math.rem_i64(scaled, 3i64), "remainder")?;
    print(i64_text(q));                   // -4
    print(i64_text(r));                   // -2
    print(int_text(math.magnitude(r)));   // 2
    return ok(());
}
```

```text
-4
-2
2
```

### `math.add_i64`

Add two signed 64-bit integers. A sum outside the signed range yields `none()`.

### `math.sub_i64`

Subtract the signed value `b` from `a`. The result is absent on signed overflow in either direction.

### `math.mul_i64`

Multiply two signed integers, returning `none()` when the product does not fit in an `i64`.

### `math.div_i64`

Divide signed integers with truncation toward zero. Division by zero and dividing the smallest signed integer by −1 yield `none()`.

### `math.rem_i64`

Return the signed remainder after truncating division. A zero divisor and the smallest signed integer paired with −1 yield `none()`.

### `math.magnitude`

Return the absolute size of a signed integer as an unsigned `int`. Even the smallest `i64` has a representable magnitude.

## Locate the interval containing a signed timestamp

The second before the Unix epoch belongs to the minute starting at −60. Use Euclidean division to find the interval number and the offset within it.

```rustv playground
use std math;

fn main() -> result<unit> {
    let ts = -1i64;
    let minute = option_ok_or(math.div_euclid_i64(ts, 60i64), "minute")?;
    let offset = option_ok_or(math.rem_euclid_i64(ts, 60i64), "offset")?;
    let start = option_ok_or(math.floor_multiple_i64(ts, 60i64), "start")?;
    print(i64_text(minute));
    print(i64_text(offset));
    print(i64_text(start));
    return ok(());
}
```

```text
-1
59
-60
```

### `math.div_euclid_i64`

Return the signed quotient paired with a nonnegative remainder. A zero divisor or the smallest signed value divided by −1 yields `none()`.

### `math.rem_euclid_i64`

Return a remainder in the range from zero up to, but excluding, the magnitude of the divisor. A zero divisor or the smallest signed value paired with −1 yields `none()`.

### `math.floor_multiple_i64`

Find the greatest multiple of a positive step less than or equal to the input. A nonpositive step or an answer below the minimum signed value yields `none()`.

## Choose floating-point precision

Convert counts and signed offsets to the same precision before combining them. Single precision has 24 significant binary digits, double precision has 53. Converting an integer beyond that precision may round it.

```rustv playground
use std math;
use std text;

fn main() {
    let small = math.from_int(10) + math.from_i64(-2i64);
    let large = math.real(10) + math.real_i64(-2i64);
    print(text.decimal(math.widen(small)));
    print(f32_text(math.narrow(large)));
}
```

```text
8
8.0
```

### `math.real`

Convert an unsigned integer to `f64`. Counts through 2⁵³ are exact. Use this form before double-precision division.

### `math.real_i64`

Convert a signed integer to `f64`, rounding large magnitudes to a representable value.

### `math.widen`

Convert an `f32` to `f64`. Finite single-precision values are represented exactly, including any rounding already present in the input.

### `math.narrow`

Convert a double to single precision. The value can round, underflow to zero or overflow to infinity.

## Round large integers once

When the destination is single precision, convert the integer directly.
The first count below is one above the midpoint between two adjacent
`f32` values. Going through `f64` loses that one and changes the result.

```rustv playground
use std math;

fn main() {
    let just_above = 9223372586610589697;
    let offset = -4611686293305294849i64;
    if math.bits(math.from_int(just_above)) == 0x5f000001 { print("above midpoint"); }
    if math.bits(math.narrow(math.real(just_above))) == 0x5f000000 { print("rounded twice"); }
    if math.bits(math.from_i64(offset)) == 0xde800001 { print("negative offset"); }
}
```

```text
above midpoint
rounded twice
negative offset
```

### `math.from_int`

Convert an unsigned integer to `f32`. All integers through 2²⁴ are represented exactly, while larger values round to the nearest representable value. Exact ties go to the even significand.

### `math.from_i64`

Convert a signed integer to `f32`, preserving its sign. The same nearest-even rule applies as for `math.from_int`.

## Convert coordinates to whole pixels

The saturating conversions discard fractional digits toward zero and clamp to the target range. For a nonnegative double, use the checked floor conversion to reject out-of-range coordinates.

```rustv playground
use std math;

fn main() {
    print(int_text(math.saturating_int(-1.8)));   // 0
    print(i64_text(math.saturating_i64(-1.8)));   // -1
    print(int_text(math.saturating_int64(3.9f64)));
    if let some(n) = math.floor_int(4.9f64) { print(int_text(n)); }
}
```

```text
0
-1
3
4
```

### `math.saturating_int`

Convert `f32` to unsigned `int` by truncating toward zero and clamping to the range. NaN and negative inputs become zero.

### `math.saturating_i64`

Convert `f32` to `i64` by truncating toward zero. Too-large magnitudes saturate at the signed limits. NaN becomes zero.

### `math.saturating_int64`

Convert an `f64` directly to an unsigned `int`. Negative numbers and NaN become zero. Fractions truncate toward zero and positive overflow yields the largest `int`.

### `math.floor_int`

Round a finite, nonnegative `f64` down to an unsigned integer. A value below zero, at least 2⁶⁴ or nonfinite yields `none()`.

## Classify floating-point values

NaN and infinity are distinct nonfinite values. A range check can test for NaN separately when an infinite bound is valid.

```rustv playground
use std math;

fn main() {
    let missing = math.from_bits(0x7fc00001);
    let limit = math.from_bits64(0xfff0000000000000);
    print(f"{math.is_nan(missing)} {math.is_infinite(missing)}");
    print(f"{math.is_nan64(limit)} {math.is_infinite64(limit)}");
}
```

```text
true false
false true
```

### `math.is_nan`

Return true for any `f32` NaN, regardless of its sign or payload bits.

### `math.is_nan64`

Return true for any `f64` NaN.

### `math.is_infinite`

Return true for positive or negative `f32` infinity. Both signed zeros, subnormal values and NaN return false.

### `math.is_infinite64`

Return true for either sign of `f64` infinity. Use `math.finite64` to exclude both infinity and NaN.

## Round a sample and check its range

Work with finite input before comparing or rounding. At negative half values, rounding to nearest goes away from zero. Floor and ceiling move toward negative and positive infinity respectively.

```rustv playground
use std math;
use std text;

fn main() {
    let n = -2.5;
    if math.finite(n) {
        print(f32_text(math.floor(n))); // -3
        print(f32_text(math.ceil(n)));  // -2
        print(f32_text(math.round(n))); // -3
        print(text.decimal(math.round64(math.widen(n))));
        print(f32_text(math.signum(n)));
        print(f32_text(math.max(0.0, math.min(1.0, math.abs(n)))));
    }
}
```

```text
-3.0
-2.0
-3.0
-3
-1.0
1.0
```

### `math.finite`

Test whether an `f32` is a finite number. Both infinities and NaN return false.

### `math.floor`

Return the greatest integral `f32` less than or equal to the input. Negative fractions round down to a more negative number.

### `math.ceil`

Return the least integral `f32` greater than or equal to the input. For example, −2.5 becomes −2.

### `math.round`

Return the nearest integer as an `f32`, breaking exact ties away from zero.

### `math.round64`

Round an `f64` to the nearest integer in double precision, taking halfway cases away from zero.

### `math.signum`

Return 1.0 or −1.0 according to the sign bit of a non-NaN value. Signed zero retains its sign in this test. NaN produces NaN.

### `math.abs`

Return the magnitude of a single-precision number, clearing the sign bit. A negative zero becomes positive zero.

### `math.min`

Select the smaller of two `f32` values. If just one argument is NaN the other value wins. Equal values return the second argument, preserving its sign for zero.

### `math.max`

Select the larger of two `f32` values. If just one argument is NaN the other value wins. Equal values return the second argument, preserving its sign for zero.

## Convert a direction between angles and components

Trigonometric functions take radians. Build a vector at 30 degrees and recover its angle from both components. Notice the argument order of `math.atan2`. The vertical component comes first.

```rustv playground
use std math;

fn main() {
    let angle = math.radians(30.0);
    let (y, x) = math.sin_cos(angle);
    if y != math.sin(angle) || x != math.cos(angle) { return; }
    print(f32_text(math.hypot(x, y)));
    print(f32_text(math.degrees(math.atan2(y, x))));
    print(f32_text(math.tan(angle)));
    print(f32_text(math.asin(y)));
    print(f32_text(math.acos(x)));
    let wrapped = math.rem_euclid(-angle, 2.0 * math.pi());
    print(f32_text(math.degrees(wrapped)));
}
```

```text
1.0
30.000001907348633
0.5773502588272095
0.5235987901687622
0.5235987901687622
330.0000305175781
```

For an axis-aligned sprite, remember that `math.pi()` is rounded. A rotation by `math.pi() / 2.0` can leave a small horizontal component. Use `math.sin_cos` to share one reduction between the axes. For exact grid turns, rotate `(x, y)` to `(-y, x)` without converting the turn to radians.

### `math.radians`

Convert degrees to radians using single precision. A half-turn of 180 degrees is approximately π.

### `math.degrees`

Convert radians to degrees. Use this when displaying the result of an inverse trigonometric function.

### `math.pi`

Return the single-precision approximation of π. Multiply by two for a full turn in radians.

### `math.sin`

Return the sine of an angle in radians. For a unit vector measured from the positive x axis, this is its y component.

### `math.cos`

Return the cosine of an angle in radians. It gives the x component of a unit vector measured from the positive x axis.

### `math.sin_cos`

Return `(sine, cosine)` for one `f32` angle in radians. A single reduction gives both components. The results agree with calling `math.sin` and `math.cos` separately, including the sign of zero. For a nonfinite angle both components are NaN.

The single-precision functions use shorter polynomials than their double-precision counterparts. The final bit may differ from widening an angle, calling `math.sin64` or `math.cos64`, then narrowing. When saving or replaying a simulation, use the same precision and SDK version for both.

### `math.tan`

Compute the tangent of a radian angle. Values near an odd multiple of π/2 are sensitive to small rounding errors.

### `math.atan2`

Compute the signed angle of the vector `(x, y)` in radians using both signs to select a quadrant. Pass `y` first and `x` second.

### `math.asin`

Return the principal inverse sine in radians, between −π/2 and π/2. Inputs outside −1 through 1 produce NaN.

### `math.acos`

Return the principal inverse cosine between zero and π radians. Inputs outside −1 through 1 produce NaN.

### `math.hypot`

Compute the Euclidean length of the vector `(x, y)` in single precision. For components 3 and 4 the result is 5.

### `math.rem_euclid`

Compute a nonnegative floating-point remainder for finite inputs and a nonzero divisor. Use a positive period to wrap angles. Division by zero produces NaN.

## Loop a clock in either direction

Start a playhead a quarter of a second before zero. On a repeating two-second track it lands at 1.75 seconds.

```rustv playground
use std math;
use std text;

fn main() {
    let playhead = math.rem_euclid64(-0.25f64, 2.0f64);
    print(text.decimal(playhead));
}
```

```text
1.75
```

### `math.rem_euclid64`

Return the Euclidean remainder of two double-precision numbers. With a positive period, negative offsets wrap back into the cycle. Use a finite playhead and a finite nonzero period. A divisor of zero gives NaN.

## Calculate powers and logarithms

Raise two to the third power, then recover the exponent with a base-two logarithm. Use the double-precision functions when the rest of the calculation uses `f64`.

```rustv playground
use std math;
use std text;

fn main() {
    print(f32_text(math.pow(2.0, 3.0)));
    print(f32_text(math.exp(1.0)));
    let n = math.pow64(2.0f64, 3.0f64);
    print(text.decimal(math.log2_64(n))); // 3
    print(text.decimal(math.log10_64(100.0f64))); // 2
    print(text.decimal(math.ln64(n)));
    print(text.decimal(math.sqrt64(n)));
}
```

```text
8.0
2.7182817459106445
3
2
2.0794415416798357
2.8284271247461903
```

### `math.pow`

Raise a single-precision base to a single-precision exponent. A negative base with a fractional exponent can produce NaN.

### `math.exp`

Compute e raised to the supplied `f32` power. Large positive exponents can overflow to infinity. The single-precision approximation can round differently from `math.narrow(math.exp64(math.widen(x)))`.

### `math.pow64`

Raise a double-precision base to a double-precision exponent. For negative bases use integral exponents to keep the result real.

### `math.log2_64`

Return the base-two logarithm of an `f64`. Zero gives negative infinity and negative arguments give NaN.

### `math.log10_64`

Return the base-ten logarithm of a double. Positive powers of ten give the corresponding decimal exponent. Zero gives negative infinity and negative arguments give NaN.

### `math.ln64`

Compute the natural logarithm of a double. Zero produces negative infinity and negative inputs produce NaN.

### `math.sqrt64`

Compute the principal square root of an `f64`. Negative nonzero inputs give NaN. Use the built-in `sqrt()` for `f32`.

## Keep small changes in a running calculation

For tiny changes, adding one and then taking a logarithm can give zero. Pass the change directly to `math.ln_1p` or `math.ln_1p64`. The inverse operation computes the exponential minus one in a single step.

```rustv playground
use std math;
use std text;

fn main() {
    let single = 1.0e-9;
    let tiny = 1.0e-20f64;
    print(f32_text(math.ln(1.0 + single)));
    if math.exp_m1(math.ln_1p(single)) > 0.0 { print("positive"); }
    if math.exp_m1_64(math.ln_1p64(tiny)) > 0f64 { print("positive"); }
    print(f32_text(math.log2(8.0) + math.log10(100.0)));
    let a = -4f64;
    let b = -5f64;
    let peak = math.max64(a, b);
    let delta = math.abs64(a - b);
    let total = peak + math.ln_1p64(math.exp64(-delta));
    if math.min64(a, b) < total && total > peak { print("combined"); }
    print(text.decimal(math.clamp64(total, -3f64, 0f64)));
}
```

```text
0.0
positive
positive
5.0
combined
-3
```

### `math.ln`

Return the natural logarithm of an `f32`. Zero gives negative infinity and negative values give NaN.

### `math.log2`

Return the base-two logarithm of an `f32`.

### `math.log10`

Return the base-ten logarithm of an `f32`.

### `math.ln_1p`

Compute the natural logarithm of one plus the single-precision argument. Values below −1 give NaN.

### `math.ln_1p64`

Compute the natural logarithm of one plus the double-precision argument. Use it to combine logarithms without losing a small contribution.

### `math.exp_m1`

Compute the single-precision exponential minus one, retaining small changes near zero.

### `math.exp_m1_64`

Compute the double-precision exponential minus one. This reverses `math.ln_1p64` up to floating-point rounding.

### `math.exp64`

Raise e to the specified double-precision exponent. Very large exponents can produce infinity.

### `math.abs64`

Return the absolute value of a double. Negative zero becomes positive zero.

### `math.min64`

Return the smaller double. If exactly one argument is NaN, return the other argument. Equal values return the second argument, preserving its sign for zero.

### `math.max64`

Return the larger double. If exactly one argument is NaN, return the other argument. Equal values return the second argument, preserving its sign for zero.

### `math.clamp64`

Limit the first double to the inclusive range from the second argument to the third. Supply ordered bounds without NaNs. A NaN input stays NaN.

## Select the largest score deterministically

Use a strict total order when a sort or maximum search needs reproducible ties, including signed zeros. An ordinary numeric comparison still works for thresholds.

```rustv playground
use std math;

fn main() {
    let scores = [0.5, 0.75, 0.75, -0.5];
    let mut winner = 0;
    for i in 1..list_len(scores) {
        if !math.total_less(scores[i], scores[winner]) { winner = i; }
    }
    print(int_text(winner)); // 2
    if math.total_less64(-0.0f64, 0.0f64) { print("negative zero comes first"); }
}
```

```text
2
negative zero comes first
```

The `!` lets a later player win a tie. Try
`if math.total_less(scores[winner], scores[i]) { winner = i; }` to
keep the first top score. The winning index changes to `1`.

### `math.total_less`

Compare two `f32` values in IEEE total order. Negative NaNs precede negative infinity, negative zero precedes positive zero, and positive NaNs follow positive infinity. Equal bit patterns compare false.

### `math.total_less64`

Apply the same order to two `f64` values. In the browser interpreter JavaScript may normalize NaN payloads when loading a number. Use the native or WebAssembly target when their exact bit patterns matter.

## Preserve the exact bit pattern

Reinterpret the bits of a value for a binary format. The bit pattern of `1.0` is `0x3f800000`. To convert the numeric value itself, use `math.widen` or `math.narrow`.

```rustv playground
use std math;

fn main() {
    let single = math.bits(1.0);
    if math.from_bits(single) == 1.0 { print(int_text(single)); }
    let double = math.bits64(1.0f64);
    if math.from_bits64(double) == 1.0f64 { print(int_text(double)); }
    let signed = math.i64_bits(-1i64);
    print(i64_text(math.i64_from_bits(signed)));
}
```

```text
1065353216
4607182418800017408
-1
```

### `math.bits`

Read the IEEE 754 bit pattern of a single-precision value as an unsigned integer. Only the low 32 bits are used.

### `math.from_bits`

Interpret the low 32 bits of an integer as an `f32`. High bits are discarded. Every bit pattern is accepted.

### `math.bits64`

Read all 64 bits of a double as an unsigned integer, preserving sign and exponent bits.

### `math.from_bits64`

Reconstruct an `f64` from its 64-bit IEEE 754 representation. This also accepts infinity and NaN encodings.

### `math.i64_bits`

Reinterpret a signed integer’s two’s-complement bits as an unsigned `int`. The value −1 becomes 2⁶⁴−1.

### `math.i64_from_bits`

Reinterpret an unsigned integer as a signed `i64`. A set high bit yields a negative value.

## Store a value in 16 bits

Binary16 keeps ten fraction bits. Bfloat16 keeps seven and uses the same exponent range as single precision. Keep calculations in `f32` and round when storing a sample. Both formats use the low 16 bits of an `int`.

```rustv playground
use std math;

fn main() {
    let h = math.half_bits(1.5);
    let b = math.bfloat_bits(1.5);
    print(int_text(h));
    print(int_text(b));
    if math.from_half_bits(h) == math.from_bfloat_bits(b) {
        print("exact");
    }
}
```

```text
15872
16320
exact
```

### `math.half_bits`

Round an `f32` to IEEE binary16 using nearest, ties to even. Both signs of zero are preserved. The smallest positive subnormal is 2⁻²⁴. Magnitudes of 65520 and above round to infinity. NaNs become quiet NaNs.

### `math.from_half_bits`

Decode binary16 to `f32`. Every finite value is exact. High bits are ignored. NaN payloads may change in the browser.

### `math.bfloat_bits`

Round an `f32` to bfloat16 using nearest, ties to even. This can carry into the exponent. NaNs become quiet NaNs.

### `math.from_bfloat_bits`

Decode bfloat16 by placing the low 16 bits into the upper half of a single-precision word. This preserves every finite value, including subnormals and signed zero.

## Reverse byte order

Use the width of the original field. Swapping twice at that width restores the original low bits. These operations work the same way on either host byte order.

```rustv playground
use std math;
use std text;

fn main() -> result<unit> {
    print(text.radix(math.swap_bytes16(0x1234), 16, 4, true)?);
    print(text.radix(math.swap_bytes32(0x12345678), 16, 8, true)?);
    print(text.radix(math.swap_bytes64(1), 16, 16, true)?);
    return ok(());
}
```

```text
3412
78563412
0100000000000000
```

### `math.swap_bytes16`

Reverse the two bytes of the low 16 bits, returning an unsigned value with all higher bits clear.

### `math.swap_bytes32`

Reverse the four bytes of the low 32 bits. The upper half of the input is discarded.

### `math.swap_bytes64`

Reverse all eight bytes of an `int` or `i64`, preserving its type. The least significant byte becomes the most significant byte.

## Place a point on a circle with double precision

Round only once, when you need a pixel. Turn a point by 30 degrees, recover its bearing and radius, then find the neighboring columns around its x coordinate.

```rustv playground
use std math;

fn main() {
    let turn = math.radians64(30.0f64);
    let (sine, cosine) = math.sin_cos64(turn);
    if sine != math.sin64(turn) || cosine != math.cos64(turn) { return; }
    let x = 10.0f64 * cosine;
    let y = 10.0f64 * sine;
    let bearing = math.atan2_64(y, x);
    let from_sine = math.asin64(y / 10f64);
    let from_cosine = math.acos64(x / 10f64);
    if math.abs64(from_sine - from_cosine) < 0.000001f64 &&
       math.finite64(bearing) && bearing <= math.pi64() {
        print(i64_text(math.trunc_i64(math.round64(math.degrees64(bearing)))));
        print(i64_text(math.trunc_i64(math.round64(math.hypot64(x, y)))));
        print(i64_text(math.trunc_i64(math.floor64(x))));
        print(i64_text(math.trunc_i64(math.ceil64(x))));
    }
}
```

```text
30
10
8
9
```

### `math.pi64`

Return the closest `f64` to π. One revolution spans `2.0f64 * math.pi64()` radians.

### `math.radians64`

Convert an angle in degrees to radians for the trigonometric functions.

### `math.degrees64`

Convert radians to degrees without normalizing the number of revolutions.

### `math.sin64`

Compute the sine of an angle in radians. On a unit circle this gives the vertical component.

### `math.cos64`

Compute the cosine of an angle in radians. On a unit circle this gives the horizontal component.

### `math.sin_cos64`

Return `(sine, cosine)` for one `f64` angle in radians. Both components use the same reduced angle. The first preserves the sign of zero and the second equals one at either zero. Infinite and NaN inputs yield two NaNs.

### `math.asin64`

Return the inverse sine in radians from −π/2 to π/2. Values outside −1 to 1 produce NaN.

### `math.acos64`

Return the inverse cosine in radians from zero to π. Values outside −1 to 1 produce NaN.

### `math.atan2_64`

Find the signed angle from the positive x axis in radians. Pass y first, then x. The signs distinguish all four quadrants.

### `math.hypot64`

Compute the length of a two-dimensional vector while avoiding needless overflow or underflow in the sum of squares.

### `math.finite64`

Test whether a double-precision number is finite. Both infinities and NaN give false.

### `math.floor64`

Round a finite value down to an integral `f64`. For example, −1.2 becomes −2.

### `math.ceil64`

Round a finite value up to an integral `f64`. For example, −1.2 becomes −1.

### `math.trunc_i64`

Drop the fractional part toward zero and return a signed integer. Out-of-range values saturate at the nearest signed limit. NaN becomes zero.

## Recover a latitude from a map projection

Take a latitude of 45 degrees through the same calculation used in [a map tile](geo.md#locate-the-containing-tile). The first two lines convert latitude to a vertical Mercator coordinate. The inverse uses the hyperbolic sine and recovers the angle in radians. Keep the calculation in double precision until the final rounded answer.

```rustv playground
use std math;

fn main() {
    let angle = math.radians64(45f64);
    let y = math.ln64(math.tan64(angle) + 1f64 / math.cos64(angle));
    let latitude = math.degrees64(math.atan2_64(math.sinh64(y), 1f64));
    print(i64_text(math.trunc_i64(math.round64(latitude))));
}
```

```text
45
```

### `math.tan64`

Compute the tangent of an angle in radians with binary64 precision.

### `math.sinh64`

Compute the hyperbolic sine. The [geographic module](geo.md) uses this
function when converting Web Mercator rows back into latitude.

## Separate whole units from a measurement

A kettle holds 2.75 liters. An exact conversion fails because the measurement includes a fraction. The second conversion counts the full one-liter bottles you can fill.

```rustv playground
use std math;

fn main() -> result<unit> {
    let liters = 2.75f64;
    if math.integer(liters) == none() { print("fractional"); }
    let bottles = option_ok_or(math.truncate_u64(liters), "invalid volume")?;
    print(int_text(bottles));
    print(option_ok_or(math.fixed64(liters, 3), "invalid precision")?);
    return ok(());
}
```

```text
fractional
2
2.750
```

### `math.integer`

Convert an integral, nonnegative double below 2⁶⁴ to an unsigned integer. A fraction, negative number, infinity or NaN gives `none()`. To round first, use `math.integer(math.round64(x))`.

### `math.truncate_u64`

Discard the fractional part of a finite double after checking that the original lies in the range from zero up to, but excluding, 2⁶⁴. Even a small negative fraction gives `none()`.

### `math.fixed64`

Format a finite double with 0 through 18 decimal places. Halfway values round to even, so `math.fixed64(1.25f64, 1)` returns `some("1.2")`. Invalid precision and nonfinite values give `none()`. For detailed errors and up to 20 places, use [`text.fixed`](text.md#control-decimal-precision).
