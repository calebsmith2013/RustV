# SPDX-License-Identifier: GPL-3.0-only
"""Compare std bigdecimal with Python's decimal and fractions modules.

Addition, subtraction, multiplication, powers, comparisons, grouping and
float conversion use decimal with a context large enough that no result is
rounded, and quantize for rounding. Division and allocation are computed
exactly with fractions and rounded by a separate helper that is itself
checked against quantize. Python writes negative zero; RustV zero has no
sign, so the expected text drops the sign of a zero result.
"""
from decimal import (Decimal, Context, Inexact, ROUND_HALF_EVEN, ROUND_HALF_UP, ROUND_HALF_DOWN, ROUND_UP,
                     ROUND_DOWN, ROUND_CEILING, ROUND_FLOOR, MAX_EMAX, MIN_EMIN)
from fractions import Fraction
from pathlib import Path
import functools
import random
import re
import struct
import subprocess
import tempfile

from module_examples import STAGES, SUFFIX

CLIENT = r'''
use std bigdecimal as dec;
use std io;
use std math;

fn mode(text name) -> result<dec.Rounding> {
    if name == "half_even" { return ok(dec.Rounding::HalfEven); }
    if name == "half_up" { return ok(dec.Rounding::HalfUp); }
    if name == "half_down" { return ok(dec.Rounding::HalfDown); }
    if name == "up" { return ok(dec.Rounding::Up); }
    if name == "down" { return ok(dec.Rounding::Down); }
    if name == "ceiling" { return ok(dec.Rounding::Ceiling); }
    if name == "floor" { return ok(dec.Rounding::Floor); }
    err(f"unknown mode {name}")
}

fn row(text line) -> result<text> {
    let f = text_split(line, "|");
    let op = f[0];
    if op == "parse" { return ok(dec.to_text(dec.parse(f[1])?)); }
    if op == "f64" {
        return match dec.exact_f64(math.from_bits64(parse_int(f[1])?)) { some(x) { ok(dec.to_text(x)) } none() { ok("none") } };
    }
    if op == "from_units" { return ok(dec.to_text(dec.from_units(parse_i64(f[1])?, parse_int(f[2])?))); }
    if op == "sum" { return ok(dec.to_text(dec.sum([for x in text_split(f[1], ",") { dec.parse(x)? }]))); }
    let a = dec.parse(f[1])?;
    if op == "tof" { return ok(f"{math.bits64(dec.to_f64(a))}"); }
    if op == "grp" { return ok(dec.grouped(a, ",", ".")); }
    if op == "trim" { return ok(dec.to_text(dec.trim(a))); }
    if op == "pow" { return ok(dec.to_text(dec.power(a, parse_int(f[2])?))); }
    if op == "rnd" { return ok(dec.to_text(dec.round(a, parse_int(f[2])?, mode(f[3])?))); }
    if op == "units" { return ok(f"{dec.units(a, parse_int(f[2])?)?}"); }
    if op == "alloc" {
        let weights = [for w in text_split(f[2], ",") { parse_int(w)? }];
        return ok(text_join([for x in dec.allocate(a, weights)? { dec.to_text(x) }], ","));
    }
    let b = dec.parse(f[2])?;
    if op == "add" { return ok(dec.to_text(dec.add(a, b))); }
    if op == "sub" { return ok(dec.to_text(dec.sub(a, b))); }
    if op == "mul" { return ok(dec.to_text(dec.mul(a, b))); }
    if op == "cmp" { return ok(f"{dec.compare(a, b)}"); }
    if op == "div" { return ok(dec.to_text(dec.divide(a, b, parse_int(f[3])?, mode(f[4])?)?)); }
    err(f"unknown request {op}")
}

fn main() -> result<unit> {
    loop {
        let some(line) = io.read_line()? else { break; };
        match row(line) {
            ok(out) { print(out); }
            err(problem) { print("error"); }
        }
    }
    ok(())
}
'''

MODES = {"half_even": ROUND_HALF_EVEN, "half_up": ROUND_HALF_UP, "half_down": ROUND_HALF_DOWN, "up": ROUND_UP,
         "down": ROUND_DOWN, "ceiling": ROUND_CEILING, "floor": ROUND_FLOOR}
