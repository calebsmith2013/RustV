# SPDX-License-Identifier: GPL-3.0-only
"""Check shared backing storage and compare UTF-16 positions with a separate encoder."""
import random
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, program, run


# The first temporary view expires before the append. A live snapshot
# forces a new allocation, but subviews reuse the snapshot's exact bytes.
HOST = """
fn main() {
    let output = rustv::rv_reserved().unwrap();
    let original = rustv::rv_snapshot(output.clone()).as_str().as_ptr();
    let output = rustv::rv_extend(output);
    let first = rustv::rv_snapshot(output.clone());
    assert_eq!(original, first.as_str().as_ptr());
    let part = rustv::rv_part(first.clone());
    assert_eq!(part.as_str(), "ello");
    assert_eq!(part.as_str().as_ptr(), first.as_str()[1..5].as_ptr());
    let output = rustv::rv_extend(output);
    let last = rustv::rv_snapshot(output);
    assert_ne!(last.as_str().as_ptr(), first.as_str().as_ptr());
    assert_eq!(first.as_str(), "hello!");
    assert_eq!(last.as_str(), "hello!!");
}
"""


def check_storage(work):
    host = work / "storage.rs"
    subprocess.run([STAGES[-1], "emit-sync", ROOT / "tests/text_storage.rv", "-o", host],
                   check=True, timeout=60)
    code = host.read_text(encoding="utf-8")
    assert "rv_builder_append_view(p_many," in code
    host.write_text(code + HOST, encoding="utf-8")
    app = work / "shares"
    subprocess.run(["rustc", "--edition=2021", "-A", "warnings", host, "-o", app], check=True, timeout=90)
    subprocess.run([app], check=True, timeout=10)


def vectors(work):
    rng = random.Random(12839)
    scalars = [0, 0x7f, 0x80, 0x7ff, 0x800, 0xd7ff, 0xe000, 0xffff, 0x10000, 0x10ffff]
    while len(scalars) < 1024:
        code = rng.randrange(0x110000)
        if not 0xd800 <= code <= 0xdfff:
            scalars.append(code)
    rows, expected = [], []
    for start in range(0, len(scalars), 16):
        values = scalars[start:start + 16]
        rows.append(str(values))
        value = "".join(map(chr, values))
        encoded = value.encode("utf-16-le")
        units = [str(int.from_bytes(encoded[i:i + 2], "little")) for i in range(0, len(encoded), 2)]
        expected.extend(units)
        offsets = {len(value[:i].encode("utf-16-le")) // 2: len(value[:i].encode())
                   for i in range(len(values) + 1)}
        inverse = {b: u for u, b in offsets.items()}
        expected.extend(str(offsets.get(i, 999)) for i in range(len(units) + 2))
        expected.extend(str(inverse.get(i, 999)) for i in range(len(value.encode()) + 2))
    source = work / "positions.rv"
    source.write_text("""use std unicode as u;
use std text as t;
fn main() -> result<unit> {
    for values in ROWS {
        let s = option_ok_or(t.from_codepoints(values), "scalar")?;
        let units = u.utf16(s);
        if u.from_utf16(units)? != s || u.utf16_len(s) != list_len(units) { return err("round trip"); }
        for x in units { print(f"{x}"); }
        for i in 0..(list_len(units) + 2) { print(int_text(option_unwrap_or(u.utf16_offset(s, i), 999))); }
        for i in 0..(t.byte_len(s) + 2) { print(int_text(option_unwrap_or(u.utf16_index(s, i), 999))); }
    }
    ok(())
}
""".replace("ROWS", "[" + ", ".join(rows) + "]"), encoding="utf-8")
    actual = run(work, source).splitlines()
    assert len(actual) == len(expected), (len(actual), len(expected))
    for index, (x, y) in enumerate(zip(actual, expected)):
        assert x == y, (index, x, y)
    return len(expected)


with TemporaryDirectory(prefix="RustV text storage ") as temp:
    work = Path(temp)
    program(work, ROOT / "tests/text_storage.rv", "text storage ok\n")
    check_storage(work)
    for stage in STAGES:
        assert run(work, ROOT / "tests/utf16.rv", stage) == "unicode boundaries ok\n"
    count = vectors(work)
    run_reference(STAGES[-1], work, "text", {
        "Share a slice of text": "café|雪\n",
        "Reuse a text builder": "rain\nrain 🌱\n",
    })
    run_reference(STAGES[-1], work, "unicode", {
        "Convert UTF-16 positions": "4 5 3\n",
        "Share words and graphemes": "é|🌱\nNew/York\n",
    })
print(f"Builder reuse, subview sharing, snapshots and {count} UTF-16 unit and offset checks passed")
