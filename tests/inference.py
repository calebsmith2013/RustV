# SPDX-License-Identifier: GPL-3.0-only
"""Semantic diagnostics must precede code generation, even with no host on PATH."""
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import STAGES, program


def check(work, source, expected, extra=None, *, sync=True):
    path = work / "input.rv"
    path.write_bytes(source.replace("\n", "\r\n").encode("utf-8"))
    sources = [path]
    if extra:
        other = work / "other.rv"
        other.write_text(extra, encoding="utf-8")
        sources.append(other)
    reports = []
    operations = ("emit-module", "emit-sync", "check") if sync else ("emit-module", "check")
    for stage in STAGES:
        for operation in operations:
            target = work / "unchanged.rs"
            target.write_text("keep", encoding="utf-8")
            command = [stage, operation, *sources]
            if operation != "check":
                command.extend(["-o", target])
            run = subprocess.run(command, capture_output=True, text=True, timeout=20,
                                 env=dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0"))
            assert run.returncode and "panicked" not in run.stderr, (command, run.stderr)
            assert target.read_text(encoding="utf-8") == "keep"
            for fragment, wanted, found in expected:
                index = source.index(fragment)
                row = 1 + source.count("\n", 0, index)
                col = index - source.rfind("\n", 0, index)
                detail = f"input.rv:{row}:{col}: error[E0308]: expected `{wanted}`, found `{found}`"
                assert detail in run.stderr, (command, detail, run.stderr)
            assert run.stderr.count("error[E0308]") == len(expected), run.stderr
            reports.append(run.stderr)
    assert len(set(reports)) == 1, reports
    return reports[0]


with TemporaryDirectory(prefix="RustV types ") as directory:
    work = Path(directory)
    errors = check(work, '''fn unused() -> int { "oops" }
fn main() {
    if false { print(f"🌙 {size(true)}"); }
    let second: bool = size(3);
    print("ok");
}''', [('"oops"', "int", "text"), ("true", "int", "bool"), ("size(3)", "bool", "int")],
                   "fn size(int n) -> int { n }")
    assert "function defined at " in errors and "other.rv:1:1" in errors
    assert "size(▶true)" in errors, errors
    check(work, '''fn choose(bool flag) -> int {
    if flag { "left" } else { 1 }
}
fn other(bool flag) -> text {
    match flag { true { return "early"; } false { 21 } }
}
fn main() {
    let words = if true { "a" } else if false { 32 } else { "b" };
    let numbers: list<int> = match false { true { [2] } false { [false] } };
    let nested: bool = if true { if false { 37 } else { true } } else { return; };
    let plain: int = (if true { ("value", 4) } else { ("other", 5) }).0;
    let wrong = match false { true { true } false { 19 } };
    let f: fn(int) -> int = |n| { if n > 0 { n } else { "oops" } };
}''', [('"left"', "int", "text"), ("21", "text", "int"), ("32", "text", "int"),
       ('[false]', "int", "bool"), ("37", "bool", "int"),
       ('(if true', "int", "text"), ("19", "bool", "int"), ('"oops"', "int", "text")])
    check(work, '''use std seq;
struct Row<T>(T data, int count);
enum Response<T> { Yes(T), No { text reason, T fallback } }
fn keep<T>(T value) -> T { value }
fn inspect(Response<int> answer, result<int, bool> res, option<(bool, text)> current) {
    let (left, right) = (42, "ok");
    let left_bad: bool = left;
    let right_bad: int = right;
    let Row::{count, data: (key, label)} = keep(Row((1, "x"), 8));
    let a: bool = key;
    let b: int = label;
    let c: text = count;
    let [head, ..tail] = [false, true] else { return; };
    let d: text = head;
    let e: int = tail[0];
    let err(failure) = res else { return; };
    let f: int = failure;
    let later = 5;
    if let some((ready, later)) = current && ready {
        let g: bool = later;
    }
    let h: int = later;
    match answer {
        Response::Yes(value) | Response::No::{fallback: value, ..} { let i: text = value; }
    }
    let out = seq.map([(true, 42)], |(bit, size)| { let j: int = bit; let k: text = size; size });
}
fn main() {}''',
        [("left;", "bool", "int"), ("right;", "int", "text"), ("key;", "bool", "int"),
         ("label;", "int", "text"), ("count;", "text", "int"), ("head;", "text", "bool"),
         ("tail[0]", "int", "bool"), ("failure;", "int", "bool"), ("later;", "bool", "text"),
         ("value;", "text", "int"), ("bit;", "int", "bool"), ("size;", "text", "int")])
    check(work, '''use std iter;
fn keep<T>(T x) -> T { x }
fn inspect() {
    let rows = [(true, "pear")];
    for i, (ready, label) in keep(rows) {
        let bad_index: text = i;
        let bad_ready: int = ready;
        let bad_label: bool = label;
    }
    let counts = map["apple" => 1];
    for k, v in keep(counts) { let a: int = k; let b: bool = v; }
    for key in map_iter_keys(counts) { let c: int = key; }
    for value in map_iter_values(counts) { let d: bool = value; }
    for letter in keep("abc") { let e: int = letter; }
    for byte in keep(b"abc") { let f: bool = byte; }
    for number in keep(set[4, 7]) { let g: bool = number; }
    for value2 in keep(iter.range(1, 4)) { let h: text = value2; }
    for signed in 1i64..=4i64 { let j: int = signed; }
    for let some(piece) in [some("part")] { let z: bool = piece; }
    let a1 = list<bool>[for n in 0..4 { n }];
    let b1 = set<int>[for word in ["oak"] { word }];
    let c1 = map<text, int>[for k2, v2 in counts { (k2, "wrong") }];
    let derived = [for x in [42] { x }];
    let u: text = derived[0];
}
fn main() {}''',
        [("i;", "text", "int"), ("ready;", "int", "bool"), ("label;", "bool", "text"),
         ("k;", "int", "text"), ("v;", "bool", "int"), ("key;", "int", "text"),
         ("value;", "bool", "int"), ("letter;", "int", "text"), ("byte;", "bool", "int"),
         ("number;", "bool", "int"), ("value2;", "text", "int"), ("signed;", "int", "i64"),
         ("piece;", "bool", "text"), ("n }", "bool", "int"), ("word }", "int", "text"),
         ('(k2, "wrong")', "int", "text"), ("derived[0]", "text", "int")])
    loops = check(work, '''use std iter as it;
fn keep<T>(T value) -> T { value }
fn unused() {
    for bad in false..true {}
    for bad in 1..=2i64 {}
    for n in keep(5) {}
    let keys = [for key in keep(map["a" => 1]) { key }];
    let add: it.Reducer<int, text> = |acc, s| "oops";
    let called: it.Mapper<bool, text> = |v| 42;
    let filtered = it.filter(it.once(true), |flag| { let f: int = flag; "no" });
    let wrong: list<bool> = it.collect(it.map(it.once("x"), |k| 10));
    let scan = it.scan(it.once(1), "", |label, n| { let b: bool = n; let c: int = label; 22 });
}
fn main() {}''', [
        ("2i64", "int", "i64"), ('"oops"', "int", "text"), ("42", "text", "int"),
        ("flag;", "int", "bool"), ('"no"', "bool", "text"), ("it.collect", "bool", "int"),
        ("n;", "bool", "int"), ("label;", "int", "text"), ("22", "text", "int"),
    ])
    assert loops.count("error[E0277]") == 3, loops
    for location, title in [
        ("4:16", "a range needs integer endpoints of the same width and sign, found `bool`"),
        ("6:14", "expected a collection or iterator after `in`, found `int`"),
        ("7:28", "a map loop needs both a key and a value binding"),
    ]:
        assert f"input.rv:{location}: error[E0277]: {title}" in loops, loops

    check(work, '''use std text as t;
use std bytes as b;
type Lines = t.Lines;
fn keep<T>(T value) -> T { value }
fn inspect(Lines lines, b.Chunks blocks) {
    for line in lines { let a: bool = line; }
    for i, part in keep(blocks) { let b1: bool = i; let b2: text = part; }
    let items = [for n in keep(t.iter_uppercase("x")) { n }];
    let wrong: list<text> = items;
    for word in t.iter_words("tea") { let c: int = word; }
    let distinct = [t.iter_words("yes"), t.iter_lines("")];
    for window in b.windows(b"abc", 2) { let d: int = window; }
    for row in b.iter_first_lines(b"x", 1) { let e: text = row; }
    for result in other() { let f: int = result; }
}
fn main() {}''', [
        ("line;", "bool", "text"), ("i;", "bool", "int"), ("part;", "text", "bytes"),
        ("items;", "text", "int"), ("word;", "int", "text"),
        ('t.iter_lines("")', "text.Words", "text.Lines"), ("window;", "int", "bytes"),
        ("row;", "text", "bytes"), ("result;", "int", "bytes"),
    ], extra='use std bytes as t; fn other() -> t.Lines { t.iter_first_lines(b"", 1) }')
    check(work, '''use std unicode as u;
fn keep<T>(T value) -> T { value }
fn main() {
    for offset, unit_text in keep(u.iter_graphemes("é")) {
        let wrong: text = offset;
        let also_wrong: int = unit_text;
    }
}''', [("offset;", "text", "int"), ("unit_text;", "int", "text")], sync=False)
    exits = check(work, '''fn takes_option(option<int> n) -> result<int> { ok(n?) }
fn takes_result() -> option<int> { some(parse_int("10")?) }
fn missing() { let a = some(42)?; }
fn keep<T>(T x) -> T { x }
fn wrong_error() -> result<int, bool> {
    let number = keep(parse_int("11"))?;
    ok(number)
}
fn exit_early(bool flag) -> int { if flag { return; } 12 }
fn step() -> int { loop { break "no"; } }
fn fallthrough() -> text { loop { break; } }
fn main() {
    let a: result<int> = try result { some(3)? };
    let b: option<int> = try option { parse_int("5")? };
    let o: option<text> = try option { 99 };
    let n: int = loop { let inner = loop { break false; }; break inner; };
    let mixed = loop { if true { break 11; } break "last"; };
    let local: result<int, int> = try result { parse_int("12")? };
    let callback: fn(int) -> text = |x| { let value = some(x)?; "ok" };
}''',
        [("?;\n    ok(number)", "bool", "text"), ("return;", "int", "unit"),
         ('"no"', "int", "text"), ("break;", "text", "unit"), ("99", "text", "int"),
         ("inner;", "int", "bool"), ('"last"', "int", "text"),
         ("? };\n    let callback", "int", "text")])
    assert exits.count("error[E0277]") == 6, exits
    for location, message in [
        ("1:53", "`?` on an option needs an option return type"),
        ("2:56", "`?` on a result needs a result return type"),
        ("3:32", "`?` on an option needs an option return type"),
        ("13:46", "try result needs a result before ?"),
        ("14:53", "try option needs an option before ?"),
        ("19:62", "`?` on an option needs an option return type"),
    ]:
        assert f"input.rv:{location}: error[E0277]: {message}" in exits, exits
    check(work, '''fn first<T>(T a, T b) -> T { a }
fn reduce<T>(list<T> items, T fallback) -> T { fallback }
fn main() {
    let value = first(4, 5);
    let bad: text = value;
    let wrong = first(true, 9);
    let nested = reduce([1, 2], "bad");
    let options: option<(bool, int)> = some((true, false));
    let mixed = [1, "two", 3];
}''', [("value;", "text", "int"), ("9)", "bool", "int"), ('"bad"', "int", "text"),
       ("some((true", "int", "bool"), ('"two"', "int", "text")])
    check(work, '''struct Gauge(int count);
impl Gauge { fn level(self, int n = "no") -> int { return false; } }
fn main() {
    if 42 { print("never"); }
    let item = Gauge(7);
    let reading = item.level(n: "high");
    let mark = match true { true if 83 { 1 } _ { 0 } };
}''', [('"no"', "int", "text"), ("false;", "int", "bool"), ("42", "bool", "int"),
       ('"high"', "int", "text"), ("83", "bool", "int")])
    check(work, '''fn nested() -> bool { 4 + 3 * 2 }
fn wrong() {
    let mut points = 3;
    points = false;
    points += "three";
}
fn check_flags() {
    let active = 4 < 8;
    if active && 7 { print("never"); }
    let mark: text = 1 + 2 * 3 < 9 && !false || 8 >= 9;
}
fn main() {
    if false { let label = "name" + 3; }
    let bits = 42i64 >> 2i64;
    let flag = !19;
    let pair = 4 * (2 + "x");
}''', [("4 + 3", "bool", "int"), ("false;", "int", "bool"), ('"three"', "int", "text"),
       ("7 {", "bool", "int"), ("1 + 2", "text", "bool"), ("3; }", "text", "int"),
       ("2i64;", "int", "i64"), ("19", "bool", "int"), ('"x"', "int", "text")])
    check(work, """fn bad() {
    let sparse = list<int>[1, false, 3];
    let flags = set<_>[true, 5];
    let lookup = map<text, int>[42 => "wrong", ..set[true]];
    let pairs = map[1 => "x", 2 => false];
    let swapped: map<int, text> = map<text, int>();
    let mut labels = list<text>();
    labels[0] = 99;
    let rows: list<_> = [("pear", 3)];
    let ripe: bool = rows[0].1;
    let hidden: _ = 3;
    let name: text = hidden;
    let wrong = set[2, ..[1, 4]];
    let updates = map<text, _>["n" => 2, "active" => true,];
}
fn main() {}
""", [
        ("false, 3", "int", "bool"), ("5]", "bool", "int"), ("42 =>", "text", "int"),
        ('"wrong"', "int", "text"), ("set[true]", "map<text, int>", "set<bool>"),
        ("false];", "text", "bool"), ("map<text, int>()", "int", "text"),
        ("99;", "text", "int"), ("rows[0]", "bool", "int"), ("hidden;", "text", "int"),
        ("[1, 4]", "set<int>", "list<int>"), ("true,];", "int", "bool"),
    ])
    check(work, """type Step<T> = fn(T) -> T;
struct Rule(Step<int> change);
fn increment(int n) -> int { n + 1 }
fn length(text s) -> int { 1 }
fn create() -> fn(int) -> int { increment }
fn via(fn(int) -> int step) -> int { step(false) }
fn returned() -> fn(int) -> int { |n| "bad output" }
fn invoke(fn(int) -> text label) -> text { label(2) }
fn call_inner(int item, fn(int) -> int step) -> int { step(item) }
fn main() {
    let op: Step<int> = increment;
    let x: bool = op(2);
    let y = op("bad input");
    let z: int = create()(true);
    let rule = Rule(increment);
    let wrong = rule.change("field");
    let take = invoke(increment);
    let skip = call_inner(1, length);
    let typed: Step<int> = |value| false;
    let ops: list<Step<int>> = [increment];
    let a = ops[0]("nested");
    let b: text = create()(42);
    let c: int = op;
    let d: bool = increment;
}
""", [
        ("false)", "int", "bool"), ('"bad output"', "int", "text"),
        ("op(2)", "bool", "int"), ('"bad input"', "int", "text"), ("true)", "int", "bool"),
        ('"field"', "int", "text"), ("increment);\n    let skip", "text", "int"),
        ("length);", "int", "text"), ("false;", "int", "bool"),
        ('"nested"', "int", "text"), ("create()(42)", "text", "int"),
        ("op;", "int", "fn(int) -> int"), ("increment;\n}", "bool", "fn(int) -> int"),
    ])
    problems = check(work, """type Rule = fn(int) -> bool;
fn id<T>(T value) -> T { value }
fn ready(int count) -> bool { count > 0 }
fn main() {
    let pred: Rule = ready;
    let a = id(pred)("bad");
    let b: text = id(pred)(3);
    let items = [pred];
    let c = id(items)[0](false);
    let d = id(pred)();
    let e = id(7)(1);
    let f: fn(Rule) -> bool = |check| check("bad body");
}""", [
        ('"bad"', "int", "text"), ("id(pred)(3)", "text", "bool"),
        ("false", "int", "bool"), ('"bad body"', "int", "text"),
    ])
    assert "error[E0057]: function value expects 1 argument, got 0" in problems, problems
    assert "error[E0618]: expected a function, found `int`" in problems, problems
    check(work, """use std seq;
fn upper(text value) -> text { value }
fn typed() -> fn(int) -> bool { |v| -> bool { return v; } }
fn main() {
    let rows: list<text> = seq.map([1, 2], |n| n + 2);
    let mismatch = seq.map([1], upper);
    let found = seq.all(["x"], |s| s);
    let callable = |s| s;
    let t: text = callable(true);
    let invalid: fn(int) -> text = |key| { key };
}""", [
        ("v;", "bool", "int"), ("seq.map([1, 2]", "text", "int"),
        ("upper);", "int", "text"), ("s);", "bool", "text"),
        ("callable(true)", "text", "bool"), ("key }", "text", "int"),
    ])
    check(work, """use std math as numbers;
use std seq;
fn mistakes() {
    let mut table = map<text, _>();
    put(table, "ok", 7);
    put(table, false, "nine");
    let x: text = option_unwrap_or(map_get(table, "ok"), 8);
    let mut items = list<_>();
    push(items, "abc");
    let y: option<bool> = list_pop(items);
    list_insert(items, "here", 9);
    print(73);
    let z = numbers.pow(3, true);
    let a: int = numbers.pow(3.0, 1.0);
    let b = seq.enumerate(false);
    let c = text_join([7], " ");
}
fn main() {}
""", [
        ('false, "nine"', "text", "bool"), ('"nine"', "int", "text"),
        ("option_unwrap_or", "text", "int"), ("list_pop", "bool", "text"),
        ('"here"', "int", "text"), ("9);", "text", "int"), ("73", "text", "int"),
        ("3, true", "f32", "int"), ("true);", "f32", "bool"),
        ("numbers.pow(3.0", "int", "f32"), ("false);", "list<_>", "bool"),
        ("[7]", "text", "int"),
    ])
    check(work, """use std iter as it;
struct Wrap<T>(T item);
impl<T> Wrap<T> {
    fn choose<A>(self, A value) -> A { value }
}
fn head<T>(list<T> values) -> T { values[0] }
fn pair<A,B>(A left, B right) -> (A,B) { (left, right) }
fn main() {
    let v = Wrap::<text>(23);
    let wrong: int = v.item;
    let invalid = v.choose::<int>(true);
    let z: bool = pair::<(int, text), _>((99, "ok"), 0).0.1;
    let x = head::<int>(["blue"]);
    let mut more = list<_>();
    push(more, head::<int>([2]));
    push(more, "more");
    let bad: option<int> = none::<text>();
    let a = err::<int>(11);
    let b: result<bool> = ok::<text>(false);
    let start = it.from_list::<int>(["one"]);
    let end: list<int> = it.collect(it.empty::<bool>());
    let fold: result<text, text> = it.try_fold::<text, int, bool>(
        it.empty::<int>(), 63, |s, n| ok(s));
    let arg = some::<int>("missing");
    let flag = err::<int, bool>("no");
    if false { let n = head::<bool>([56]); }
}
""", [
        ("23)", "text", "int"), ("v.item", "int", "text"), ("true);", "int", "bool"),
        ("pair::<", "bool", "text"), ('["blue"]', "int", "text"),
        ('"more"', "int", "text"), ("none::<", "int", "text"), ("11);", "text", "int"),
        ("ok::<", "bool", "text"), ("false);", "text", "bool"),
        ('["one"]', "int", "text"), ("it.collect", "int", "bool"),
        ("it.try_fold", "text", "bool"), ("63,", "text", "int"),
        ('"missing"', "int", "text"), ('"no"', "bool", "text"), ("[56]", "bool", "int"),
    ])
    variants = check(work, """type Size = int;
struct Row<T>(T value, Size count);
enum State<T> { Empty, Ready(T), Count(int, bool), Changed { T new_value, Row<text> label } }
enum Other { Empty }
fn wrap<T>(T item) -> State<T> { State::Ready(item) }
fn main() {
    let old = Row(1, 2);
    let a = Row::<text>::{count: false, value: 36};
    let b: Row<int> = Row::{value: "bad", count: 42};
    let count = true;
    let c = Row::{count, value: false};
    let d = Row::<bool>::{value: true, ..old};
    let e: text = Row::{value: true, count: 3}.value;
    let f = State::<text>::Ready(83);
    let g: State<bool> = State::Ready(96);
    let h: bool = State::<int>::Empty;
    let i = State::<bool>::Count("go", false);
    let j: State<bool> = State::Changed::{label: Row("ok", 6), new_value: "no"};
    let k: State<int> = wrap("type");
    let l: Other = State::<int>::Empty;
    let m: bool = State::<int>::Changed::{new_value: 1, label: Row::<text>::{count: 5, value: "ok"}};
}""", [
        ("false, value", "int", "bool"), ("36}", "text", "int"), ('"bad"', "int", "text"),
        ("count, value", "int", "bool"), ("old}", "Row<bool>", "Row<int>"),
        ("Row::{value: true", "text", "bool"), ("83", "text", "int"), ("96", "bool", "int"),
        ("State::<int>::Empty;", "bool", "State<int>"), ('"go"', "int", "text"),
        ('"no"', "bool", "text"), ("wrap(\"type", "State<int>", "State<text>"),
        ("State::<int>::Empty;\n    let m", "Other", "State<int>"),
        ("State::<int>::Changed", "bool", "State<int>"),
    ])
    assert "variant defined at " in variants and "input.rv:3:24" in variants, variants
    check(work, """use local states as st;
fn main() {
    let a: st.State<text> = st.State::Ready(45);
    let b = st.State::<int>::Done::{item: "no"};
    let c: bool = st.Row::{name: "oak"}.name;
}""", [("45", "text", "int"), ('"no"', "int", "text"), ("Row::{", "bool", "text")],
          """module states;
pub enum State<T> { Ready(T), Done { T item } }
pub struct Row(text name);
""")
    records = check(work, '''struct Label(text name, int count);
fn mistakes() {
    let mut label = Label("a", false);
    label.count = true;
    let name: bool = label.name;
    let a: text = Label("b", 5).count;
    let b = label.cout;
}
fn main() {}
''', [
        ("false", "int", "bool"), ("true", "int", "bool"),
        ("label.name", "bool", "text"), ('Label("b"', "text", "int"),
    ])
    assert "input.rv:7:19: error[E0609]: unknown field cout" in records, records
    assert "did you mean `count`?" in records, records
    check(work, """type Count = int;
type Pair<A> = (A, A);
type Cell<X> = Wrap<X>;
type Row = (text, list<Cell<int>>);
struct Wrap<T,>(T item);
struct Note(Count weight, text word);
fn wrap<T>(T value) -> Wrap<T> { Wrap(value) }
fn get(Note note) -> int { note.word }
fn convert(Cell<text> input) -> Count { input.item }
fn main() {
    let n: Count = true;
    let p: Pair<_> = ("oak", 5);
    let cell: Cell<int> = wrap(4);
    let word: text = cell.item;
    let y: bool = wrap(3).item;
    let record: Row = ("maple", [Wrap("five")]);
    let size: bool = record.1[0].item;
    let amount: Count = Note(false, "elm").weight;
    let mismatch: Cell<text> = Wrap(10);
    let wrong: option<Count> = some("wrong");
    let mut store = map<text, Cell<int>>();
    put(store, "id", Wrap(false));
}
""", [
        ("note.word", "int", "text"), ("input.item", "int", "text"), ("true;", "int", "bool"),
        ('("oak"', "text", "int"), ("cell.item", "text", "int"),
        ("wrap(3)", "bool", "int"), ('("maple"', "int", "text"),
        ("record.1[0]", "bool", "int"), ('false, "elm"', "int", "bool"),
        ("10)", "text", "int"), ('some("wrong"', "int", "text"),
        ("false));", "int", "bool"),
    ])
    local = check(work, """use local inventory as i;
fn weight(i.Item<int> item) -> text { item.value }
fn main() {
    let x: bool = i.boxed(3);
    let y: int = i.boxed("pine").value;
    let invalid = i.boxed("elm").1;
    let wrong: i.Item<bool> = "word";
    let nested: list<i.Item<text>> = [i.boxed(false)];
}
""", [
        ("item.value", "text", "int"), ("boxed(3)", "bool", "inventory.Boxed<int>"),
        ('boxed("pine")', "int", "text"), ('"word"', "inventory.Boxed<bool>", "text"),
        ("[i.boxed(false)]", "text", "bool"),
    ], """module inventory;
pub type Item<T> = Boxed<T>;
pub struct Boxed<T>(T value);
pub fn boxed<T>(T value) -> Item<T> { Boxed(value) }
""")
    assert "no field `.1` on `inventory.Boxed<text>`" in local, local
    assert "__rv_local_" not in local, local
    projected = check(work, """use std seq;
struct Entry<T>(T value, int count);
type Row<T> = Entry<T>;
fn pass<T>(T row) -> T { row }
fn increasing(int key) -> bool { key > 0 }
fn unused() -> result<unit> {
    let item: Row<text> = Entry("oak", 4);
    let a: int = pass(item).value;
    let b: text = pass([item])[0].count;
    let c: bool = pass(Entry(item, 5)).value.value;
    let d = pass(item).cout;
    let e: bool = pass(ok([item]))?[0].count;
    let f = pass(Entry(increasing, 8)).value("bad");
    let g: text = pass(Entry(2, 1)).value;
    let h: int = pass([Entry(("plain", 42), 0)])[0].value.0;
    let i: int = pass(Entry(item, 3)).value.value;
    let field = |v| pass(v).value;
    let j: bool = field(Entry(42, 1));
    let k: list<bool> = seq.map([item], |v| v.value);
    let wrap: fn(Row<int>) -> text = |v| v.value;
    ok(())
}
fn main() {}
""", [
        ("pass(item).value", "int", "text"), ("pass([item])", "text", "int"),
        ("pass(Entry(item, 5))", "bool", "text"), ("pass(ok(", "bool", "int"),
        ('"bad"', "int", "text"), ("pass(Entry(2,", "text", "int"),
        ("pass([Entry", "int", "text"), ("pass(Entry(item, 3))", "int", "text"),
        ("field(Entry", "bool", "int"), ("seq.map([item]", "bool", "text"),
        ("v.value;", "text", "int"),
    ])
    assert "error[E0609]: unknown field cout" in projected and "did you mean `count`?" in projected, projected
    # A contiguous field chain should resolve without a new solve at each dot.
    nested = "struct Cell<T>(T inner);\nfn keep<T>(T v) -> T { v }\nfn main() {\n    let a0 = 7;\n"
    nested += "".join(f"    let a{i + 1} = Cell(a{i});\n" for i in range(24))
    nested += "    let wrong: text = keep(a24)" + ".inner" * 24 + ";\n}"
    check(work, nested, [("keep(a24)", "text", "int")])
    # Alternating projections formerly stopped after 16 record reads.
    for depth in (17, 48):
        chain = "struct Cell<T>(T inner);\nfn keep<T>(T v) -> T { v }\nfn main() {\n    let a0 = 7;\n"
        chain += "".join(f"    let a{i + 1} = Cell([a{i}]);\n" for i in range(depth))
        expr = f"keep(a{depth})" + ".inner[0]" * depth
        check(work, chain + "    let wrong: text = " + expr + ";\n}", [(expr, "text", "int")])
    # The input of a stored callback is constrained by a later call.
    check(work, """struct Cell<T>(T inner);
fn main() {
    let take = |v| v[0].inner.0;
    let bad: text = take([Cell((7, true))]);
}
""", [("take([Cell", "text", "int")])
    reads = check(work, """fn passthrough<T>(T x) -> T { x }
fn bad() -> result<int> {
    let mut rows = [[("pear", 9), ("berry", 2)]];
    let word: int = rows[0][1].0;
    let flag: bool = passthrough(rows)[0][0].1;
    rows[0][false].0 = 12;
    rows[0][0].1 += "bad";
    let flat = [6, 7, 8];
    let a: text = flat[1..3];
    let b = flat["a"..=true];
    let c: bool = hex"fe"[0];
    let d: text = passthrough(ok(32))?;
    let pair = (45, "book");
    let e: bool = pair.0;
    let f = pair.2;
    let g = "word"[0];
    let h = 18[..];
    let i = 4?;
    return ok(true);
}
fn main() {}
""", [
        ("rows[0][1].0", "int", "text"), ("passthrough(rows)", "bool", "int"),
        ("false]", "int", "bool"), ("12;", "text", "int"), ('"bad"', "int", "text"),
        ("flat[1..3]", "text", "list<int>"), ('"a"..', "int", "text"), ("true]", "int", "bool"),
        ('hex"fe"', "bool", "int"), ("passthrough(ok(32))", "text", "int"),
        ("pair.0", "bool", "int"), ("ok(true);", "int", "bool"),
    ])
    for fragment, code, message in [
        ("15:18", "E0609", "no field `.2` on `(int, text)`"),
        ("16:19", "E0608", "an index needs a list, array or bytes"),
        ("17:15", "E0608", "a slice needs a list, bytes or text"),
        ("18:14", "E0277", "`?` expects an option or result"),
    ]:
        assert f"input.rv:{fragment}: error[{code}]: {message}" in reads, reads
    fields = '''fn identity<T>(T value) -> T { value }
fn unused() {
    let enabled = false;
    print(f"📝 {identity(enabled):+} {2.5f64:#x} {3:.1%} {[1]} {some(2)}");
}
fn main() {}'''
    field_source = work / "fields.rv"
    field_source.write_text(fields, encoding="utf-8")
    messages = [
        ("identity(enabled)", "the + sign needs a number, found `bool`"),
        ("2.5f64", "formats need an integer, found `f64`"),
        ("3:", "precision needs f32 or f64, found `int`"),
        ("[1]", "interpolation requires text, a number or a boolean, found `list<int>`"),
        ("some(2)", "interpolation requires text, a number or a boolean, found `option<int>`"),
    ]
    for driver in STAGES:
        for mode in ("emit-module", "emit-sync", "check"):
            target = work / "unwritten.rs"
            command = [driver, mode, field_source] + ([] if mode == "check" else ["-o", target])
            proc = subprocess.run(command, capture_output=True, encoding="utf-8", timeout=30,
                                  env=dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0"))
            assert proc.returncode and not target.exists(), proc
            assert proc.stderr.count("error[E0277]") == len(messages), proc.stderr
            for word, text in messages:
                col = fields.splitlines()[3].index(word) + 1
                assert any(f"fields.rv:4:{col}:" in line and text in line
                           for line in proc.stderr.splitlines()), proc.stderr

    # A naively expanded type would have 2**56 leaves. Check just the frontend.
    chain = work / "shared.rv"
    aliases = "".join(f"type N{i}<T> = (N{i-1}<T>, N{i-1}<T>);\n" for i in range(1, 57))
    chain.write_text("type N0<T> = T;\n" + aliases +
                     "fn keep(N56<int> input) -> N56<int> { input }\n", encoding="utf-8")
    emitted = []
    for stage in STAGES:
        output = work / "shared.rs"
        subprocess.run([stage, "emit-module", chain, "-o", output], timeout=15, check=True,
                       env=dict(os.environ, PATH=""))
        emitted.append(output.read_bytes())
    assert len(set(emitted)) == 1
    invalid = work / "operators.rv"
    invalid.write_text("""fn identity<T>(T value) -> T { value }
fn main() {
    let mut flag = false;
    flag += true;
    let other = flag + false;
    let bits = identity(3.0) | 4.5;
    let word = ~"bits";
    let negative = -42;
    let missing = true * true;
}
""", encoding="utf-8")
    for stage in STAGES:
        for mode in ("emit-module", "emit-sync", "check"):
            command = [stage, mode, invalid] + ([] if mode == "check" else ["-o", work / "bad.rs"])
            proc = subprocess.run(command, capture_output=True, text=True, timeout=20,
                                  env=dict(os.environ, PATH="", RUSTV_RAW_ERRORS="0"))
            assert proc.returncode and proc.stderr.count("error[E0277]") == 6, proc.stderr
            for line, message in [(4, "`+=` expects"), (5, "`+` expects"),
                                  (6, "bit operations"), (7, "bit operations"),
                                  (8, "negation requires"), (9, "arithmetic requires")]:
                assert any(f"operators.rv:{line}:" in text and message in text
                           for text in proc.stderr.splitlines()), proc.stderr

    valid = work / "valid.rv"
    valid.write_text('''use std math as numbers;
type Note = text;
struct Boxed(text label, int count);
type Twin<A> = Record<A, A>;
struct Record<L, R,>(L left, R right);
fn twin<T,>(T value) -> Twin<T> { Record(value, value) }
fn identity<T>(T value) -> T { value }
fn choose<T>(list<T> items, T otherwise) -> T { otherwise }
fn render(Note value) -> text { value }
fn main() -> result<unit> {
    let size: i64 = ((1i64 << 4) + -1i64) >> 1;
    let mut filled = 2 * 3 + 4 == 10 && size == 7i64;
    filled = !filled || (~1 & 6) == 6;
    if !filled { return err("precedence"); }
    let mut groups = [[("pine", 5)]];
    groups[0][0].1 += 3;
    let row: (text, int) = identity(groups)[0][0];
    let digits: bytes = hex"00aaff"[1..=2];
    let sample: int = digits[0];
    let name: text = identity(ok(row.0))?;
    if row.1 != 8 || sample != 170 || name[..2] != "pi" { return err("projection"); }
    let count: int = identity(5);
    let values: Twin<_> = twin(count);
    if values.left != count || values.right != 5 { return err("generic record"); }
    let mut names = list<_>();
    push(names, "oak");
    let mut counts = list<_>();
    push(counts, count);
    let mut box = Boxed(option_unwrap_or(list_pop(names), ""), 0);
    box.count = option_unwrap_or(list_pop(counts), 0);
    if box.count != count || box.label != "oak" || numbers.pow(2.0, 3.0) != 8.0 {
        return err("typed calls");
    }
    let nested = identity([twin(box)])[0].left;
    let projected_count: int = identity(twin(nested)).right.count;
    if projected_count != count || nested.label != "oak" { return err("projected fields"); }
    let empty: list<bool> = [];
    let yes: bool = choose(empty, true);
    let more: list<(_, int)> = [("oak", 2), row];
    let first: text = more[0].0;
    let ids: list<int> = [1, ..[2, 3], count];
    let table: map<text, _> = map[..map["oak" => 1], name => count];
    let labels = set<text>[name, ..set["oak"]];
    let words: option<(text, int)> = some((name, count));
    let action: fn(int) -> text = |n| { return f"{name} {n}"; };
    let copy = match some(true) { some(name) { name } none() { false } };
    if yes && copy { print(action(list_len(ids))); }
    ok(())
}''', encoding="utf-8")
    program(work, valid, "pine 4\n")
print("RustV checked returns, standard calls, records, collection types, indexes and propagation before host compilation")