EXACT = Context(prec=10**6, Emax=MAX_EMAX, Emin=MIN_EMIN, traps=[Inexact])
LOOSE = Context(prec=10**6, Emax=MAX_EMAX, Emin=MIN_EMIN)
GRAMMAR = re.compile(r"[+-]?([0-9]+\.?[0-9]*|\.[0-9]+)([eE][+-]?[0-9]+)?")
LIMIT = 20000
I64 = (-(1 << 63), (1 << 63) - 1)


def show(value):
    out = format(value, "f")
    return out[1:] if value.is_zero() and out.startswith("-") else out


def expected_parse(source):
    match = GRAMMAR.fullmatch(source)
    if not match:
        return "error"
    if match[2] and abs(int(match[2][1:])) > 4 * LIMIT:
        return "error"
    value = Decimal(source)
    places = max(0, -value.as_tuple().exponent)
    whole = value.adjusted() + 1 if not value.is_zero() and value.adjusted() >= 0 else 0
    if places > LIMIT or whole > LIMIT:
        return "error"
    return show(value)


def round_fraction(value, places, mode):
    """Round a fraction to `places` decimals; return its integer units."""
    scaled = value * 10**places
    negative = scaled < 0
    magnitude = abs(scaled)
    q, r = divmod(magnitude.numerator, magnitude.denominator)
    twice = 2 * r
    half = magnitude.denominator
    if r == 0:
        away = False
    elif mode == "down":
        away = False
    elif mode == "up":
        away = True
    elif mode == "ceiling":
        away = not negative
    elif mode == "floor":
        away = negative
    elif mode == "half_up":
        away = twice >= half
    elif mode == "half_down":
        away = twice > half
    else:
        away = twice > half or (twice == half and q % 2 == 1)
    q += away
    return -q if negative else q


def units_text(units, places):
    sign = "-" if units < 0 else ""
    digits = str(abs(units)).rjust(places + 1, "0")
    if places == 0:
        return sign + digits
    return f"{sign}{digits[:-places]}.{digits[-places:]}"


