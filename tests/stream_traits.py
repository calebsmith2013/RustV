# SPDX-License-Identifier: GPL-3.0-only
"""Custom RustV readers and writers share one checked interface with the SDK."""
import json
import random
import subprocess
from pathlib import Path
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, SUFFIX, run


BAD = [
    ('fn f(){ s.Memory(ofset: 0, data: b""); }', "did you mean `offset`?"),
    ('fn f(){ s.Memory(offset: true, data: b""); }', "expected `int`, found `bool`"),
    ("fn f(){ s.read_chunk(s.sink(), 1); }", "streams.Sink: streams.Reader"),
    ("fn f(){ s.transfer(s.from_bytes(b\"\"), 3); }", "int: streams.Writer"),
    ("fn f(s.BufferedReader<int> value) {}", "int: streams.Reader"),
    ("fn f(s.BufferedReader value) {}", "streams.BufferedReader expects 1 type argument, got 0"),
    ("fn f(){ s.buffer_reader::<int,int>(1,2); }", "streams.buffer_reader expects 1 type argument, got 2"),
    ("fn f(){ s.sink(1); }", "streams.sink expects 0 arguments, got 1"),
    ("fn f(){ s.sink().read(1); }", "unknown method read"),
    ("struct One(); impl s.Reader for One {}", "missing method read for trait streams.Reader"),
    ("struct One(); impl s.Writer for One { fn write(self, text data) -> result<Self> { ok(self) } }", "bytes"),
    ("fn f(){ s.reed_chunk(1,2); }", "member of module streams"),
    ("fn f<R: s.Reader>(R x) -> result<int> { x.read(4) }", "expected `int`, found `(bytes, R)`"),
]


def reject(stage, work, code, expected):
    path = work / "bad.rv"
    path.write_text("use std streams as s;\n" + code, encoding="utf-8")
    check = subprocess.run([stage, "check", "--fast", "--lib", "--json", path],
                           text=True, capture_output=True, timeout=20)
    assert check.returncode == 1, (stage, code, check)
    issues = json.loads(check.stdout)["diagnostics"]
    if expected.startswith("did you mean"):
        assert expected in issues[0]["help"], (stage, code, issues)
    else:
        assert expected in issues[0]["message"], (stage, code, issues)
    assert issues[0]["location"]["line"] == 2, (stage, code, issues)
    assert "__rv_local_" not in check.stdout, (stage, code, issues)
    return issues


with TemporaryDirectory(prefix="RustV stream traits ") as tmp:
    work = Path(tmp)
    data = random.Random(5047).randbytes(196613)
    (work / "in.bin").write_bytes(data)
    app = work / ("transfer" + SUFFIX)
    project = work / "adapters"
    project.mkdir()
    (project / "stream.rv").write_text("""module streams;
use std streams as s;
pub struct Byte(bool done);
impl s.Reader for Byte {
    fn read(self, int size) -> result<(bytes, Self)> {
        if self.done { return ok((b"", self)); }
        ok((b"A", Byte(true)))
    }
}
pub fn wrap() -> result<s.BufferedReader<Byte>> { s.buffer_reader(Byte(false), 8) }
""", encoding="utf-8")
    (project / "main.rv").write_text("""use local streams as own;
use std streams;
use std bytes;
fn text_of<R>(R reader) -> result<text> where R: streams.Reader {
    let copy_result = streams.transfer(reader, streams.sink())?;
    ok(bytes.utf8_lossy(streams.contents(copy_result.output)))
}
fn position() -> int { print("offset"); 1 }
fn payload() -> bytes { print("data"); b"ZBC" }
fn main() -> result<unit> {
    let value = streams.Memory(offset: position(), data: payload());
    let (part, _) = streams.read_chunk::<streams.Memory>(value, 1)?;
    let original = streams.Memory::{ data: b"BC", offset: 0 };
    let (first, _) = original.read(1)?;
    if part != first { return err("named constructor"); }
    print(text_of(own.wrap()?)? + bytes.utf8_lossy(part));
    ok(())
}
""", encoding="utf-8")
    for stage in STAGES:
        subprocess.run([stage, "build", ROOT / "tests/stream_traits.rv", "-o", app],
                       check=True, timeout=120)
        assert subprocess.check_output([app], cwd=work, text=True, timeout=60) == "528 buffered transfers\n"
        assert (work / "out.bin").read_bytes() == data
        (work / "out.bin").unlink()
        assert run(work, project, stage) == "offset\ndata\nAB\n"
    for code, message in BAD:
        rows = [reject(driver, work, code, message) for driver in STAGES]
        assert all(item == rows[0] for item in rows), (code, rows)
    run_reference(STAGES[-1], work, "streams", {
        "Read a header and copy the body": "v1:hello\n",
        "Write a custom reader and writer": "4 bytes\n",
        "Copy a staged file": "5 saved\n",
        "Resume from saved memory state": "before >cdef\n",
    })
print(f"528 boundary cases, custom streams, {len(data)} file bytes, {len(BAD)} errors and all stream examples passed")
