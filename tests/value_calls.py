# SPDX-License-Identifier: GPL-3.0-only
"""Compare record construction, value awaits and recursive calls across stages."""
from pathlib import Path
import subprocess
import tempfile

BUILD = Path(__file__).resolve().parents[1] / "build"
CALLER = r'''
use std text as words;
use std json;
use std math;
use std seq;
use std collections;
use std history;

fn main() -> result<unit> {
    json_reads()?;
    let visits = collections.deque([4, 5]);
    let steps = seq.unique(collections.values(visits));
    let pairs = collections.map_values(map[1 => 3], |k, v| k + v);
    if collections.changes(pairs, map[1 => 4]) != [] { return err("map callback"); }
    if seq.cycle_at(steps, 2) != some(4) { return err("wrong turn"); }
    if history.can_undo(history.start(steps, 4)) { return err("unexpected history"); }
    if seq.map(steps, |n| n + 2) != [6, 7] { return err("callback"); }
    let mut table = map<text,int>();
    put(table, "answer", 42);
    let n = option_unwrap_or(map_get(table, "answer"), 0);
    let first = Row(words.trim("  east  "), n);
    let next = apply(first, transform);
    let generic = Pair(first, next);
    let via_callback = make(Row);
    let empty = Empty();
    spawn Empty();
    let wrapper = Pair(Pair(Empty(), empty), Pair(empty, Empty()));
    let multi = Group(first, Pair(n, via_callback.n));
    let marked = Pair(mark(7), mark(2));
    if marked.first != 7 || marked.second != 2 { return err("field order"); }
    let nested = Boxed(table, Pair(multi, multi));
    if nested.tail.first.right.second != 8 { return err("nested record"); }
    if multi.right.first != 42 { return err("generic record"); }
    print(json.encode_record(generic.second)?);
    print(via_callback.label);
    print(int_text(descend(4)));
    print(int_text(recur(4)));
    print(int_text(map_first_key(3)));
    print(int_text(map_len(table)));
    let index = field(Key(argument(n)));
    let a = list_len(index);
    let b = is_none(first.n);
    let c = is_some(index);
    let d = is_ok(first.n);
    let e = is_err(42);
    print(int_text(a.n + b.n + c.n + d.n + e.n));
    if math.real(n) != 42.0f64 { return err("number"); }
    time_wait();
    return ok(());
}
'''
HELPERS = r'''
use std json as data;
use std time;
struct Document(data.Value body, text key);

fn read_key() -> text { print("key"); return "n"; }
fn choose_key(mut fn() -> text choose) -> text { return choose(); }
fn read_doc() -> result<data.Value> {
    print("doc");
    return data.parse("{\"n\":9}");
}

fn json_reads() -> result<unit> {
    let body = data.parse("{\"n\":18446744073709551615,\"k\\\"x\":\"ok\",\"f\":false,\"x\":null,\"items\":[1.5]}")?;
    let mut doc = Document(body, "n");
    let n = option_ok_or(data.get(doc.body, doc.key), "field")?;
    if data.int(n) != some(18446744073709551615) || data.is_i64(n) { return err("number"); }
    let f = option_ok_or(data.get(doc.body, "f",), "boolean")?;
    if data.bool(f) != some(false) { return err("flag"); }
    let nothing = option_ok_or(data.get(body, "x"), "missing null")?;
    if !data.is_null(nothing) || data.get(body, "absent") != none() { return err("null"); }
    let item = option_ok_or(data.pointer(doc.body, "/items/0"), "pointer")?;
    if data.real(item) != some(1.5f64) { return err("real"); }
    let key = "k\"x";
    let value = option_ok_or(data.get(body, "k\"x"), "escaped text")?;
    if data.get(doc.body, key) != some(value) || data.text(value) != some("ok") { return err("text"); }
    let empty = data.parse("{}")?;
    doc.body = empty;
    if data.int(n) != some(18446744073709551615) { return err("snapshot"); }
    if data.get(body, read_key()) != some(n) { return err("computed key"); }
    let dynamic = option_ok_or(data.get(read_doc()?, read_key()), "computed")?;
    if data.int(dynamic) != some(9) { return err("evaluation order"); }
    // A computed key can replace the input before the lookup executes.
    let mut current = body;
    let before = data.get(current, choose_key(|| { current = empty; return key; }));
    if before != some(value) || data.get(current, key) != none() { return err("input snapshot"); }
    return ok(());
}

json sparse struct Row(text label, int n);
struct Pair<T>(T first, T second);
struct Group<T,U>(T left, Pair<U> right);
struct Empty();
struct Boxed<T>(map<text,int> table, Pair<T> tail);
fn mark(int n) -> int { print(int_text(n)); return n; }
// A parameter or field named struct must not hide the next declaration.
// The records below shadow helpers that take borrowed inputs.
fn argument(int struct) -> int { struct }
struct list_len(int n);
struct is_none(int n);
struct Key(int struct);
fn field(Key key) -> int { key.struct }
struct is_some(int n);
struct is_ok(int n);
struct is_err(int n);
fn time_wait() { time.sleep(1); }
fn make(fn(text,int) -> Row build) -> Row { return build("west", 8); }
fn apply(Row row, fn(Row) -> Row transform) -> Row { return transform(row); }
fn transform(Row row) -> Row { return Row(row.label, row.n + 1); }
fn descend(int n) -> int {
    if n == 0 { return 1; }
    return n * descend(n - 1);
}
fn recur(int n) -> int {
    if n == 0 { return 42; }
    return other(n - 1);
}
fn other(int n) -> int { return recur(n); }
// Shadow the runtime helper, using recursion to catch an unboxed call.
fn map_first_key(int n) -> int {
    if n == 0 { return n; }
    return 1 + map_first_key(n - 1);
}
'''

