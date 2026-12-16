# Calculate with complex numbers and polynomials

Use `std numeric` for double-precision complex arithmetic, real polynomials and numerical integration. The same RustV code runs in native programs, embedded modules and compiled web programs. See [math](math.md) for scalar operations and [matrix](matrix.md) for linear systems.

## Calculate with complex numbers

Use rectangular coordinates when adding numbers and polar coordinates when you have a radius and an angle. All angles are in radians. For approximate calculations, compare the magnitude of the difference to a tolerance.

```rustv
use std numeric as n;
use std math;

fn main() -> result<unit> {
    let z = n.Complex(3f64, 4f64);
    let one = n.Complex(1f64, 0f64);
    let root = n.complex_sqrt(z);
    let back = n.polar(n.magnitude(z), n.phase(z));
    if n.magnitude(n.complex_sub(back, z)) > 1e-12f64 { return err("polar"); }
    let both = n.complex_add(z, n.conjugate(z));
    let product = n.complex_mul(z, both);
    let q = option_ok_or(n.complex_div(product, z), "division")?;
    if n.magnitude(n.complex_sub(q, both)) > 1e-12f64 { return err("quotient"); }
    let half_turn = n.complex_exp(n.Complex(0f64, math.pi64()));
    if n.magnitude(n.complex_add(half_turn, one)) > 1e-12f64 ||
        n.complex_pow(root, 2) != z { return err("powers"); }
    print(int_text(math.saturating_int64(n.magnitude(z))));
    print(f"{math.trunc_i64(root.real)} {math.trunc_i64(root.imag)}");
    ok(())
}
```

```text
5
2 1
```

### `numeric.Complex`

