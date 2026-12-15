# SPDX-License-Identifier: GPL-3.0-only
"""The SDK and all bootstraps can include generated code in a named module."""
import subprocess
import tempfile
from pathlib import Path

from module_examples import STAGES, SUFFIX

SOURCE = """
use host;
struct Reading(int level);
impl Reading {
    fn offset(self, int value = 1) -> int { self.level + value }
}
fn read(int x) -> int {
    let item = Reading(x);
    item.offset(value: host.delta()) + item.offset()
}
"""
HOST = """
#![forbid(unsafe_code)]
mod host { pub fn rv_delta() -> u64 { 8 } }
#[allow(unused, nonstandard_style)]
mod instruments { include!("device.rs"); }
fn main() { assert_eq!(instruments::rv_measure(4), 17); }
"""

with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    lib = work / "lib.rv"
    lib.write_text(SOURCE, encoding="utf-8")
    entry = work / "entry.rv"
    entry.write_text("fn measure(int n) -> int { read(n) }", encoding="utf-8")
    generated = work / "device.rs"
    outputs = []
    origins = []
    for i, stage in enumerate(STAGES):
        cmd = [stage, "emit-sync"]
        dest = ["-o", generated]
        for flags in (["--inline", "--slices"], ["--slices", "--inline"], ["--inline", "--inline"]):
            error = subprocess.run([*cmd, *flags, lib, *dest], capture_output=True, text=True)
            assert error.returncode and ("cannot be combined" in error.stderr or
                                         "duplicate emit-sync option" in error.stderr), error
        flags = ["--source-map", "--inline"]
        if i % 2:
            flags.reverse()
        rows = subprocess.check_output([*cmd, *flags, lib, *dest], text=True)
        origins.append(rows)
        data = generated.read_bytes()
        assert rows.strip()
        for row in rows.splitlines():
            a, b, x, y = map(int, row.split())
            assert 0 <= a <= b <= len(data) and 0 <= x <= y <= len(SOURCE), row
        subprocess.run([*cmd, "--inline", lib, *dest], check=True)
        assert generated.read_bytes() == data
        inputs = [entry, lib] if i % 2 else [lib, entry]
        subprocess.run([*cmd, "--inline", *inputs, *dest], check=True)
        source = generated.read_bytes()
        assert b"pub mod rustv {" not in source and b"async fn " not in source
        assert b"Box::pin(" not in source
        outputs.append(source)
    assert len(set(outputs)) == len(set(origins)) == 1
    caller = work / "caller.rs"
    caller.write_text(HOST, encoding="utf-8")
    exe = work / ("caller" + SUFFIX)
    subprocess.run(["rustc", "--edition=2021", caller, "-o", exe], check=True)
    subprocess.run([exe], check=True)
print("Synchronous inline modules, host bindings and source maps passed")
