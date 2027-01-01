# SPDX-License-Identifier: GPL-3.0-only
"""Bounded future layouts, independent of file order and bootstrap stage."""
from pathlib import Path
import re
import subprocess
import tempfile

from module_examples import ROOT, STAGES, SUFFIX

MAIN = """
fn main() -> result<unit> {
    let n = total(2);
    spawn twice(7);
    let op: fn(int) -> int = twice;
    if op(4) != 8 || branch(3, true) != 7 || branch(3, false) != 6 {
        return err("entry selection");
    }
    if tagged(second: mark(4), first: mark(2)) != 24 { return err("named arguments"); }
    if pause(7) != 7 || after(6) != 6 || ratio(9.0) != 4.5 { return err("suspension"); }
    if n != 11 || depth4(2) != 11 || depth5(2) != 11 { return err("direct"); }
    if left(3) != 3 || self_call(4) != 4 || map_len(3) != 3 { return err("cycle"); }
    if via(3) != 5 || indirect(3, twice) != 6 { return err("callback"); }
    if shift_word(128u8) != 0u8 || word_pair(-12i16) != (-24i16, false) { return err("width"); }
    if plus_number(3, 5) != 8 || flip_sign(1i64) != -1i64 || identity_float(1.5) != 1.5 {
        return err("numeric bounds");
    }
    if tuple_input((7, true)) != 7 || unused_type::<u32>(9) != 9 ||
       mixed(8, "text") != 8 || generic_pause(4u8) != 4u8 { return err("forwarding"); }
    if text_field(3).1 != "kept" || outer(8).1.0 != 8 { return err("aggregate"); }
    if defaulted() != 6 || generic(5) != 5 { return err("arguments"); }
    if loop_read([1, 2, 3]) != 6 { return err("loop"); }
    if maybe(2) != some(2) || maybe(0) != none() || checked(2)? != 2 ||
       is_ok(checked(0)) || nested(2) != 0 || flipped(0) != ~1 {
        return err("constructor calls");
    }
    if large(1) != 1 || wide(2) != 64 { return err("size"); }
    if read_meter(5) != 5 || scale_meter(4) != 13 || indirect_meter(6) != 6 ||
       Meter(5).value_now() != 5 || Meter(4).adjust(3) != 13 ||
       Meter(6).adjust(2, 4) != 16 || Meter(7).adjust(by: 2, scale: 3) != 23 {
        return err("immediate method");
    }
    if Meter(9).increase(3, 2) != 15 || Meter(9).decrease(step: 2, n: 3) != 3 {
        return err("shared method signature");
    }
    if meter(mark(5)).adjust(by: mark(9), scale: mark(2)) != 19 ||
       Meter(6).delayed() != 8 || Meter(2).wait_for_me() != 2 ||
       Meter(4).apply(twice) != 8 || through_trait(Meter(8)) != 8 {
        return err("method dispatch");
    }
    let read = |x| x.value_now();
    if read(Meter(9)) != 9 { return err("pending receiver"); }
    print("ok");
    ok(())
}
fn branch(mut int n, bool more) -> int {
    n = twice(n);
    if more { return n + 1; }
    n
}
fn mark(int n) -> int { print(int_text(n)); n }
fn tagged(int first, int second) -> int { first * 10 + second }
fn pause(int n) -> int { sleep(1); n }
fn after(int n) -> int { pause(n) }
fn ratio(f32 n) -> f32 { n / 2.0 }
fn depth5(int n) -> int { depth4(n) }
fn depth4(int n) -> int { depth3(n) }
fn total(int n) -> int { twice(n) + twice(n + 1) + 1 }
fn left(int n) -> int { if n == 0 { return 0; } 1 + right(n - 1) }
fn wide(int n) -> int { WIDE }
fn large(int n) -> int { LARGE n }
"""

