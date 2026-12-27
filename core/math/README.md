# math

Calculate with integers and floats. Import with `use std math;`.

[API guide](../../docs/api/math.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Check sizes before allocating | `math.checked_mul`, `math.checked_add`, `math.checked_sub` |
| Calculate a percentage with large totals | `math.mul_div`, `math.mul_high` |
| Measure the diagonal of a pixel grid | `math.isqrt`, `math.hypot_int` |
| Wrap a 64-bit counter | `math.wrapping_sub`, `math.wrapping_add`, `math.wrapping_mul` |
| Choose an overflow policy | `math.saturating_add`, `math.saturating_sub`, `math.saturating_mul` |
| Divide negative values | `math.checked_div`, `math.checked_rem`, `math.checked_div_euclid` |
| Shift and rotate a word | `math.checked_shl`, `math.checked_shr`, `math.rotate_left` |
| Inspect bits | `math.count_ones`, `math.count_zeros`, `math.leading_zeros` |
| Adjust a signed measurement | `math.add_i64`, `math.sub_i64`, `math.mul_i64` |
| Locate the interval containing a signed timestamp | `math.div_euclid_i64`, `math.rem_euclid_i64`, `math.floor_multiple_i64` |
| Choose floating-point precision | `math.from_int`, `math.from_i64`, `math.real` |
| Convert coordinates to whole pixels | `math.saturating_int`, `math.saturating_i64`, `math.saturating_int64` |
| Classify floating-point values | `math.is_nan`, `math.is_nan64`, `math.is_infinite` |
| Round a sample and check its range | `math.finite`, `math.floor`, `math.ceil` |
| Convert a direction between angles and components | `math.radians`, `math.sin_cos`, `math.degrees`, `math.pi` |
| Loop a clock in either direction | `math.rem_euclid64` |
| Calculate powers and logarithms | `math.pow`, `math.exp`, `math.pow64` |
| Keep small changes in a running calculation | `math.ln`, `math.log2`, `math.log10` |
| Select the largest score deterministically | `math.total_less`, `math.total_less64` |
| Preserve the exact bit pattern | `math.bits`, `math.from_bits`, `math.bits64` |
| Store a value in 16 bits | `math.half_bits`, `math.from_half_bits`, `math.bfloat_bits` |
| Reverse byte order | `math.swap_bytes16`, `math.swap_bytes32`, `math.swap_bytes64` |
| Place a point on a circle with double precision | `math.pi64`, `math.radians64`, `math.sin_cos64`, `math.degrees64` |
| Recover a latitude from a map projection | `math.tan64`, `math.sinh64` |
| Separate whole units from a measurement | `math.integer`, `math.truncate_u64`, `math.fixed64` |

## Source files

[`math.rv`](math.rv) [`angles.rv`](angles.rv) [`elementary.rv`](elementary.rv)

The [coefficient notice](LICENSE.math.txt) accompanies the single-precision approximations.

The [SDK adapter](../../stdlib/modules/math/bounds.rv) links the implementation to the native runtime.

## Tests

[`stdlib.math`](../../tests/contracts/stdlib/math.rv) · [`stdlib.math_f32`](../../tests/contracts/stdlib/math_f32.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.math stdlib.math_f32 --stage 2
```