Construct a [complex value](../api-types.md#numericcomplex) from the real and imaginary components. Write `Complex(0f64, 1f64)` for the imaginary unit with the appropriate module prefix.

### `numeric.polar`

Construct a value with real part `radius * cos(angle)` and imaginary part `radius * sin(angle)`.

### `numeric.conjugate`

Keep the real component and negate the imaginary component.

### `numeric.magnitude`

Measure the distance from zero using a scaled hypotenuse calculation.

### `numeric.phase`

Get the angle from the positive real axis in the range from negative pi to pi, using the signs of both components.

### `numeric.complex_add`

Add the two real parts and the two imaginary parts.

### `numeric.complex_sub`

Subtract the second argument from the first, component by component.

### `numeric.complex_mul`

Multiply two complex numbers using the square of the imaginary unit equal to negative one. Components follow ordinary floating-point overflow rules.

### `numeric.complex_div`

Divide by the second argument. Scaling the divisor before squaring handles large and tiny finite inputs. A zero or nonfinite divisor or a nonfinite result gives `none()`.

### `numeric.complex_pow`

Raise a value to a nonnegative integer power using repeated squaring. Exponent zero returns one, including at the origin.

### `numeric.complex_exp`

Compute the exponential. The real component determines the scale and the imaginary component determines the angle.

### `numeric.complex_sqrt`

Return the principal square root of a finite input. The real component is nonnegative. The sign of the imaginary part selects the side of the negative real axis, including signed zero.

## Work with polynomials

Coefficients start with the constant term. For example, `[-6f64, 1f64, 1f64]` represents the polynomial x² + x − 6. Use the quadratic roots to check the factors. Keep the full precision of each coefficient until you format your result.

```rustv
use std numeric as n;
use std math;

fn main() -> result<unit> {
    let a = n.polynomial([-2f64, 1f64]);
    let b = n.Polynomial([3f64, 1f64]);
    let p = n.poly_mul(a, b);
    let (q, r) = option_ok_or(n.poly_divide(p, b), "division")?;
    if q != a || n.degree(r) != none() || n.poly_sub(n.poly_add(a, b), a) != b {
        return err("factors");
    }
    let (root, _) = option_ok_or(n.quadratic(1f64, 1f64, -6f64), "roots")?;
    if n.magnitude(n.evaluate_complex(p, root)) > 1e-12f64 { return err("root"); }
    let line = n.derivative(p);
    let rebuilt = n.antiderivative(line, -6f64);
    print(i64_text(math.trunc_i64(n.evaluate(rebuilt, 2f64))));
    print(i64_text(math.trunc_i64(n.evaluate(line, 2f64))));
    print(i64_text(math.trunc_i64(n.area(n.polynomial([0f64, 2f64]), 0f64, 1f64))));
    ok(())
}
```

```text
0
5
1
```

### `numeric.polynomial`

Build a [polynomial](../api-types.md#numericpolynomial) from coefficients in ascending powers of x. Trailing exact zeros are removed. The zero polynomial has an empty coefficient list.

### `numeric.Polynomial`

Wrap a coefficient list unchanged. Use `polynomial` for canonical storage and structural equality.

### `numeric.degree`

Return the highest power with a nonzero coefficient. The zero polynomial has no degree and returns `none()`.

### `numeric.evaluate`

Evaluate a polynomial at a real point in a single pass using Horner's rule.

### `numeric.evaluate_complex`

Evaluate a polynomial with real coefficients at a complex point. For real roots the result has a zero imaginary component apart from rounding.

### `numeric.poly_add`

Add coefficients of matching powers. Missing coefficients count as zero.

### `numeric.poly_sub`

Subtract the second polynomial from the first. Trailing exact zeros disappear.

### `numeric.poly_mul`

Convolve the two coefficient lists. Multiplication by the zero polynomial returns the zero polynomial.

### `numeric.poly_divide`

Return the quotient and remainder of polynomial long division. For a nonzero divisor, the remainder is zero or has degree below the divisor's degree. A zero divisor, nonfinite input or overflow gives `none()`. With fractional coefficients expect floating-point rounding.

### `numeric.derivative`

Differentiate term by term. The derivative of a constant is the zero polynomial.

### `numeric.antiderivative`

Integrate term by term, using the second argument as the new constant term.

### `numeric.area`

Compute the signed definite integral using an antiderivative. Exchanging the endpoints negates the result.

### `numeric.quadratic`

Solve a·x² + b·x + c = 0. Pass **a, b, c** in that order. The result contains both roots, with a repeated root appearing twice. Power-of-two scaling avoids overflow from squaring large coefficients. When the discriminant is close to zero, the calculation accounts for rounding in both products. The roots can still be sensitive to small changes in the input coefficients.

For distinct real roots the calculation finds the larger magnitude first and recovers the smaller using their product. For a conjugate pair the positive imaginary component comes first. The function returns `none()` for a zero leading coefficient, nonfinite input or nonfinite roots.

## Integrate a function

Give the fixed rules a panel count or give the adaptive rule an absolute tolerance and an evaluation limit. All three accept named functions and inline callbacks. The signed integral reverses with the endpoints. Equal finite endpoints give zero without sampling.

```rustv
use std numeric as n;
use std math;

fn main() -> result<unit> {
    let line = n.trapezoid(|x| 2f64 * x, 0f64, 2f64, 8)?;
    let cubic = n.simpson(|x| x * x * x, 0f64, 2f64, 8)?;
    let mut count = 0;
    let estimate = n.adaptive(|x| {
        count += 1;
        math.sin64(x)
    }, 0f64, math.pi64(), 1e-9f64, 4096)?;
    let saved = n.Integral(estimate.value, estimate.error, estimate.evaluations);
    if count != saved.evaluations { return err("sampling"); }
    for value in [line, cubic, saved.value] {
        print(option_ok_or(math.fixed64(value, 3), "format")?);
    }
    ok(())
}
```

```text
4.000
4.000
2.000
```

### `numeric.trapezoid`

Apply the composite trapezoidal rule with a positive number of panels. Each endpoint has half weight. Fixed rules take one more sample than the panel count in order from the first bound to the second.

### `numeric.simpson`

Apply the composite Simpson rule with a positive even panel count. In exact arithmetic this rule integrates cubic polynomials exactly. Both fixed rules use compensated summation. A nonfinite sample, invalid interval, unusable step or overflow returns an error.

### `numeric.adaptive`

Refine an interval using the difference between two Simpson estimates. Each subdivision reuses its parent's samples. A nonempty interval needs at least five evaluations. A nonpositive or nonfinite tolerance, exhausted limit, nonfinite sample, unrepresentable step or overflow returns an error.

The estimate assumes the samples describe the function well. A narrow peak or rapid oscillation may lie between samples. Split the interval at known discontinuities or sharp features and check convergence with a tighter tolerance.

### `numeric.Integral`

Construct an [integration result](../api-types.md#numericintegral) from the signed value, estimated absolute error and evaluation count. Use `adaptive` to compute these fields.
