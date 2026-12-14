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

fn main() -> result<unit> {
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
use std json;
use std time;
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
            for name in ("rv_Row", "rv_Pair", "rv_Empty", "rv_Group", "rv_list_len",
                         "rv_is_none", "rv_is_some", "rv_is_ok", "rv_is_err"):
                assert f"({name} {{ " in module, (stage, name)
                assert f"pub async fn {name}" in module, (stage, name)
                assert f"Box::pin({name}(" not in module, (stage, name)
            assert "let child = rv_Empty();" in module
            assert "(rv_Pair { p_first: (rv_Pair { p_first: " in module
            for name in ("rustv_modules::text::rv_trim",
                         "rustv_modules::json::rv_encode_record", "rustv_modules::math::rv_real",
                         "rv_int_text", "rv_map_get", "rv_map_len", "rv_option_unwrap_or"):
                assert f"{name}(" in module and f"Box::pin({name}(" not in module, (stage, name)
            for name in ("rv_descend", "rv_recur", "rv_other", "p_transform", "p_build",
                         "rv_map_first_key", "rustv_modules::time::rv_sleep"):
                assert f"Box::pin({name}(" in module, (stage, name)
        subprocess.run([driver, "build", "--sdk-only", first, second, "-o", binary], check=True)
        assert subprocess.check_output([binary], timeout=10).splitlines() == [
            b'7', b'2', b'{"label":"east","n":43}', b'west', b'24', b'42', b'3', b'1', b'210'
        ]

print("All three stages agree on value calls, callbacks and recursion")
