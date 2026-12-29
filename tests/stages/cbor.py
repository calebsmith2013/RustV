# SPDX-License-Identifier: GPL-3.0-only
"""Compare std cbor with an independent CBOR codec on every compiler stage.

The Python model follows RFC 8949: preferred serialization picks the shortest
argument and the shortest float width that keeps the value (using struct's
half and single precision packing), deterministic encoding sorts map keys by
their encoded bytes, and diagnostic notation prints floats from Python's
shortest repr in ECMAScript's layout. The same values are also written in
non-preferred forms: longer heads, wider floats and indefinite lengths.
"""
from pathlib import Path
import math
import random
import struct
import subprocess
import tempfile

from module_examples import STAGES, SUFFIX

CLIENT = r'''
use std cbor;
use std encoding;
use std io;

fn row(bytes data) -> result<text> {
    let value = cbor.decode(data)?;
    let plain = encoding.hex(cbor.encode(value)?);
    let fixed = match cbor.encode_deterministic(value) { ok(out) { encoding.hex(out) } err(reason) { reason } };
    ok(text_join([cbor.diagnostic(value), plain, fixed, f"{cbor.is_deterministic(data)}"], "|"))
}

fn main() -> result<unit> {
    loop {
        let some(line) = io.read_line()? else { break; };
        match row(encoding.unhex(line)?) {
            ok(value) { print(value); }
            err(problem) { print("error"); }
        }
    }
    ok(())
}
'''


class Tag:
    def __init__(self, number, content):
        self.number, self.content = number, content


class Simple:
    def __init__(self, n):
        self.n = n


class Undefined:
    pass


class Float:
    """A float kept by its bits so NaN payloads survive."""
    def __init__(self, bits):
        self.bits = bits

    @property
    def value(self):
        return struct.unpack(">d", self.bits.to_bytes(8, "big"))[0]


class Map:
    def __init__(self, entries):
        self.entries = entries


def head(major, value, extra=0):
    """The shortest head, or one `extra` sizes longer (at most 8 bytes)."""
    size = 0 if value < 24 else 1 if value < 1 << 8 else 2 if value < 1 << 16 else 3 if value < 1 << 32 else 4
    size = min(size + extra, 4)
    if size == 0:
        return bytes([major << 5 | value])
    width = 1 << (size - 1)
    return bytes([major << 5 | (23 + size)]) + value.to_bytes(width, "big")


def float_bytes(f, wider=0):
    bits = f.bits
    if math.isnan(f.value):
        m = bits & ((1 << 52) - 1)
        sign = bits >> 63
        forms = []
        if m & ((1 << 42) - 1) == 0:
            forms.append(b"\xf9" + ((sign << 15) | 0x7C00 | (m >> 42)).to_bytes(2, "big"))
        if m & ((1 << 29) - 1) == 0:
            forms.append(b"\xfa" + ((sign << 31) | 0x7F800000 | (m >> 29)).to_bytes(4, "big"))
        forms.append(b"\xfb" + bits.to_bytes(8, "big"))
        return forms[min(wider, len(forms) - 1)]
    x = f.value
    forms = []
    for code, fmt in ((b"\xf9", ">e"), (b"\xfa", ">f")):
        try:
            packed = struct.pack(fmt, x)
        except OverflowError:
            continue
        back = struct.unpack(fmt, packed)[0]
        if back == x and math.copysign(1, back) == math.copysign(1, x):
            forms.append(code + packed)
    forms.append(b"\xfb" + struct.pack(">d", x))
    return forms[min(wider, len(forms) - 1)]


