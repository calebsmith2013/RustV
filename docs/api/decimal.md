# Calculate exact amounts

Use `std decimal` for values from a `DECIMAL` or `NUMERIC` column, a form entry or a CSV field. Keep input and output as text or signed minor units throughout. A `decimal.Value` stores a sign, an integer coefficient with up to 38 digits and a scale from 0 through 38. The scale counts digits to the right of the point, including any final zeros.

## Store and compare amounts

A price of `2.50` has coefficient 250 and scale 2. Comparing it numerically with `2.5` ignores the extra zero. Comparing the records with `==` also checks the scale. Agree on currency and units before combining values.

```rustv playground
use std decimal as d;

fn main() -> result<unit> {
    let price = d.fit(d.parse("+002.50")?, 8, 2)?;
    let cents = d.units(price,2,d.Rounding::Exact)?;
    let short = d.parse("2.5")?;
    let restored = d.from_units(cents,d.scale(price))?;
    if d.is_zero(restored) { return err("expected a price"); }
    print(d.format(restored));
    print(f"{cents} minor units");
    print(f"{d.compare(short,price) == 0i64}");
    print(f"{short == price}");
    ok(())
}
```

```text
2.50
250 minor units
true
false
```

### `decimal.parse`

Read 1 through 256 ASCII bytes. An optional `+` or `-` precedes one or more digits. An optional point must have digits on both sides. Whitespace, grouping separators and exponents produce errors. Initial zeros consume input bytes but no coefficient digits. `-0.00` becomes `0.00`.

### `decimal.fit`

Fit a value to a fixed decimal precision and scale without rounding. Precision must be 1 through 38 and scale at most precision. Extra zeros may be added or removed. Losing a nonzero digit or exceeding the total digits after rescaling returns an error.

### `decimal.format`

Return the stored decimal as text with a period, no exponent and exactly the stored number of fractional digits. Omit the point when the scale is zero.

### `decimal.scale`

Return the stored number of fractional digits.

### `decimal.compare`

Return `-1i64`, `0i64` or `1i64` when the left number is smaller, equal or larger. Alignment uses wide temporary values, even if an aligned operand would overflow on its own.

### `decimal.is_zero`

Check for zero at any scale.

### `decimal.from_units`

Interpret a signed `i64` count at the requested scale. For example, `from_units(-15i64,2)` gives `-0.15`. Reject a scale above 38.

### `decimal.units`

Rescale and return the signed coefficient as an `i64`. The selected rule decides how to handle smaller fractions. Reject a count outside the signed range.

## Total an invoice

The [CSV invoice example](../../examples/invoice.rv) reads prices and quantities by column name. Choose the point at which to round according to your application. This invoice computes the tax once on the subtotal. Rounding each item separately can change the final amount.

```rustv playground
use std decimal as d;

fn main() -> result<unit> {
    let line = d.multiply(d.parse("19.95")?,d.parse("3")?)?;
    let tax = d.multiply_to(line,d.parse("0.0825")?,2,d.Rounding::HalfEven)?;
    let due = d.add(line,tax)?;
    let paid = d.from_units(7000i64,2)?;
    print(f"Tax {d.format(tax)}");
    print(f"Due {d.format(due)}");
    print(f"Change {d.format(d.subtract(paid,due)?)}");
    let refund = d.negate(due);
    print(f"Refund {d.format(d.absolute(refund))}");
    print(f"Balance {d.format(d.sum([line,tax,refund])?)}");
    ok(())
}
```

```text
Tax 4.94
Due 64.79
Change 5.21
Refund 64.79
Balance 0.00
```

### `decimal.add`

Add exactly at the finer input scale. An output coefficient wider than 38 digits is an error, even if the final digits are zeros.

### `decimal.subtract`

Subtract the right operand from the left exactly at the finer scale. A negative result preserves that scale.

### `decimal.sum`

Accumulate exactly at the finest input scale. Only the final coefficient has to fit. For instance, a large debit and matching credit may cancel. An empty list produces zero at scale zero.

### `decimal.absolute`

Return the magnitude with the same scale.

### `decimal.negate`

Change the sign while keeping the scale. Zero stays unsigned.

### `decimal.multiply`

Multiply exactly with the sum of the input scales. Return an error if either the coefficient or the scale exceeds its limit. Use `multiply_to` when a wide intermediate product should be rounded before checking those limits.

### `decimal.multiply_to`

Multiply with the full precision of both inputs. Round once to the requested scale, then check that the coefficient fits. With `Exact`, removing final zeros is allowed.

## Choose a rounding rule

Use `Exact` at boundaries where losing a fraction would be an error. For other rules, decide how to handle signs and ties. This table rounds to zero fractional places.

| `decimal.Rounding` | `2.5` | `-2.5` | `3.5` | `-2.1` |
| --- | --- | --- | --- | --- |
| `Exact` | error | error | error | error |
| `TowardZero` | 2 | -2 | 3 | -2 |
| `AwayFromZero` | 3 | -3 | 4 | -3 |
| `Floor` | 2 | -3 | 3 | -3 |
| `Ceiling` | 3 | -2 | 4 | -2 |
| `HalfEven` | 2 | -2 | 4 | -2 |
| `HalfUp` | 3 | -3 | 4 | -2 |
| `HalfDown` | 2 | -2 | 3 | -2 |

```rustv playground
use std decimal as d;

fn main() -> result<unit> {
    let total = d.parse("-1.25")?;
    let two = d.parse("2")?;
    let half = d.divide(total,two,3,d.Rounding::Exact)?;
    print(d.format(half));
    print(d.format(d.rescale(half,2,d.Rounding::HalfEven)?));
    print(d.format(d.rescale(half,2,d.Rounding::HalfUp)?));
    let dime = d.parse("0.10")?;
    print(d.format(d.remainder(total,dime)?));
    ok(())
}
```

```text
-0.625
-0.62
-0.63
-0.05
```

### `decimal.rescale`

Extend an amount with zeros or reduce it to the requested scale. The three `Half` rules select the nearer value. On a tie choose an even last digit, move away from zero or move toward zero, respectively. Reject a scale above 38 or a result wider than 38 digits.

### `decimal.divide`

Divide using the full remainder to round directly at the requested scale. Zero divisors, out-of-range results and inexact quotients under `Exact` produce errors.

### `decimal.remainder`

Return what remains after truncating the quotient toward zero. The remainder keeps the finer input scale and follows the dividend's sign unless it is zero. A zero divisor produces an error.

## Split a payment

Rounding every share independently can add or lose a cent. Allocate in minor units at the scale you intend to pay. In this example the last two recipients have the largest discarded fractions.

```rustv playground
use std decimal as d;

fn main() -> result<unit> {
    let amount = d.parse("12.79")?;
    let shares = d.allocate(amount,[2,1,1])?;
    for item in shares { print(d.format(item)); }
    print(f"Total {d.format(d.sum(shares)?)}");
    ok(())
}
```

```text
6.39
3.20
3.20
Total 12.79
```

### `decimal.allocate`

Split by 1 through 4096 unsigned integer weights. At least one must be positive. Compute whole minor units on the magnitude first. Give the remaining units to the largest fractional remainders in descending order, breaking ties by earlier input position. Restore the sign on each share. Allocating a refund with the same weights therefore reverses each original share. Zero weights receive zero.
