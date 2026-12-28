# SPDX-License-Identifier: GPL-3.0-only
"""Bounded record reads, typed streaming and handles that cannot outlive a callback."""
import json
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, SUFFIX


def exercise(app, work):
    packet = bytes(range(256)) * 512 + b"end"
    (work / "records").write_bytes(b"ABC\0\0" + b"x" * 100_000 + b"\0end")
    (work / "lines").write_bytes("🌱\r\n\n".encode() + b"z" * 100_000 + b"\r\n\xff\nok\nhi\r")
    (work / "numbers").write_bytes(b"1\r\n2\n3")
    (work / "packet").write_bytes(packet)
    (work / "unicode").write_bytes(b"x" * 8191 + "茶".encode() + b"y" * 16381 + "🌱\r\n".encode())
    (work / "protected").write_bytes(b"original")
    (work / "unchanged").write_bytes(b"original")
    orders = ({"name": k, "units": v} for k, v in zip("ABX茶", (3, 1, "wrong", 8)))
    records = "\n".join(json.dumps(row, ensure_ascii=False) for row in orders)
    (work / "orders").write_bytes(records.encode())
    before = set(work.iterdir())
    expected = b"1 1\n2 2\n3 3\nrow 1 has 4\nrow 2 has 8\nscopes ok\n"
    actual = subprocess.check_output([app], input=packet[:65537] + b"0\n", cwd=work, timeout=45)
    tail = "雪🌱".encode() + packet[:65537]
    assert actual.endswith(tail), "binary stdout changed"
    assert actual[:-len(tail)].replace(b"\r\n", b"\n") == expected, actual[:120]
    assert (work / "copy").read_bytes() == packet
    assert (work / "part").read_bytes() == packet[:65537]
    for name in ("protected", "unchanged"):
        assert (work / name).read_bytes() == b"original"
    assert (work / "names").read_bytes() == "AB\ntea\n茶\n".encode()
    assert (work / "written").read_bytes() == b'{"name":"a\\nb","units":4}\n' + '{"name":"茶","units":8}\n'.encode()
    assert {p.name for p in set(work.iterdir()) - before} == {"written", "names", "copy", "part"}


def cancellation(work):
    # Drop a pending future from a Rust host, after the callback creates a copy.
    build = ROOT / "build"
    app = work / ("cancel" + SUFFIX)
    probe = ROOT / "tests/programs/storage/io_cancel.rv"
    source = work / "io_cancel.rs"
    source.write_bytes(subprocess.check_output([STAGES[0], "project", "lower", probe], timeout=90))
    subprocess.run(["rustc", "--edition=2021", source,
                    "--extern", f"rustv_modules={build}/librustv_modules.rlib",
                    "--extern", f"rustv_std={build}/librustv_std.rlib",
                    "-L", build, "-L", build / "stdlib-deps", "-o", app], check=True, timeout=90)
    before = set(work.iterdir())
    subprocess.run([app], check=True, cwd=work, timeout=30)
    assert set(work.iterdir()) == before


with TemporaryDirectory(prefix="RustV file scopes ") as temporary:
    directory = Path(temporary)
    for index, stage in enumerate(STAGES):
        app = directory / ("verify" + SUFFIX)
        work = directory / str(index)
        work.mkdir()
        subprocess.run([stage, "build", ROOT / "tests/programs/storage/io_scopes.rv", "-o", app],
                       check=True, timeout=120)
        exercise(app, work)
    cancellation(work)
    (work / "message.bin").write_bytes(b"ABC|tea")
    run_reference(STAGES[-1], work, "io", {
        "Read a framed message": "65 B C at 4\ntea\n",
        "Process lines within a scope": "sum 6\n1 read 2\n2 read 3\n",
        "Publish validated output": "Daily menu\ntea\ncoffee\n",
        "Stream typed JSON Lines": "5 units\ntea\ncoffee\n",
        "Copy and inspect bounded chunks": "7 bytes split into 4 and 3\n",
    })
    assert (work / "header.bin").read_bytes() == b"ABC|"
    assert (work / "body.bin").read_bytes() == b"tea"
print("Bounded I/O, typed records, early stops, scoped aliases, cancellation and five reference programs passed")
