# SPDX-License-Identifier: GPL-3.0-only
"""Check references to functions across module, generic and callback boundaries."""
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


def rejected(work, snippet, required, *, standalone=False):
    path = work / "rejected.rv"
    path.write_text("""
use std math as m;
use std seq;
fn keep<T>(T item) -> T { item }
fn apply<T>(T x, fn(T) -> T transform) -> T { transform(x) }
fn main() {
    """ + snippet + """
}
""", encoding="utf-8")
    reports = set()
    # Only standalone programs require every inferred slot to close.
    # Synchronous modules can resolve missing types through a host.
    alternate = ["check", path] if standalone else ["emit-sync", path, "-o", work / "rejected.rs"]
    for driver in STAGES:
        for mode in (["check", "--fast", path], alternate):
            report = subprocess.run([driver, *mode], capture_output=True, text=True, timeout=30,
                                    env=dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0"))
            assert report.returncode == 1 and required in report.stderr, (driver, snippet, report)
            assert "panicked" not in report.stderr and "rustv_modules" not in report.stderr, report
            reports.add(report.stderr)
    assert len(reports) == 1, reports


with TemporaryDirectory(prefix="RustV library functions ") as tmp:
    work = Path(tmp)
    source = ROOT / "tests/library_functions.rv"
    program(work, source, "library functions ok\n")
    program(work, ROOT / "tests/mutable_functions.rv", "mutable callbacks ok\n")
    # Direct calls and a single transfer need no extra handle. Keep
    # each reused parameter's allocation outside the callback and loop.
    modules = set()
    for stage in STAGES:
        module = work / "forward.rs"
        subprocess.run([stage, "emit-module", source, "-o", module], check=True, timeout=30)
        modules.add(module.read_text(encoding="utf-8"))
    assert len(modules) == 1
    code = modules.pop()
    shared = "let p_f = std::sync::Arc::new(p_f);"
    assert code.count(shared) == 5, code
    for name in ("reuse", "repeat", "forward_twice", "capture_twice", "nested_call"):
        body = code.split(f"fn rv_{name}(", 1)[1].split("{", 1)[1]
        assert body.strip().startswith(shared), (name, body[:100])

    for snippet, reason in (
        ("let f: fn(f32) -> int = m.count_ones;", "the `integer` bound requires an integer type"),
        ("let f: fn(int) -> bool = m.count_ones;", "expected `bool`, found `int`"),
        ("let f: fn(bool) -> bool = keep::<int>;", "expected `bool`, found `int`"),
        ("let f = apply(1, keep::<bool>);", "expected `int`, found `bool`"),
        ("let f = apply(1, m.rotate_left::<int>);", "found `fn(int, int) -> int`"),
        ("let f = apply(1, m.count_ones::<int, int>);", "math.count_ones expects 1 type argument"),
        ("let f = m.count_ones::<f64>;", "the `integer` bound requires an integer type"),
        ("let f = m.cout_ones;", "did you mean `count_ones`?"),
        ("let op = m.count_ones::<i64>; op();", "function value expects 1 argument"),
        ("let op = m.count_ones::<i64>; op(1);", "expected `i64`, found `int`"),
        ("let op = list_len::<int>; op([false]);", "expected `int`, found `bool`"),
    ):
        rejected(work, snippet, reason)

    for snippet, reason in (
        ("let binary = m.checked_add;", "give `binary` a concrete type"),
        ("let op = seq.map;", "cannot infer type argument 1 for this function value"),
        ("let op = keep::<_>;", "cannot infer type argument 1 for this function value"),
    ):
        rejected(work, snippet, reason, standalone=True)

    # A reference carries the target requirements even without a call.
    path = work / "async.rv"
    for body, target in (
        ("let pause = sleep;", "sleep"),
        ("call(sleep);", "sleep"),
        ("let start = lantern.run;", "lantern.run"),
        ("let sketch = lantern.sketch;", "lantern.sketch"),
    ):
        path.write_text("use lantern; fn call(fn(int) -> unit f) { f(0); } fn main() { " + body + " }",
                        encoding="utf-8")
        for stage in STAGES:
            report = subprocess.run([stage, "emit-sync", path, "-o", work / "async.rs"],
                                    capture_output=True, text=True, timeout=30)
            assert report.returncode == 1 and f"{target} needs the async runtime" in report.stderr, report

    fmt = work / "formatted.rv"
    for stage in STAGES:
        formatted = subprocess.check_output([stage, "fmt", "--stdout", source])
        fmt.write_bytes(formatted)
        assert subprocess.check_output([stage, "fmt", "--stdout", fmt]) == formatted
        subprocess.run([stage, "check", "--fast", fmt], check=True, timeout=30)

    if len(STAGES) > 1:
        # An explicitly specialized callback can still be borrowed without
        # storing an Arc or linking a task runtime on a freestanding host.
        path = work / "bare.rv"
        path.write_text("""
use native;
use std math as m;
fn read<T>(T x, fn(T) -> int convert) -> int { convert(x) }
export fn count(i64 x) -> int { read(x, m.count_ones::<i64>) }
""", encoding="utf-8")
        emitted = set()
        for stage in STAGES:
            dest = work / "portable.rs"
            subprocess.run([stage, "emit-sync", "--slices", path, "-o", dest], check=True, timeout=60)
            emitted.add(dest.read_bytes())
        assert len(emitted) == 1
        (work / "bare.rs").write_text('#![no_std]\n#![forbid(unsafe_code)]\ninclude!("portable.rs");\n')
        subprocess.run(["rustc", "--edition=2021", "--crate-type=lib", "--emit=metadata",
                        "-Dwarnings", "bare.rs"], cwd=work, check=True, timeout=90)
print("Standard functions, type arguments, factory calls, stored callbacks and diagnostics passed")
