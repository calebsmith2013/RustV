# SPDX-License-Identifier: GPL-3.0-only
"""Independent byte streams for the fixed-width, LEB128 and ZigZag codecs."""
from pathlib import Path
from random import Random
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, program


def leb128(n):
    result = bytearray()
    while n >= 128:
        n, group = divmod(n, 128)
        result.append(group + 128)
    return result + bytes([n])


def stream(data):
    return f'bin.reader(hex"{data.hex()}")'


def vectors():
    rng = Random(154)
    fixed, data = [], bytearray()
    for width in range(1, 9):
        high = (1 << (width * 8)) - 1
        candidates = [0, 1, 127, 128, high - 1, high] + [rng.randint(0, high) for _ in range(10)]
        for little in (False, True):
            for value in candidates:
                data.extend(value.to_bytes(width, "little" if little else "big"))
                fixed.append(f"({width}, {str(little).lower()}, {value})")

    yield "let mut words = " + stream(data) + ";"
    yield "for (width, little, expected) in [" + ", ".join(fixed) + "] {"
    yield """
        let part = bin.uint(words, width, little)?;
        let encoded = bin.pack_uint(expected, width, little)?;
        let end = bin.expect(words, encoded)?;
        if part.value != expected || part.rest.offset != words.offset + width || end.offset != part.rest.offset {
            return err(bin.Error(words.offset, "fixed"));
        }
        words = part.rest;
    }
    bin.finish(words)?;
    """
    # Include both sides of every group boundary and the full signed range.
    unsigned = [0, 1, 2**64 - 1]
    signed = [-2**63, 2**63 - 1, -1, 0, 1]
    for shift in range(7, 64, 7):
        n = 1 << shift
        unsigned.extend([n - 1, n, n + 1])
        signed.extend([-n // 2 - 1, -n // 2, n // 2 - 1, n // 2])
    unsigned.extend(rng.getrandbits(64) for _ in range(96))
    signed.extend(rng.getrandbits(64) - 2**63 for _ in range(96))
    for codec, values in (("varint", unsigned), ("signed", signed)):
        items, data = [], bytearray()
        suffix = "i64" if codec == "signed" else ""
        for n in values:
            data.extend(leb128((n << 1) ^ (n >> 63) if suffix else n))
            items.append(f"({n}{suffix}, {len(data)})")
        yield f"let mut {codec} = {stream(data)};"
        yield "for (expected, end) in [" + ", ".join(items) + "] {"
        yield f"""
            let part = bin.{codec}({codec})?;
            let encoded = bin.pack_{codec}(expected);
            let checked = bin.expect({codec}, encoded)?;
            if part.value != expected || part.rest.offset != end || checked.offset != end {{
                return err(bin.Error({codec}.offset, "{codec}"));
            }}
            {codec} = part.rest;
        }}
        bin.finish({codec})?;
        """
    for size in [0, 1, 127, 128, 255, 256, 1025]:
        data = rng.randbytes(size)
        yield f'let payload{size} = hex"{data.hex()}";'
        yield f'let buffer{size} = bin.pack_frame(payload{size});'
        yield f'let reader{size} = bin.reader(buffer{size});'
        yield f'bin.finish(bin.expect(reader{size}, hex"{(leb128(size) + data).hex()}")?)?;'
        yield f'let frame{size} = bin.frame(reader{size}, {size})?;'
        yield f'bin.finish(bin.expect(frame{size}.value, payload{size})?)?;'
        yield f'bin.finish(frame{size}.rest)?;'


def generate():
    return """use std binary as bin;
use std bytes as buf;
fn verify() -> result<unit, bin.Error> {
""" + "\n".join(vectors()) + """
    for last in 0..256 {
        let some(raw) = buf.from_octets([128,128,128,128,128,128,128,128,128,last]) else {
            return err(bin.Error(0, "octet"));
        };
        let item = bin.varint(bin.reader(raw));
        match item {
            ok(part) {
                if last != 1 || part.value != 9223372036854775808 { return err(bin.Error(9, "limit")); }
                bin.finish(part.rest)?;
            }
            err(issue) {
                let code = if last == 0 { "overlong" } else { "overflow" };
                if last == 1 || issue.offset != 9 || issue.code != code { return err(issue); }
            }
        }
    }
    ok(())
}
fn main() -> result<unit> {
    if let err(issue) = verify() { return err(f"{issue.code} at {issue.offset}"); }
    print("binary reference ok");
    ok(())
}
"""


with TemporaryDirectory(prefix="RustV binary ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/binary_packets.rv", "binary ok\n")
    source = work / "vectors.rv"
    source.write_text(generate(), encoding="utf-8")
    program(work, source, "binary reference ok\n")
    run_reference(STAGES[-1], work, "binary", {
        "Read a packet": "4660, 300, 雪\n",
        "Decode a custom field": "channel 5, change -2\n",
        "Limit a nested record": "tag 42\n2 bytes at 3\nnext byte 3\n",
        "Write fixed and variable integers": "true\n",
        "Locate a malformed value": "overlong at 2\n",
    })
print("Binary packets, fixed-width integers, signed and unsigned variable integers and frames passed")