def encode(v, rng=None, sort=False):
    """Preferred serialization, or a random non-preferred form when rng is given."""
    def extra():
        return rng.choice([0, 0, 1, 2]) if rng else 0

    if isinstance(v, bool):
        return b"\xf5" if v else b"\xf4"
    if v is None:
        return b"\xf6"
    if isinstance(v, Undefined):
        return b"\xf7"
    if isinstance(v, int):
        return head(0, v, extra()) if v >= 0 else head(1, -1 - v, extra())
    if isinstance(v, Float):
        return float_bytes(v, extra())
    if isinstance(v, Simple):
        return bytes([0xE0 | v.n]) if v.n < 24 else b"\xf8" + bytes([v.n])
    if isinstance(v, (bytes, str)):
        major, raw = (2, v) if isinstance(v, bytes) else (3, v.encode())
        if rng and rng.random() < 0.2:
            cuts = sorted(rng.sample(range(len(raw) + 1), min(len(raw) + 1, rng.randrange(0, 3))))
            if major == 3:
                cuts = [c for c in cuts if c == len(raw) or (raw[c] & 0xC0) != 0x80]
            pieces = [raw[a:b] for a, b in zip([0] + cuts, cuts + [len(raw)])]
            return bytes([major << 5 | 31]) + b"".join(head(major, len(p), extra()) + p for p in pieces) + b"\xff"
        return head(major, len(raw), extra()) + raw
    if isinstance(v, list):
        body = b"".join(encode(x, rng, sort) for x in v)
        if rng and rng.random() < 0.2:
            return b"\x9f" + body + b"\xff"
        return head(4, len(v), extra()) + body
    if isinstance(v, Map):
        pairs = [(encode(k, rng, sort), encode(x, rng, sort)) for k, x in v.entries]
        if sort:
            pairs.sort(key=lambda p: p[0])
            if any(a[0] == b[0] for a, b in zip(pairs, pairs[1:])):
                raise ValueError("duplicate map key")
        body = b"".join(k + x for k, x in pairs)
        if rng and rng.random() < 0.2:
            return b"\xbf" + body + b"\xff"
        return head(5, len(pairs), extra()) + body
    if isinstance(v, Tag):
        return head(6, v.number, extra()) + encode(v.content, rng, sort)
    raise TypeError(v)


def quote(s):
    out = ['"']
    names = {0x22: '\\"', 0x5C: "\\\\", 8: "\\b", 12: "\\f", 10: "\\n", 13: "\\r", 9: "\\t"}
    for ch in s:
        c = ord(ch)
        if c in names:
            out.append(names[c])
        elif 0x20 <= c < 0x7F:
            out.append(ch)
        elif c < 0x10000:
            out.append("\\u%04x" % c)
        else:
            c -= 0x10000
            out.append("\\u%04x\\u%04x" % (0xD800 + (c >> 10), 0xDC00 + (c & 0x3FF)))
    return "".join(out) + '"'


def real(x):
    if math.isnan(x):
        return "NaN"
    if math.isinf(x):
        return "-Infinity" if x < 0 else "Infinity"
    if x == 0:
        return "-0.0" if math.copysign(1, x) < 0 else "0.0"
    sign = "-" if x < 0 else ""
    mantissa, _, exponent = repr(abs(x)).partition("e")
    whole, _, fraction = mantissa.partition(".")
    digits = (whole + fraction).lstrip("0")
    n = len(whole) + int(exponent or 0) - (len(whole + fraction) - len((whole + fraction).lstrip("0")))
    digits = digits.rstrip("0")
    k = len(digits)
    if k <= n <= 21:
        return sign + digits + "0" * (n - k) + ".0"
    if 0 < n <= 21:
        return sign + digits[:n] + "." + digits[n:]
    if -6 < n <= 0:
        return sign + "0." + "0" * -n + digits
    e = n - 1
    return sign + digits[0] + "." + (digits[1:] or "0") + "e" + ("+" if e >= 0 else "-") + str(abs(e))


def diagnostic(v):
    if isinstance(v, bool):
        return "true" if v else "false"
    if v is None:
        return "null"
    if isinstance(v, Undefined):
        return "undefined"
    if isinstance(v, int):
        return str(v)
    if isinstance(v, Float):
        return real(v.value)
    if isinstance(v, Simple):
        return f"simple({v.n})"
    if isinstance(v, bytes):
        return f"h'{v.hex()}'"
    if isinstance(v, str):
        return quote(v)
    if isinstance(v, list):
        return "[" + ", ".join(map(diagnostic, v)) + "]"
    if isinstance(v, Map):
        return "{" + ", ".join(diagnostic(k) + ": " + diagnostic(x) for k, x in v.entries) + "}"
    if isinstance(v, Tag):
        return f"{v.number}({diagnostic(v.content)})"
    raise TypeError(v)


TEXT = ["a", "Z", " ", '"', "\\", "\n", "\t", "\x00", "\x1f", "\x7f", "é", "ü", "水", "\ufeff", "😀", "\U0010ffff", "e\u0301"]
FLOATS = [0.0, -0.0, 1.0, 1.5, -4.0, 65504.0, 65520.0, 100000.0, 5.960464477539063e-8, 2.0 ** -24 * 3, 2.0 ** -149,
          2.0 ** -150, 3.4028234663852886e38, 1e300, 0.1, -0.30000000000000004, 1e21, 1e20, 1.5e-7, 1e-6, 123456.789,
          float("inf"), float("-inf")]


