# SPDX-License-Identifier: GPL-3.0-only
"""Bounded future layouts, independent of file order and bootstrap stage."""
from pathlib import Path
import subprocess
import tempfile

from module_examples import STAGES, SUFFIX

MAIN = """
fn main() -> result<unit> {
    let n = total(2);
    if n != 11 || depth4(2) != 11 || depth5(2) != 11 { return err("direct"); }
    if left(3) != 3 || self_call(4) != 4 || map_len(3) != 3 { return err("cycle"); }
    if via(3) != 5 || indirect(3, twice) != 6 { return err("callback"); }
    if defaulted() != 6 || generic(5) != 5 { return err("arguments"); }
    if loop_read([1, 2, 3]) != 6 { return err("loop"); }
    if large(1) != 1 || wide(2) != 64 { return err("size"); }
    print("ok");
    ok(())
}
fn depth5(int n) -> int { depth4(n) }
fn depth4(int n) -> int { depth3(n) }
fn total(int n) -> int { twice(n) + twice(n + 1) + 1 }
fn left(int n) -> int { if n == 0 { return 0; } 1 + right(n - 1) }
fn wide(int n) -> int { WIDE }
fn large(int n) -> int { LARGE n }
"""

HELPERS = """
fn depth3(int n) -> int { total(n) }
fn twice(int x) -> int { (x + (x & 255)) }
fn right(int n) -> int { if n == 0 { return 0; } 1 + left(n - 1) }
fn self_call(int n) -> int {
    if n == 0 { return 0; }
    (1 + (self_call(n - 1)))
}
fn map_len(int n) -> int {
    if n == 0 { return 0; }
    1 + map_len(n - 1)
}
fn defaulted(int n = 3) -> int { twice(n) }
fn generic<T>(T n) -> T { n }
fn indirect(int n, fn(int) -> int callback) -> int { callback(n) }
fn via(int n) -> int { indirect(n, |x| x + 2) }
fn loop_read(list<int> values) -> int {
    let mut sum = 0;
    for value in values { sum += value; }
    sum
}
"""

with tempfile.TemporaryDirectory(prefix="direct calls ") as folder:
    work = Path(folder)
    first, second = work / "use.rv", work / "defs.rv"
    first.write_text(MAIN.replace("WIDE", " + ".join(["twice(n)"] * 16)).replace(
        "LARGE", " ".join(f"let v{i} = {i};" for i in range(30))), encoding="utf-8")
    second.write_text(HELPERS, encoding="utf-8")
    result = work / "calls.rs"
    app = work / ("calls" + SUFFIX)
    expected = {}
    for stage in STAGES:
        for sources in [(first, second), (second, first)]:
            subprocess.run([stage, "emit-module", *sources, "-o", result], check=True)
            code = result.read_text(encoding="utf-8")
            assert expected.setdefault(sources, code) == code, stage
            for name in ("twice", "total", "depth3", "depth4", "generic"):
                assert f"rv_{name}(" in code and f"Box::pin(rv_{name}(" not in code, (stage, name)
            for name in ("left", "right", "self_call", "map_len", "depth5", "indirect", "via",
                         "loop_read", "large", "wide", "__defaults_rv_defaulted"):
                prefix = "" if name.startswith("_") else "rv_"
                assert f"Box::pin({prefix}{name}(" in code, (stage, name)
        subprocess.run([stage, "build", "-O", first, second, "-o", app], check=True)
        assert subprocess.check_output([app], timeout=10).strip() == b"ok", stage
print("Direct grouped calls and bounded forward chains retain boxes for cycles and indirect calls")
