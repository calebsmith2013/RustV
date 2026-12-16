# SPDX-License-Identifier: GPL-3.0-only
"""A declaration's type parameters are distinct from inferred arguments at calls."""
from pathlib import Path
import os
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


def reject(work, source, *errors, native=False):
    src = work / "bad.rv"
    src.write_text(source + "\nfn main() {}\n", encoding="utf-8")
    reports = set()
    modes = [["check", "--fast"], ["check"], ["emit-module"]]
    if not native:
        modes.append(["emit-sync"])
    for stage in STAGES:
        for mode in modes:
            command = [stage, *mode, src]
            if mode[0].startswith("emit"):
                command.extend(["-o", src.with_suffix(".rs")])
            got = subprocess.run(command, text=True, capture_output=True, timeout=25,
                                 env=dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0"))
            assert got.returncode and "panicked" not in got.stderr, (command, got)
            assert "$param" not in got.stderr and "rv_" not in got.stderr, got
            for message in errors:
                assert message in got.stderr, (command, message, got.stderr)
            reports.add(got.stderr)
    assert len(reports) == 1, reports


with TemporaryDirectory(prefix="RustV generic bodies ") as tmp:
    work = Path(tmp)
    program(work, ROOT / "tests/generic_bodies.rv", "generic bodies ok\n")
    reject(work, """fn first<T: eq>(T item) -> bool { item == item }
fn second<T>(T item) -> bool { item == item }
""", "declare `T: eq`")
    reject(work, """fn constant<T>(T item) -> T { 9 }
fn exchange<A, B>(A x, B y) -> A { y }
fn defaulted<V>(V value = false) -> V { value }
fn annotated<W>(W item) { let bad: list<W> = ["hi"]; }
fn apply<T, U>(T x, fn(T) -> U visit) -> T { visit(x) }
""", "expected `T`, found `int`", "expected `A`, found `B`", "expected `V`, found `bool`",
           "expected `W`, found `text`", "expected `T`, found `U`")
    reject(work, """fn needed<T: show>(T item) -> text { f"{item}" }
fn forward<A>(A x) -> text { needed(x) }
fn order<B: eq>(B x, B y) -> bool { x < y }
fn plus<C>(C x) -> C { x + x }
fn same<D>(D x, D y) -> bool { x == y }
fn scale<E: add>(E x) -> E { x * x }
fn label<F: number>(F x) -> text { f"{x}" }
""", "declare `A: show`", "declare `B: ord`", "declare `C: add`", "declare `D: eq`",
           "declare `E: number`", "declare `F: number + show`")
    reject(work, 'fn sign<T: number>(T value) -> text { f"{value:+}" }', "declare `T: number + show`")
    reject(work, 'fn sign<T: show>(T value) -> text { f"{value:+}" }', "declare `T: show + number`")
    reject(work, """struct Boxed<T>(T value);
impl<V> Boxed<V> { fn bad(self) -> V { false } }
trait Wrong { fn copy(self) -> Self { "text" } }
fn bad<U>(U value) -> int { value.cost }
""", "expected `V`, found `bool`", "expected `Self`, found `text`", "type parameter U has no field cost")
    reject(work, "struct X<T>(T x); impl<T> X<T> { fn a<T>(self, T y) {} }", "hides an enclosing type parameter")
    reject(work, """trait Size { fn size(self) -> int; }
struct A();
impl Size for A { fn size(self) -> int { 1 } }
fn bad<T>(T x) -> int { x.size() }
""", "no bound on T provides method size")
    reject(work, """trait Size { fn size(self) -> int; }
fn needed<T: Size>(T val) -> int { val.size() }
fn bad<T>(T val) -> int { needed(val) }
fn compare<T: eq>(T value) {}
fn wrong<U>(U value) { compare([some(value)]); }
""", "declare `T: Size`", "declare `U: eq`")
    reject(work, "use std json; fn read<T>(text s) -> result<T> { json.decode(s) }",
           "declare `T: json`", native=True)
print("Rigid generic parameters, bound implications, annotations, defaults and forwarding passed")