def random_float(rng):
    roll = rng.random()
    if roll < 0.3:
        return Float(struct.unpack(">Q", struct.pack(">d", rng.choice(FLOATS)))[0])
    if roll < 0.5:
        return Float(rng.getrandbits(64))
    if roll < 0.7:
        return Float(rng.getrandbits(64) & 0xFFFFFC0000000000)
    if roll < 0.85:
        return Float(rng.getrandbits(64) & 0xFFFFFFFFE0000000)
    return Float(0x7FF0000000000000 | rng.getrandbits(52) & rng.choice([0xFFFFFFFFFFFFF, 0xFFC0000000000, 0xFFFFFE0000000]) | rng.getrandbits(1) << 63 | 1 << 51)


def random_value(rng, depth=0):
    kinds = 9 if depth > 3 else 12
    pick = rng.randrange(kinds)
    if pick == 0:
        return rng.choice([0, 1, 23, 24, 255, 256, 65535, 65536, 2 ** 32 - 1, 2 ** 32, 2 ** 64 - 1, rng.getrandbits(rng.randrange(1, 65))])
    if pick == 1:
        return -1 - rng.choice([0, 23, 24, 255, 2 ** 64 - 1, rng.getrandbits(rng.randrange(1, 65))])
    if pick == 2:
        return bytes(rng.getrandbits(8) for _ in range(rng.choice([0, 1, 5, 23, 24, 30, 300])))
    if pick == 3:
        return "".join(rng.choice(TEXT) for _ in range(rng.choice([0, 1, 3, 12, 30])))
    if pick in (4, 5):
        return random_float(rng)
    if pick == 6:
        return rng.choice([True, False, None, Undefined()])
    if pick == 7:
        return Simple(rng.choice(list(range(20)) + list(range(32, 256))))
    if pick == 8:
        return Float(struct.unpack(">Q", struct.pack(">d", rng.randrange(10 ** 6) / 64))[0])
    if pick == 9:
        return [random_value(rng, depth + 1) for _ in range(rng.choice([0, 1, 3, 24, 25]) if depth < 2 else rng.randrange(4))]
    if pick == 10:
        pool = [random_value(rng, 5) for _ in range(3)]
        entries = []
        for _ in range(rng.randrange(5)):
            key = rng.choice(pool) if rng.random() < 0.3 else random_value(rng, depth + 1)
            entries.append((key, random_value(rng, depth + 1)))
        return Map(entries)
    return Tag(rng.choice([0, 1, 2, 23, 24, 32, 55799, rng.getrandbits(64)]), random_value(rng, depth + 1))


def invalid(rng, samples):
    yield from [b"", b"\x18", b"\x1c", b"\x1f", b"\xff", b"\x5f\x01\xff", b"\x5f\x5f\xff\xff", b"\x7f\x41a\xff",
                b"\x9f", b"\xbf\x61a\xff", b"\xa1", b"\xf8\x00", b"\xf8\x1f", b"\x62\xc3\x28", b"\x00\x00", b"\xc0",
                b"\x9b" + (5).to_bytes(8, "big"), b"\x81" * 257 + b"\x00", b"\x7f\x61\xff\xff"]
    for data in samples:
        if len(data) > 1:
            yield data[:rng.randrange(1, len(data))]


def test(folder):
    rng = random.Random(8949)
    values = [random_value(rng) for _ in range(1500)]
    cases = []
    for v in values:
        preferred = encode(v)
        try:
            fixed = encode(v, sort=True).hex()
        except ValueError as problem:
            fixed = str(problem)
        written = encode(v, rng) if rng.random() < 0.6 else preferred
        expected = [diagnostic(v), preferred.hex(), fixed, str(fixed == written.hex()).lower()]
        cases.append((written, expected))
    bad = list(invalid(rng, [encode(v) for v in values[:300]]))
    source = folder / "cbor.rv"
    program = folder / ("cbor" + SUFFIX)
    source.write_text(CLIENT, encoding="utf-8")
    rows = "".join(data.hex() + "\n" for data, _ in cases) + "".join(data.hex() + "\n" for data in bad)
    for driver in STAGES:
        subprocess.run([driver, "build", source, "-o", program], check=True, timeout=300)
        output = subprocess.check_output([program], input=rows, encoding="utf-8", timeout=300).splitlines()
        assert len(output) == len(cases) + len(bad), (driver.name, len(output))
        for (data, expected), line in zip(cases, output):
            assert line.split("|") == expected, (driver.name, data.hex(), line, expected)
        for data, line in zip(bad, output[len(cases):]):
            assert line == "error", (driver.name, data.hex(), line)
        rewritten = sum(1 for data, expected in cases if data.hex() != expected[1])
        print(driver.name, len(cases), "values matched,", rewritten, "written in non-preferred forms,",
              len(bad), "malformed inputs rejected")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp).resolve())
