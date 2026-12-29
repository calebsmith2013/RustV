# SPDX-License-Identifier: GPL-3.0-only
"""Typed host definitions use RustV's normal call checker and stay crate-private."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

from module_examples import ROOT, STAGES, SUFFIX


BINDINGS = """host fn sum(int a, int b) -> int;
host fn duplicate<T: eq>(T value) -> T;
host fn twice(int x, fn(int) -> int op) -> int;
host fn advance(mut fn(int) -> int step) -> int;
host fn empty<T>() -> option<T>;
host fn unused() -> bool;
"""
CODE = """fn measure(int base) -> int {
    let zero = empty::<int>();
    let start = duplicate(base);
    let mut count = twice(start, |n| sum(b: 1, a: n));
    advance(|n| { count = sum(count, n); count })
}
fn increment() -> fn(int) -> int { |n| sum(n, 1) }
"""
RUST = """
#![forbid(unsafe_code)]
#![allow(unused, nonstandard_style)]
mod host {
    pub(crate) fn rv_sum(a: u64, b: u64) -> u64 { a + b }
    pub(crate) fn rv_duplicate<T>(value: T) -> T { value }
    pub(crate) fn rv_empty<T>() -> Option<T> { None }
    pub(crate) fn rv_twice(x: u64, op: impl Fn(u64) -> u64) -> u64 { op(op(x)) }
    pub(crate) fn rv_advance(mut step: impl FnMut(u64) -> u64) -> u64 { step(1); step(2) }
    pub(crate) fn rv_unused() -> bool { true }
}
"""
ASYNC = """
fn main() {
    use std::future::Future;
    use std::task::{Context, Poll, Waker};
    let mut result = std::pin::pin!(device::rv_measure(40));
    assert_eq!(result.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(45));
    let mut future = std::pin::pin!(async {
        let value: RvFunction<(u64,), u64> = device::rv_increment().await;
        assert_eq!(value.rv_call((3,)).await, 4);
        device::rv_advance(RvDirect(async |(n,)| n + 1)).await
    });
    assert_eq!(future.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(3));
}
"""
BAD = [
    ("host fn main();", "cannot declare main"),
    ("use std stats; fn fused() { let y = stats.fused(2f64, 3f64, 4f64); }", "unknown stats operation"),
    ("use std stats; fn partial() { let s = stats.add_partial(stats.series(), 1f64); }", "unknown stats operation"),
    ("host fn delta() -> int { 1 }", "expected"),
    ("host fn one(int x = 1);", "parameter defaults"),
    ("host fn get(int n); fn get() {}", "duplicate"),
    ("host fn load(int n); fn f() { load(); }", "argument"),
    ('host fn load(int n); fn f() { load("1"); }', "int"),
    ("host fn eq_value<T: ord>(T n); fn f() { eq_value(1f64); }", "ord"),
    ("host fn get() -> text; fn f() -> bool { get() }", "bool"),
]


def fast(stage, sources, works=True):
    result = subprocess.run([stage, "check", "--fast", "--lib", "--json", *sources],
                            env=dict(os.environ, PATH=""), text=True, capture_output=True, timeout=40)
    assert result.returncode == (0 if works else 1), result
    answer = json.loads(result.stdout)
    assert answer["ok"] == works, answer
    return answer["diagnostics"]


def verify_host(work, mode, single):
    rust = work / "caller.rs"
    exe = work / ("program" + SUFFIX)
    host = RUST
    if mode == "async":
        host = host.replace("pub(crate) fn", "pub(crate) async fn").replace("impl Fn(", "impl AsyncFn(")
        host = host.replace("op(op(x))", "op(op(x).await).await")
        host = host.replace("impl FnMut(", "impl AsyncFnMut(")
        host = host.replace("step(1); step(2)", "step(1).await; step(2).await")
        with (work / "callbacks.rs").open("wb") as output:
            subprocess.run([ROOT / ("build/rustv-import" + SUFFIX), "--project", "lower",
                            ROOT / "stdlib/runtime/callbacks.rv"], check=True, stdout=output)
        host += '#[macro_use] mod callbacks; use callbacks::*;\n'
        host += 'mod device { use super::*; include!("device.rs"); }\n' + ASYNC
    else:
        wrapper = 'include!("device.rs");'
        if mode == "inline":
            wrapper = "mod rustv { " + wrapper + " }"
        host += wrapper + "\nfn main() { assert_eq!(rustv::rv_measure(40), 45); }\n"
    rust.write_text(host, encoding="utf-8")
    cmd = ["rustc", "--edition=2024", rust, "-o", exe]
    subprocess.run(cmd, check=True, timeout=90)
    subprocess.run([exe], check=True, timeout=15)
    if not single:
        # Check even a declaration never called from RustV.
        rust.write_text(host.replace("-> bool { true }", "-> u64 { 0 }"), encoding="utf-8")
        bad = subprocess.run([*cmd, "--emit=metadata"], capture_output=True, text=True, timeout=90)
        assert bad.returncode and "E0308" in bad.stderr and "bool" in bad.stderr, bad


def host_types(work, bindings, source, generated):
    """Resolve opaque handles through the same module as their typed operations."""
    declarations = """use host;