with tempfile.TemporaryDirectory(prefix="value calls ") as directory:
    work = Path(directory)
    first = work / "a.rv"
    second = work / "z.rv"
    first.write_text(CALLER)
    second.write_text(HELPERS)
    output = work / "module.rs"
    binary = work / "test"
    expected = None
    for stage in range(3):
        driver = BUILD / f"rustv{stage}"
        for sources in ([first, second], [second, first]):
            subprocess.run([driver, "emit-module", *sources, "-o", output], check=True)
            module = output.read_text()
            assert expected in (None, module), stage
            expected = module
            value = "rustv_modules::json::Value"
            for operation in ("as_str", "as_f64", "as_u64", "as_bool", "is_i64", "is_null", "pointer"):
                assert f"{value}::{operation}(&p_" in module, (stage, operation)
            assert f"{value}::get(&p_doc.p_body, String::as_str(&p_doc.p_key)).cloned()" in module
            assert r'::get(&p_body, "k\"x").cloned()' in module
            assert "Clone::clone(&p_doc.p_body)" not in module
            assert module.count("rustv_modules::json::rv_get(") == 3
            for name in ("rv_Row", "rv_Pair", "rv_Empty", "rv_Group", "rv_list_len",
                         "rv_is_none", "rv_is_some", "rv_is_ok", "rv_is_err"):
                assert f"({name} {{ " in module, (stage, name)
                assert f"pub async fn {name}" in module, (stage, name)
                assert f"Box::pin({name}(" not in module, (stage, name)
            assert "let child = rv_Empty();" in module
            assert "(rv_Pair { p_first: (rv_Pair { p_first: " in module
            for name in ("rustv_modules::text::rv_trim", "rustv_modules::seq::rv_unique",
                         "rustv_modules::seq::rv_cycle_at", "rustv_modules::collections::rv_deque",
                         "rustv_modules::collections::rv_values", "rustv_modules::history::rv_start",
                         "rustv_modules::history::rv_can_undo", "rustv_modules::collections::rv_changes",
                         "rustv_modules::json::rv_encode_record", "rustv_modules::math::rv_real",
                         "RvRead::rv_int_text", "rv_map_get", "rv_map_len", "rv_option_unwrap_or"):
                assert f"{name}(" in module and f"Box::pin({name}(" not in module, (stage, name)
            for name in ("rustv_modules::seq::rv_map", "rustv_modules::collections::rv_map_values",
                         "rv_descend", "rv_recur", "rv_other", "p_transform", "p_build",
                         "rv_map_first_key", "rustv_modules::time::rv_sleep"):
                assert f"Box::pin({name}(" in module, (stage, name)
        subprocess.run([driver, "build", "--sdk-only", first, second, "-o", binary], check=True)
        assert subprocess.check_output([binary], timeout=10).splitlines() == [
            b'key', b'doc', b'key', b'7', b'2', b'{"label":"east","n":43}', b'west', b'24', b'42', b'3', b'1', b'210'
        ]

print("All three stages agree on value calls, callbacks and recursion")