def allocate(total, weights):
    places = max(0, -total.as_tuple().exponent)
    whole = sum(weights)
    if whole == 0:
        return "error"
    units = abs(int(total.scaleb(places, EXACT)))
    shares = [units * w // whole for w in weights]
    rests = [units * w % whole for w in weights]
    left = units - sum(shares)
    for i in sorted(range(len(weights)), key=lambda i: (-rests[i], i))[:left]:
        shares[i] += 1
    sign = -1 if total < 0 else 1
    return ",".join(units_text(sign * s, places) for s in shares)


def number(rng, digits=40, places=25):
    size = rng.choice([0, 1, 1, 2, 3, rng.randrange(digits + 1)])
    whole = "".join(rng.choice("0123456789") for _ in range(size)) or "0"
    point = rng.choice([0, 0, rng.randrange(places + 1)])
    fraction = "".join(rng.choice("0123456789") for _ in range(point))
    sign = rng.choice(["", "", "-"])
    return f"{sign}{whole}.{fraction}" if fraction else f"{sign}{whole}"


def tie(rng):
    """A value exactly halfway between two values with fewer places."""
    places = rng.randrange(6)
    head = number(rng, 12, 0)
    tail = "".join(rng.choice("0123456789") for _ in range(places))
    zeros = "0" * rng.randrange(4)
    return f"{head}.{tail}5{zeros}", places


def spellings(rng):
    valid = [number(rng) for _ in range(300)]
    for _ in range(200):
        mantissa = rng.choice(["", "-", "+"]) + rng.choice([
            str(rng.randrange(10**rng.randrange(1, 20))), "." + str(rng.randrange(1000)),
            str(rng.randrange(1000)) + ".", number(rng, 10, 10).lstrip("-")])
        exponent = rng.choice(["", f"e{rng.randrange(-60, 60)}", f"E+{rng.randrange(40)}", f"e-{rng.randrange(40)}"])
        valid.append(mantissa + exponent)
    valid += ["1e19999", "1e20000", "1e-20000", "1e-20001", "0.5e20000", "123e19997", "0e-20001",
              "1e99999999999999999999", "000123.4500", "-0", "-0.000", "+0e5", "0e25000", "0.000e30000",
              "0e80000", "0e80001", "-0.0e-19999"]
    invalid = ["", "-", "+", ".", "e5", "1e", "1e+", "1.2.3", " 1", "1 ", "1_000", "NaN", "Infinity", "inf",
               "0x10", "--1", "1e5.0", "1,5", "١", "+-1", ".e1", "1e--2"]
    return valid + invalid


def float_rows(rng):
    rows = []
    patterns = [0, 1 << 63, 1, (1 << 52) - 1, 1 << 52, 0x7fefffffffffffff, 0x7ff0000000000000,
                0xfff0000000000000, 0x7ff8000000000000, 0x3fb999999999999a]
    patterns += [rng.getrandbits(64) for _ in range(300)]
    for bits in patterns:
        x = struct.unpack("<d", struct.pack("<Q", bits))[0]
        exact = "none" if x != x or x in (float("inf"), float("-inf")) else show(Decimal(x))
        rows.append((f"f64|{bits}", exact))
        if exact != "none":
            back = 0 if x == 0 else bits
            rows.append((f"tof|{exact}", str(back)))
    # Halfway between neighbouring doubles: correct rounding picks the even one.
    for _ in range(150):
        bits = rng.getrandbits(62) | 1 << rng.randrange(2)
        low = struct.unpack("<d", struct.pack("<Q", bits))[0]
        high = struct.unpack("<d", struct.pack("<Q", bits + 1))[0]
        if high != high or high == float("inf"):
            continue
        middle = EXACT.divide(EXACT.add(Decimal(low), Decimal(high)), 2)
        rows.append((f"tof|{show(middle)}", str(struct.unpack("<Q", struct.pack("<d", float(middle)))[0])))
    # The largest double, the midpoint above it and values beyond the range.
    largest = Decimal(struct.unpack("<d", struct.pack("<Q", 0x7fefffffffffffff))[0])
    beyond = EXACT.add(largest, EXACT.divide(EXACT.subtract(Decimal(2) ** 1024, largest), 2))
    for source in [show(largest), show(beyond), show(EXACT.subtract(beyond, Decimal("1e-10"))), "1e400", "-1e400",
                   "1e-400", "-1e-400", "2.4703282292062327e-324", "2.4703282292062328e-324"]:
        nearest = float(Decimal(source))
        rows.append((f"tof|{source}", str(struct.unpack("<Q", struct.pack("<d", nearest))[0])))
    for _ in range(200):
        source = number(rng, 25, 30)
        # Zero has no sign, but a negative value that underflows keeps its sign.
        nearest = 0.0 if Decimal(source).is_zero() else float(Decimal(source))
        rows.append((f"tof|{source}", str(struct.unpack("<Q", struct.pack("<d", nearest))[0])))
    return rows


def cases(rng):
    rows = []
    for source in spellings(rng):
        rows.append((f"parse|{source}", expected_parse(source)))
    for _ in range(1500):
        a, b = Decimal(number(rng)), Decimal(number(rng))
        sa, sb = show(a), show(b)
        rows.append((f"add|{sa}|{sb}", show(EXACT.add(a, b))))
        rows.append((f"sub|{sa}|{sb}", show(EXACT.subtract(a, b))))
        rows.append((f"mul|{sa}|{sb}", show(EXACT.multiply(a, b))))
        rows.append((f"cmp|{sa}|{sb}", str(int(a.compare(b)))))
        places, mode = rng.randrange(30), rng.choice(list(MODES))
        rounded = a.quantize(Decimal(1).scaleb(-places), rounding=MODES[mode], context=LOOSE)
        assert units_text(round_fraction(Fraction(a), places, mode), places) == show(rounded), (a, places, mode)
        rows.append((f"rnd|{sa}|{places}|{mode}", show(rounded)))
        if b.is_zero():
            rows.append((f"div|{sa}|{sb}|{places}|{mode}", "error"))
        else:
            quotient = round_fraction(Fraction(a) / Fraction(b), places, mode)
            rows.append((f"div|{sa}|{sb}|{places}|{mode}", units_text(quotient, places)))
        rows.append((f"grp|{sa}", show(a) if a.is_zero() else format(a, ",f")))
        stripped = sa.rstrip("0").rstrip(".") if "." in sa else sa
        rows.append((f"trim|{sa}", "0" if Decimal(stripped).is_zero() else stripped))
        exponent = rng.randrange(8)
        rows.append((f"pow|{sa}|{exponent}", units_text(int(Fraction(a) ** exponent * 10**(places_of(a) * exponent)),
                                                       places_of(a) * exponent)))
        target = rng.randrange(20)
        units = Fraction(a) * 10**target
        fits = units.denominator == 1 and I64[0] <= units <= I64[1]
        rows.append((f"units|{sa}|{target}", str(int(units)) if fits else "error"))
    for _ in range(300):
        text, places = tie(rng)
        for mode in MODES:
            value = Decimal(text)
            rows.append((f"rnd|{text}|{places}|{mode}",
                         show(value.quantize(Decimal(1).scaleb(-places), rounding=MODES[mode], context=LOOSE))))
    for _ in range(300):
        # Very long operands exercise multi-limb division.
        a, b = Decimal(number(rng, 120, 60)), Decimal(number(rng, 70, 40))
        places, mode = rng.randrange(50), rng.choice(list(MODES))
        expected = "error" if b.is_zero() else units_text(round_fraction(Fraction(a) / Fraction(b), places, mode), places)
        rows.append((f"div|{show(a)}|{show(b)}|{places}|{mode}", expected))
    for _ in range(300):
        units, places = rng.randrange(I64[0], I64[1] + 1), rng.randrange(25)
        rows.append((f"from_units|{units}|{places}", units_text(units, places)))
        total = Decimal(number(rng, 15, 6))
        count = rng.choice([rng.randrange(1, 8), rng.randrange(1, 8), rng.randrange(8, 200)])
        weights = [rng.choice([0, 1, rng.randrange(1000), rng.randrange(1 << 40), rng.randrange(1 << 64)])
                   for _ in range(count)]
        rows.append((f"alloc|{show(total)}|{','.join(map(str, weights))}", allocate(total, weights)))
        values = [Decimal(number(rng)) for _ in range(rng.randrange(1, 10))]
        rows.append((f"sum|{','.join(show(v) for v in values)}", show(functools.reduce(EXACT.add, values, Decimal(0)))))
    rows += [("units|9223372036854775807|0", "9223372036854775807"), ("units|-9223372036854775808|0", str(I64[0])),
             ("units|9223372036854775808|0", "error"), ("units|-9223372036854775809|0", "error"),
             ("alloc|1|0,0", "error"), ("div|1|0.00|2|half_even", "error")]
    rows += float_rows(rng)
    return rows


def places_of(value):
    return max(0, -value.as_tuple().exponent)


def test(folder):
    rows = cases(random.Random(0x5eed))
    source = folder / "bigdecimal.rv"
    program = folder / ("bigdecimal" + SUFFIX)
    source.write_text(CLIENT, encoding="utf-8")
    request = "".join(row + "\n" for row, _ in rows)
    for driver in STAGES:
        subprocess.run([driver, "build", "-O", source, "-o", program], check=True, timeout=300)
        output = subprocess.check_output([program], input=request, encoding="utf-8", timeout=600).splitlines()
        assert len(output) == len(rows), (driver.name, len(output), len(rows))
        for (row, expected), line in zip(rows, output):
            assert line == expected, (driver.name, row[:300], line[:300], expected[:300])
        counts = {}
        for row, _ in rows:
            counts[row.split("|")[0]] = counts.get(row.split("|")[0], 0) + 1
        print(driver.name, len(rows), "requests matched:", ", ".join(f"{n} {op}" for op, n in sorted(counts.items())))


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp).resolve())
