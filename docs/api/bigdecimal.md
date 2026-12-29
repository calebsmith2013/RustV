# Calculate with exact decimal numbers

Import `use std bigdecimal;` for prices, quantities, measurements and other values that are written in decimal and must add up exactly. A [`bigdecimal.Decimal`](../api-types.md#bigdecimaldecimal) holds any number of digits and a count of decimal places, so `12.30` and `12.3` are the same number written with different places. Addition, subtraction and multiplication never round. Division and rounding always take the number of places and a [`bigdecimal.Rounding`](../api-types.md#bigdecimalrounding) mode, so every rounding is explicit. No value passes through binary floating point. The [module is written in RustV](../../core/bigdecimal/bigdecimal.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly. The examples import it as `dec`.

## Add exact amounts

`parse` reads text such as `-12.30`, `.5` or `1.2e-3`. It accepts an optional sign, digits with an optional point and an optional exponent, and rejects spaces, separators, `NaN` and infinity. Exponents are expanded, so `1.2e3` becomes `1200`. A number can have up to 20,000 digits on each side of the point. `add` and `sub` keep the larger number of places, and `mul` adds the places of its operands. `compare` returns `-1`, `0` or `1` by value. `==` also compares the places, as Java's `BigDecimal.equals` does, so `1.50` and `1.5` compare equal but are not `==`.

```rustv
use std bigdecimal as dec;

fn main() -> result<unit> {
    print(f"{0.1f64 + 0.2f64}");
    print(dec.to_text(dec.add(dec.parse("0.1")?, dec.parse("0.2")?)));
    // Price × quantity for each invoice line keeps every digit.
    let lines = [("19.99", "3"), ("4.75", "2.5"), ("0.10", "12")];
    let mut amounts = list<dec.Decimal>();
    for (price, quantity) in lines {
        let amount = dec.mul(dec.parse(price)?, dec.parse(quantity)?);
        print(f"{price} × {quantity} = {dec.to_text(amount)}");
        push(amounts, amount);
    }
    let total = dec.sum(amounts);
    print(f"total {dec.to_text(total)} with {dec.places(total)} places");
    let paid = dec.parse("80")?;
    print(f"change {dec.to_text(dec.sub(paid, total))}");
    print(f"{dec.compare(total, paid)} {dec.compare(dec.parse("1.50")?, dec.parse("1.5")?)} {dec.to_text(dec.zero())}");
    ok(())
}
```

```text
0.30000000000000004
0.3
19.99 × 3 = 59.97
4.75 × 2.5 = 11.875
0.10 × 12 = 1.20
total 73.045 with 3 places
change 6.955
-1 0 0
```

### `bigdecimal.parse`

Read a decimal number from text. Invalid spellings, numbers with more than 20,000 digits on either side of the point and exponents above 80,000 return an error.

### `bigdecimal.to_text`

Write a number in positional notation with exactly its number of places. Zero has no sign.

### `bigdecimal.add`

Add two numbers exactly. The result has the larger number of places.

### `bigdecimal.sub`

Subtract the second number from the first exactly. The result has the larger number of places.

### `bigdecimal.mul`

Multiply two numbers exactly. The places of the result are the sum of the places of the operands.

### `bigdecimal.sum`

Add a list of numbers exactly. An empty list gives zero.

### `bigdecimal.compare`

Compare two numbers by value and return `-1`, `0` or `1`. Numbers that differ only in trailing zeros compare equal.

### `bigdecimal.places`

Return the number of digits after the point.

### `bigdecimal.zero`

Return zero with no places.

## Round and divide

`round` gives a number exactly the requested places. It adds zeros when the number has fewer places. The modes match Python's `decimal` and Java's `RoundingMode`: `HalfEven` rounds ties to an even last digit, which is also called banker's rounding. `HalfUp` and `HalfDown` round ties away from and toward zero. `Up` and `Down` round every discarded digit away from and toward zero, and `Ceiling` and `Floor` round toward positive and negative infinity. `divide` rounds the exact quotient once, at the requested places. `power` raises a number to a whole power exactly.

```rustv
use std bigdecimal as dec;

fn main() -> result<unit> {
    let tax = dec.mul(dec.parse("19.99")?, dec.parse("0.0825")?);
    print(f"{dec.to_text(tax)} rounds to {dec.to_text(dec.round(tax, 2, dec.Rounding::HalfUp))}");
    for x in ["2.5", "-2.5", "2.45"] {
        let v = dec.parse(x)?;
        let even = dec.to_text(dec.round(v, 0, dec.Rounding::HalfEven));
        let up = dec.to_text(dec.round(v, 0, dec.Rounding::HalfUp));
        let floor = dec.to_text(dec.round(v, 1, dec.Rounding::Floor));
        print(f"{x}: half even {even}, half up {up}, floor to 0.1 {floor}");
    }
    let third = dec.divide(dec.parse("100")?, dec.parse("3")?, 4, dec.Rounding::HalfEven)?;
    print(dec.to_text(third));
    // Five years at 3.5% interest, compounded yearly.
    let growth = dec.power(dec.parse("1.035")?, 5);
    print(f"{dec.to_text(growth)} → {dec.to_text(dec.round(dec.mul(dec.parse("2500.00")?, growth), 2, dec.Rounding::HalfEven))}");
    print(dec.to_text(dec.trim(dec.parse("12.5000")?)));
    if let err(problem) = dec.divide(third, dec.parse("0.00")?, 2, dec.Rounding::HalfEven) { print(problem); }
    ok(())
}
```

```text
1.649175 rounds to 1.65
2.5: half even 2, half up 3, floor to 0.1 2.5
-2.5: half even -2, half up -3, floor to 0.1 -2.5
2.45: half even 2, half up 2, floor to 0.1 2.4
33.3333
1.187686305646875 → 2969.22
12.5
division by zero
```

### `bigdecimal.round`

Round to the given number of places with a rounding mode, or add zeros to reach it.

### `bigdecimal.divide`

Divide the first number by the second and round the exact quotient to the given places with a rounding mode. A zero divisor returns an error.

### `bigdecimal.power`

Raise a number to a whole power exactly. The result has the number's places times the exponent. A zero exponent gives `1`.

### `bigdecimal.trim`

Remove trailing zeros after the point. Digits before the point stay, so `100` keeps its zeros.

## Split an amount

`allocate` divides a total in proportion to whole-number weights. Every part has the total's places and the parts add up to the total exactly. Each part first gets its share rounded toward zero. The leftover units then go to the parts with the largest remainders, and to earlier parts on ties. `negate` changes the sign.

```rustv
use std bigdecimal as dec;

fn main() -> result<unit> {
    let bill = dec.parse("100.00")?;
    let even = dec.allocate(bill, [1, 1, 1])?;
    print(text_join([for part in even { dec.to_text(part) }], " + "));
    // A refund goes back in the ratio of the original payments.
    let refund = dec.negate(dec.parse("10.01")?);
    let parts = dec.allocate(refund, [50, 30, 20])?;
    print(text_join([for part in parts { dec.to_text(part) }], " + "));
    print(dec.to_text(dec.sum(parts)));
    if let err(problem) = dec.allocate(bill, [0, 0]) { print(problem); }
    ok(())
}
```

```text
33.34 + 33.33 + 33.33
-5.01 + -3.00 + -2.00
-10.01
expected at least one positive weight
```

### `bigdecimal.allocate`

Split a total into parts proportional to the weights. An empty list or weights that are all zero return an error.

### `bigdecimal.negate`

Change the sign of a number. Zero stays unsigned.

## Store whole units

Databases and payment interfaces often store money as a whole number of cents. `units` converts a number to an `i64` count of a given place, and `from_units` converts back. `units` returns an error if the number has more places than requested or if the count does not fit in an `i64`, so no digit is lost silently.

```rustv
use std bigdecimal as dec;

fn main() -> result<unit> {
    // A database column stores cents as a 64-bit integer.
    let price = dec.parse("19.99")?;
    let cents = dec.units(price, 2)?;
    print(f"{cents} cents");
    print(dec.to_text(dec.from_units(cents * 3i64, 2)));
    print(dec.to_text(dec.from_units(-5i64, 3)));
    print(dec.to_text(dec.abs(dec.from_int(-42i64))));
    if let err(problem) = dec.units(dec.parse("19.999")?, 2) { print(problem); }
    if let err(problem) = dec.units(dec.parse("92233720368547758.08")?, 2) { print(problem); }
    ok(())
}
```

```text
1999 cents
59.97
-0.005
42
19.999 has more than 2 decimal places
92233720368547758.08 is out of range for i64
```

### `bigdecimal.units`

Convert a number to an `i64` count of units with the given places. Extra nonzero places or a count outside the `i64` range return an error.

### `bigdecimal.from_units`

Create a number from a count of units with the given places, such as cents with 2 places.

### `bigdecimal.from_int`

Create a whole number from an `i64`.

### `bigdecimal.abs`

Remove the sign of a number.

## Format and convert numbers

`grouped` writes thousands separators and a chosen decimal point for display. `exact_f64` gives the exact value of a double. It is `none()` for NaN and infinity. `to_f64` returns the double nearest to a number, rounding halfway cases to even.

```rustv
use std bigdecimal as dec;

fn main() -> result<unit> {
    let budget = dec.parse("-1234567.891")?;
    print(dec.grouped(budget, ",", "."));
    print(dec.grouped(budget, ".", ","));
    print(f"sign {dec.sign(budget)}");
    // The double nearest 0.1 is slightly larger than one tenth.
    let some(stored) = dec.exact_f64(0.1f64) else { return err("not finite"); };
    print(dec.to_text(stored));
    print(f"{dec.compare(stored, dec.parse("0.1")?)} {dec.to_f64(dec.parse("0.1")?) == 0.1f64}");
    print(f"{dec.to_f64(dec.parse("2.5e-3")?)}");
    ok(())
}
```

```text
-1,234,567.891
-1.234.567,891
sign -1
0.1000000000000000055511151231257827021181583404541015625
1 true
0.0025
```

### `bigdecimal.grouped`

Write a number with a separator between groups of three integer digits and the given text as the decimal point.

### `bigdecimal.sign`

Return `-1`, `0` or `1`.

### `bigdecimal.exact_f64`

Return the exact decimal value of a finite double, with up to 1,074 places. NaN and infinity give `none()`, and negative zero gives zero.

### `bigdecimal.to_f64`

Return the nearest double, rounding halfway cases to even. Values that round beyond the largest finite double give infinity with their sign, and values too small for a double give zero with their sign.