HELPERS = """
struct Meter(int n);
impl Meter {
    fn value_now(self) -> int { self.n }
    fn increase(self, int n, int step) -> int { self.n + n * step }
    fn decrease(self, int n, int step) -> int { self.n - n * step }
    fn adjust(self, int scale, int by = 1) -> int { self.n * scale + by }
    fn delayed(self, int by = pause(2)) -> int { self.n + by }
    fn wait_for_me(self) -> int { pause(self.n) }
    fn apply(self, fn(int) -> int callback) -> int { callback(self.n) }
}
trait Reading { fn read_back(self) -> int; }
impl Reading for Meter { fn read_back(self) -> int { self.n } }
fn through_trait<T: Reading>(T item) -> int { item.read_back() }
fn meter(int n) -> Meter { Meter(n) }
fn read_meter(int n) -> int { return Meter(n).value_now(); }
fn scale_meter(int n) -> int { Meter(n).adjust(3) }
fn indirect_meter(int n) -> int { Meter(pause(n)).value_now() }
fn depth3(int n) -> int { total(n) }
fn maybe(int x) -> option<int> { if x == 0 { none() } else { some(x) } }
fn checked(int x) -> result<int> { if x == 0 { err("empty") } else { ok(x) } }
fn nested(int x) -> int {
    if x == 0 { return 0; }
    if let some(value) = some(nested(x - 1)) { return value; }
    1
}
fn flipped(int x) -> int { ~(x + 1) }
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
fn shift_word<T: integer>(mut T n) -> T {
    n = n << 1;
    n
}
fn word_pair<T: integer>(T n) -> (T, bool) { (shift_word(n), n == ~n) }
fn plus_number<T: number>(T a, T b) -> T { a + b }
fn flip_sign<T: signed>(T n) -> T { -n }
fn identity_float<T: float>(T n) -> T { n }
fn unused_type<T: integer>(int n) -> int { n }
fn generic_pause<T: integer>(T n) -> T { sleep(1); n }
fn mixed<T: integer, A>(T n, A item) -> T { n }
fn tuple_input((int, bool) a) -> int { if a.1 { a.0 } else { 0 } }
fn text_field(int a) -> (int, text) { (a, "kept") }
fn outer(int a) -> (int, (int, int)) { (a, (a, a)) }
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
        # Exercise the same helpers as the generated RustV trials. The
        # eight-field tuple fits the signature limit. The nine-field
        # tuple needs the asynchronous entry.
        contracts = ROOT / "tests/contracts"
        subprocess.run([stage, "emit-module", contracts / "support.rv",
                        contracts / "language/generics.rv", "-o", result], check=True, timeout=60)
        code = result.read_text(encoding="utf-8")
        for name in ("select", "flip", "pick"):
            assert f"pub fn __scalar_rv_contract_{name}<" in code, (stage, name)
            assert f"Box::pin(rv_contract_{name}::<" in code, (stage, name)
        assert "__scalar_rv_contract_eight(" in code, stage
        assert "__scalar_rv_contract_nine" not in code, stage
        assert re.search(r"rv_contract_nine\(.*?\)\.await", code), stage
        for sources in [(first, second), (second, first)]:
            subprocess.run([stage, "emit-module", *sources, "-o", result], check=True)
            code = result.read_text(encoding="utf-8")
            for name in ("shift_word", "word_pair", "plus_number", "identity_float", "flip_sign", "unused_type"):
                assert f"pub fn __scalar_rv_{name}<" in code, (stage, name)
                assert f"pub async fn rv_{name}<" in code, (stage, name)
            assert "__scalar_rv_unused_type::<rv_T>(p_n)" in code
            assert "__scalar_rv_word_pair(" in code
            assert "pub fn __scalar_rv_tuple_input(" in code
            for name in ("generic", "generic_pause", "mixed", "text_field", "outer"):
                assert not re.search(rf"__scalar_rv_{name}\b", code), name
            assert "fn __scalar_rv_branch(mut p_n:" in code
            assert "pub async fn rv_branch(p_n:" in code
            assert "pub async fn rv_branch(mut p_n:" not in code
            assert expected.setdefault(sources, code) == code, stage
            assert "pub async fn rv_value_now(self," in code
            # A cache hit still supplies both the hidden body and the async relay.
            for name in ("increase", "decrease"):
                assert f"pub fn __scalar_rv_{name}(self,p_n: u64,p_step: u64)" in code, stage
                assert f"self.__scalar_rv_{name}(p_n,p_step)" in code, stage
            assert "pub fn __scalar_rv_read_meter(" in code
            assert "pub fn __scalar_rv_scale_meter(" in code
            assert "pub fn __scalar_rv_indirect_meter(" not in code
            assert "pub async fn __defaults_rv_adjust(" in code
            assert ".__scalar_rv_adjust(__arg_0,None)" in code
            assert ".__scalar_rv_adjust(2u64,Some(4u64))" in code
            assert "(__receiver).__scalar_rv_adjust(" in code
            assert ".__scalar_rv_value_now()" in code and ".rv_value_now()" in code
            for name in ("delayed", "wait_for_me", "apply", "read_back"):
                assert f"__scalar_rv_{name}(" not in code, name
            for name in ("twice", "total", "depth3", "depth4", "branch", "ratio", "tagged"):
                assert f"pub fn __scalar_rv_{name}(" in code and f"pub async fn rv_{name}(" in code
            # Direct arithmetic skips construction and polling of a future.
            # A spawned call and a stored reference still obtain a future.
            assert "__scalar_rv_twice(p_n)" in code and "__scalar_rv_total(2u64)" in code
            assert "let child = rv_twice(7u64)" in code
            # Only the stored reference boxes the callee's future. A direct
            # call still uses the scalar entry without an intermediate future.
            stored = "Box::pin(rv_twice(arg0))"
            assert code.count(stored) == 1 and "rv_twice(arg0).await" not in code
            ordinary = code.replace(stored, "")
            for name in ("generic", "pause", "after", "mark", "left", "right", "defaulted",
                         "self_call", "indirect", "loop_read", "depth5", "wide"):
                assert f"__scalar_rv_{name}(" not in code, name
            for name in ("twice", "total", "depth3", "depth4", "generic", "maybe", "checked", "flipped"):
                assert f"rv_{name}(" in code and f"Box::pin(rv_{name}(" not in ordinary, (stage, name)
            for name in ("left", "right", "self_call", "map_len", "nested", "depth5", "indirect", "via",
                         "loop_read", "large", "wide", "__defaults_rv_defaulted"):
                prefix = "" if name.startswith("_") else "rv_"
                assert f"Box::pin({prefix}{name}(" in code, (stage, name)
        subprocess.run([stage, "build", "-O", first, second, "-o", app], check=True)
        assert subprocess.check_output([app], timeout=10).splitlines() == [b"4", b"2", b"5", b"9", b"2", b"ok"], stage
print("Direct scalar trees, async entry points, indirect calls and recursive futures passed")
