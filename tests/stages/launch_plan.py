# SPDX-License-Identifier: GPL-3.0-only
"""Compare launch diagnostics, path handling and child arguments across stages."""
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
DRIVERS = [ROOT / f"build/rustv{stage}" for stage in range(3)]


def execute(driver, folder, *args):
    result = subprocess.run([driver, *args], cwd=folder, capture_output=True, timeout=180)
    return result.returncode, result.stdout.replace(b"\r\n", b"\n"), result.stderr


def rejected(folder, message, *args):
    expected = execute(DRIVERS[0], folder, *args)
    assert expected[0] and message.encode() in expected[2], (args, expected)
    for driver in DRIVERS[1:]:
        actual = execute(driver, folder, *args)
        assert actual == expected, (driver, args, expected, actual)


with tempfile.TemporaryDirectory(prefix="RustV run options ") as directory:
    folder = Path(directory)
    occupied = folder / "taken 雪"
    occupied.write_bytes(b"keep")
    rejected(folder, "use run --tasks", "run", "--tasks", occupied, "--record")
    rejected(folder, "use run --tasks", "preview", "--tasks", "new", "--frame", "-1")
    rejected(folder, "choose separate", "run", "--tasks", "dir/snap", "--record", "dir/./snap")
    rejected(folder, "use --record with run", "run", "--replay", "gone", "--record", occupied)
    rejected(folder, "already exists", "run", "--record", occupied.name)
    rejected(folder, "cannot read replay", "preview", "--replay", folder)
    rejected(folder, "expected a value after --record", "run", "--record", "--", "name")
    rejected(folder, "duplicate --replay", "run", "--replay", "--replay", "--replay")
    rejected(folder, "duplicate --frame", "preview", "--frame", "bad", "-o", "out", "--frame")
    rejected(folder, "usage:", "run", "--frame", "7")
    rejected(folder, "usage:", "preview", "--frame", "bad")
    for number in ("-1", "+", "18446744073709551616", "2.0", "", "٢"):
        rejected(folder, "non-negative frame", "preview", "--frame", number, "-o", "unused")
    if os.name == "posix":
        raw = os.fsdecode(b"non-utf8-\xff")
        (folder / raw).write_bytes(b"save")
        rejected(folder, "already exists", "run", "--record", raw)
        rejected(folder, "non-negative frame", "preview", "--frame", raw, "-o", "unused")
        link = folder / "dangling"
        link.symlink_to("absent")
        rejected(folder, "use run --tasks", "run", "--tasks", link)
        assert (folder / raw).read_bytes() == b"save"
    assert occupied.read_bytes() == b"keep"
    assert not (folder / "unused").exists()

    source = folder / "show words.rv"
    source.write_text("""use std io;
fn main() -> result<unit> {
    for word in args() { io.write_line("["+path_text(word)?+"]")?; }
    ok(())
}
""", encoding="utf-8")
    tail = ["--tasks", occupied.name, "--frame", "--", "-o", "", "雪 7"]
    expected = "".join(f"[{word}]\n" for word in tail).encode()
    for driver in DRIVERS:
        code, stdout, stderr = execute(driver, folder, "run", source, "--", *tail)
        assert code == 0 and stdout == expected, (driver, code, stdout, stderr)
    assert occupied.read_bytes() == b"keep"

    # A normal failing program exits through the child status path. The
    # compiler must still remove its temporary build before returning.
    source.write_text('fn main() -> result<unit> { err("child issue") }\n', encoding="utf-8")
    failed = [execute(driver, folder, "run", source) for driver in DRIVERS]
    for code, stdout, stderr in failed:
        assert code != 0 and b"child issue" in stderr, (code, stdout, stderr)
    assert len({result[0] for result in failed}) == 1
    source.write_text("fn main() { let n = ; }\n", encoding="utf-8")
    for driver in DRIVERS:
        code, stdout, stderr = execute(driver, folder, "run", "--tasks", "not started", source)
        assert code != 0 and b"build failed" in stderr, (driver, stdout, stderr)
        assert not (folder / "not started").exists()

print("All stages agree on run and preview options, path checks and forwarded arguments")