host fn open(int id) -> host.Handle;
host fn close(host.Handle item) -> int;
"""
    body = """use host;
fn read(host.Handle item) -> int {
    let second = open(host.value(item));
    close(second)
}
"""
    caller = """
#![forbid(unsafe_code)]
#![allow(unused, nonstandard_style)]
mod host {
    #[derive(Clone)]
    pub struct Handle(pub u64);
    pub async fn rv_open(id: u64) -> Handle { Handle(id + 1) }
    pub async fn rv_value(item: Handle) -> u64 { item.0 }
    pub async fn rv_close(item: Handle) -> u64 { item.0 }
}
mod device { use super::host; include!("device.rs"); }
fn main() {
    use std::future::Future;
    use std::task::{Context, Poll, Waker};
    let mut result = std::pin::pin!(device::rv_read(host::Handle(41)));
    assert_eq!(result.as_mut().poll(&mut Context::from_waker(Waker::noop())), Poll::Ready(42));
}
"""
    for single in (True, False):
        bindings.write_text(declarations, encoding="utf-8")
        files = [source] if single else [bindings, source]
        source.write_text(declarations + body.removeprefix("use host;\n") if single else body,
                          encoding="utf-8")
        outputs = []
        for stage in STAGES:
            fast(stage, files)
            subprocess.run([stage, "emit-module", *files, "-o", generated], check=True, timeout=45)
            outputs.append(generated.read_bytes())
        assert len(set(outputs)) == 1 and b"host::Handle" in outputs[0]
        rust = work / "opaque.rs"
        exe = work / ("opaque" + SUFFIX)
        rust.write_text(caller, encoding="utf-8")
        subprocess.run(["rustc", "--edition=2024", rust, "-o", exe], check=True, timeout=90)
        subprocess.run([exe], check=True, timeout=15)
    for stage in STAGES:
        source.write_text("use host; use host;", encoding="utf-8")
        assert "duplicate host import" in fast(stage, [source], False)[0]["message"]
        source.write_text("fn get(host.Handle item) {}", encoding="utf-8")
        assert "unknown type module" in fast(stage, [source], False)[0]["message"]
        source.write_text("use host; fn main() {}", encoding="utf-8")
        for command in (["check", "--fast", source], ["check", source], ["emit-header", source, "-o", generated]):
            result = subprocess.run([stage, *command], capture_output=True, text=True, timeout=45)
            assert result.returncode == 1 and ("expected lantern" in result.stderr or
                                               "native libraries support" in result.stderr), result


with tempfile.TemporaryDirectory(prefix="RustV typed host ") as folder:
    work = Path(folder)
    bindings = work / "bindings.rv"
    source = work / "measure.rv"
    generated = work / "device.rs"
    host_types(work, bindings, source, generated)
    for stage in STAGES:
        fast(stage, [ROOT / "core/stats/stats.rv"])
        fast(stage, [ROOT / "core/stats/stats_series.rv"])
        for code, message in BAD:
            source.write_text(code, encoding="utf-8")
            errors = fast(stage, [source], False)
            assert any(message in e["message"] for e in errors), (stage, code, errors)
        source.write_text("host fn delta() -> int; fn main() { let x = delta(); }", encoding="utf-8")
        for args in (["check", "--fast", source], ["check", source], ["emit-header", source, "-o", generated]):
            result = subprocess.run([stage, *args], capture_output=True, text=True, timeout=40)
            assert result.returncode == 1 and "host fn requires" in result.stderr, result
    bindings.write_text("module tools; host fn read() -> int; pub fn get() -> int { read() }", encoding="utf-8")
    for stage in STAGES:
        source.write_text("use local tools; fn f() -> int { tools.get() }", encoding="utf-8")
        fast(stage, [bindings, source])
        subprocess.run([stage, "emit-module", bindings, source, "-o", generated], check=True, timeout=45)
        assert b"host::rv_read().await" in generated.read_bytes()
        source.write_text("use local tools; fn f() -> int { tools.read() }", encoding="utf-8")
        assert "private" in fast(stage, [bindings, source], False)[0]["message"]
    for single in (True, False):
        bindings.write_text(BINDINGS, encoding="utf-8")
        source.write_text((BINDINGS if single else "") + CODE, encoding="utf-8")
        inputs = [source] if single else [source, bindings]
        for stage in STAGES:
            fast(stage, inputs)
        for mode, flags in (("async", ["emit-module"]), ("sync", ["emit-sync"]),
                            ("inline", ["emit-sync", "--inline"])):
            outputs = []
            for stage in STAGES:
                subprocess.run([stage, *flags, *inputs, "-o", generated], check=True, timeout=45)
                encoded = generated.read_bytes()
                assert b"pub(crate) " in encoded and b"host::rv_sum" in encoded
                if not single:
                    # One file defines only host functions. Neither kind of
                    # re-export should produce an empty import group.
                    for index in (0, 1):
                        assert f"use self::source_{index}::{{}};".encode() not in encoded
                    assert b"pub(crate) use self::source_" in encoded
                    assert b"pub use self::source_" in encoded
                outputs.append(encoded)
            assert len(set(outputs)) == 1, (single, mode)
            verify_host(work, mode, single)
print("Checked host declarations, private wrappers, generic calls, callbacks and host signature mismatches")
