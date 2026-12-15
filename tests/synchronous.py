"""Compile a RustV library into an ordinary synchronous Rust caller at every stage."""
from pathlib import Path
import os
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"

TYPES = """
use lantern;
use native;
use std text;
copy struct Point(int id, lantern.Vec2 offset);
copy enum Event { Click(Point), Quit }
eq struct Row(text title, list<int> points);
eq enum History { Empty, Entry(Row) }
eq struct Change<T>(T before, T after);
eq enum Action<T> { Idle, Save(Change<T>) }

struct Pending(text label);
fn update_index(map<text,text> entries) -> map<text,text> {
    let mut result = entries;
    put(result, "new", "second");
    return result;
}
fn has_pending<T>(option<T> val) -> bool { return none() != val; }
fn check_presence() -> bool {
    let empty: option<Pending> = none();
    return empty == none() && has_pending(some(Pending("new"))) && !has_pending(empty)
        && none() == none() && !(none() != none());
}

fn key(Point point) -> int { return point.id; }
fn project<T, U>(T value, fn(T) -> U op) -> U { op(value) }
fn before(Point a, Point b) -> bool { return a.id > b.id; }
fn tail(native.View bytes, int start) -> native.View {
    return native.slice(bytes, start, native.length(bytes) - start);
}
fn filtered_label(native.View bytes, native.Buffer counts, fn(int) -> bool keep) -> text {
    let mut out = "";
    let mut pos = 0;
    let mut written = 0;
    while pos < native.length(bytes) {
        let some(point) = native.utf8_codepoint(bytes, pos) else { break; };
        pos += native.utf8_width(bytes, pos);
        if text.is_alphanumeric(point) && keep(point) {
            text_push_codepoint(out, point);
            written += 1;
        }
    }
    native.put_u8(counts, 0, written);
    return out;
}
fn take_pair(mut fn() -> int next) -> int { return next() + next(); }
fn take_four(mut fn() -> int next) -> int { return take_pair(next) + take_pair(next); }
fn count_cells(list<int> cells, fn(int) -> bool accept) -> int {
    let mut count = 0;
    for cell in cells { if accept(cell) { count += 1; } }
    return count;
}
"""
APP = """
use lantern;
use std math;
use std option as opt;
use std result as res;
use std seq;
use std bytes as octets;
use std text;
use std tween as ease;
use std grid as tiles;
use std history as edits;
use std music;
use std random as rng;
use host;

const COUNT = 1 + 1;
fn running(int total, int n) -> int { return total + n; }
fn label(int i, int n) -> text { return f"{i}={n}"; }

fn callback(Event event) -> result<int> {
    if octets.histogram(b"hello")[108] != 2 || octets.utf8_lossy(b"ok") != "ok" {
        return err("embedded byte operations");
    }
    let entry = Row("tiles", [2, 4]);
    let line = tiles.from_cells(2, [some(entry), none()])?;
    let some([some(Row::{points: [low, ..], ..}), none()]) = tiles.row(line, 0) else {
        return err("grid row pattern");
    };
    let high = match entry.points {
        [2, ..middle, n] if list_len(middle) == 0 { n }
        _ { 0 }
    };
    if low != 2 || high != 4 { return err("list in a synchronous host"); }
    if [low, ..entry.points, high] != [2, 2, 4, 4] { return err("spread in a synchronous host"); }
    if let some(some(first)) = tiles.get(line, 0, 0)
        && first.title == "tiles" && let some(n) = list_first(first.points) {
        if n != 2 { return err("wrong point"); }
    } else { return err("chained pattern failed"); }
    let mut score = 0;
    for let i, some(row) in tiles.rotated(line, 2)?.cells {
        score += row.points[i];
    }
    if score != 4 { return err("filtered grid"); }
    let highlights = [for let some(item) in line.cells if item.title == "tiles" { item.points[0] }];
    if highlights != [2] { return err("guarded comprehension"); }
    if music.transpose("Bb3 C4 ~ | .", 2i64)? != "C4 D4 ~ | ." {
        return err("synchronous music");
    }
    let park = tiles.from_rows([[".", "#", "."], [".", ".", "."]])?;
    let some(walk) = tiles.routes_for(park, tiles.Cell(2, 0), |s| s == "#") else { return err("park"); };
    let some(flight) = lantern.routes_for(park, lantern.GridPoint(2, 0), |s| s == "#") else {
        return err("garden");
    };
    if walk.distances.cells != flight.distances || tiles.distance(walk, tiles.Cell(0, 0)) != some(4) {
        return err("routes in a synchronous host");
    }
    let some(mark) = tiles.trim(park, |s| s == "#") else { return err("trim"); };
    let moved = tiles.overlay(park, 2i64, 1i64, mark, |_| true)?;
    let mirror = tiles.flipped(moved, true, false)?;
    if tiles.columns(mirror)?[0] != [".", "#"] || tiles.rows(mirror)?[1] != ["#", ".", "."] {
        return err("stamp in a synchronous host");
    }
    let action: Action<Row> = Action::Save(Change(entry, Row::{title: "lake", ..entry}));
    let Action::Save(Change::{before, after}) = action else { return err("empty action"); };
    if before != entry || after.title != "lake" { return err("generic records across files"); }
    let changes: edits.Timeline<Row> = edits.start(before, 2);
    let saved = edits.edit(changes, |r| Row::{title: "lake", ..r});
    if edits.undo(saved).current != entry || edits.redo(edits.undo(saved)).current != after {
        return err("undo and redo in a synchronous host");
    }
    if project(entry, |r| r.title) != "tiles" || project(entry, |r| r.points) != [2, 4] {
        return err("generic callback declared in another file");
    }
    if count_cells(entry.points, |cell| cell > 3) != 1 {
        return err("callback declared in another file");
    }
    let missing: option<int> = none();
    let status: result<text, int> = err(42);
    if is_some(missing) || !is_none(missing) || !is_err(status) || is_ok(status) ||
       !is_some(list_first(entry.points)) || !is_ok(parse_int("5")) {
        return err("variant checks");
    }
    let blank = seq.map(entry.points, |_| -> result<int, int> { return err(3); });
    if list_len(blank) != 2 { return err("typed callback"); }
    if opt.unwrap_or_else(missing, || -> int {
        let mut total = 0;
        for item in entry.points { total += item; }
        return total;
    }) != 6 || count_cells(entry.points, |n| {
        if n == 2 { return false; }
        return n > 0;
    }) != 1 { return err("callback blocks"); }
    if opt.unwrap_or_else(missing, || list_len(entry.points)) != COUNT ||
       res.ok(parse_int("29")) != some(29) { return err("outcomes"); }
    if History::Entry(entry) == History::Empty || entry != Row("tiles", [2, 4]) {
        return err("owned record or variant equality");
    }
    let flash = lantern.burst(lantern.Vec2(1.0, 2.0), 0xffcc33, 7);
    if lantern.sparks(flash, 0.0)?[0].tail != flash.origin ||
       list_len(lantern.sparks(flash, 0.5)?) != flash.count { return err("sparks"); }
    if seq.chunks(entry.points, 1)? != [[2], [4]] ||
       seq.rotated(entry.points, -1i64) != [4, 2] ||
       seq.cycle_at(entry.points, ~0) != some(4) ||
       seq.step_by(entry.points, ~0)? != [2] ||
       seq.merge_by(entry.points, [3], |n| n) != [2, 3, 4] ||
       seq.binary_search(entry.points, 4) != some(1) ||
       seq.partition_point(entry.points, |n| n < 4) != 1 ||
       seq.interleave([2, 4], [3]) != seq.intersperse(entry.points, 3) ||
       lantern.advance_beats(lantern.metronome(120)?, 1.5)?.pulses != 3 ||
       seq.scan(entry.points, 0, running) != [2, 6] ||
       seq.map_indexed(entry.points, label) != ["0=2", "1=4"] ||
       seq.try_map_indexed(["2", "3"], |i, value| {
           return ok(parse_int(value)? + i);
       })? != [2, 4] ||
       seq.map(entry.points, |n| f"{entry.title} {n}") != ["tiles 2", "tiles 4"] ||
       sorted_by(entry.points, |n| 5 - n, 1) != [4] {
        return err("indexed operations");
    }
    if ease.keyframes([0.0, 8.0], 0.25) != some(2.0) ||
       seq.map([0.0, 0.5], ease.smooth) != [0.0, 0.5] { return err("tween"); }
    let keycode = host.Key::Start;
    if !match keycode { host.Key::Start { true } host.Key::Stop { false } } {
        return err("typed input");
    }
    let selected = match event {
        Event::Click(point) { some(point) }
        Event::Quit { none() }
    };
    let some(p) = selected else { return err("quit"); };
    let v = lantern.Vec2(3.0, 4.0);
    let rows = [p, Point(3, v), Point(1, v)];
    let ascending = sorted_by(rows, key);
    let mut ids = set<int>();
    for row in ascending { set_insert(ids, row.id); }
    if set_values(ids) != [1, 2, 3] { return err("ordered set"); }
    if seq.map(ascending, key) != [1, 2, 3] || map_len(seq.group_by(rows, key)) != 3 {
        return err("sequence callbacks");
    }
    if sorted_by(rows, key, 2) != ascending[..2] { return err("limit"); }
    let descending = sorted_with(rows, before);
    if ascending[0].id != 1 || descending[0].id != 3 { return err("order"); }
    let mut points = map<int,Point>();
    for row in rows { put(points, row.id, row); }
    let some(found) = map_get(points, 2) else { return err("missing"); };
    if found != p { return err("map"); }
    if f"{p.id:03}/{p.offset.x:.2} {255:04X}" != "002/3.00 00FF" { return err("format"); }
    if rng.int_at(0, 0) != 0xe220a8397b1dcdaf || rng.below_at(42, 0, 6) != some(4) ||
       rng.pick([0, 1, 2, 3, 4, 5], 42, 0) != some(4) { return err("random"); }
    if text.replace_chars("café", 2, 4, "t") != some("cat") ||
       text.ellipsize("a雪🌙", 2, "…") != "a…" ||
       text.char_index("a雪🌙", 4) != some(2) { return err("scalar positions"); }
    if text.fixed(math.widen(p.offset.x), 1)? != "3.0" ||
       text.scientific(0.0125f64, 3)? != "1.250e-2" || math.log10_64(1000f64) != 3f64 ||
       text.fixed(2.5f64, 0)? != "2" || text.parse_f64("0.25") != some(0.25f64) ||
       text.get_range("écran", 0, some(2), false) != some("é") ||
       text.get_range("écran", 0, some(1), false) != none() { return err("label"); }
    let tiny = 1e-20f64;
    if math.half_bits(-0.0) != 32768 || math.from_half_bits(1) != math.from_bits(0x33800000) ||
       math.half_bits(math.from_bits(0x387fe000)) != 0x400 ||
       math.bfloat_bits(math.from_bits(0x3f818000)) != 0x3f82 ||
       math.from_bfloat_bits(0xc000) != -2.0 { return err("half precision"); }
    let nan = math.sqrt64(-1f64);
    if !math.is_nan64(nan) || math.is_infinite64(nan) ||
       !math.is_infinite64(math.from_bits64(0xfff0000000000000)) ||
       math.is_nan(0.0) || !math.is_nan(math.from_bits(0xffc00001)) ||
       !math.is_infinite(math.from_bits(0x7f800000)) { return err("classification"); }
    if math.exp_m1_64(math.ln_1p64(tiny)) != tiny || math.exp_m1(math.ln_1p(1e-9)) != 1e-9 ||
       math.saturating_int64(nan) != 0 || math.saturating_int64(1e30f64) != ~0 ||
       math.saturating_int64(-2f64) != 0 || math.saturating_int64(12.75f64) != 12 ||
       math.min64(5f64, nan) != 5f64 || math.max64(nan, 6f64) != 6f64 ||
       math.bits64(math.clamp64(-0f64, 0f64, 2f64)) != 0x8000000000000000 ||
       math.bits64(math.abs64(-0f64)) != 0 || math.exp64(0f64) != 1f64 ||
       math.ln(1.0) != 0.0 || math.log2(8.0) != 3.0 || math.log10(100.0) != 2.0 {
        return err("precision");
    }
    let mut words = list<text>();
    let mut reversed = "";
    for code in text.codepoints("雪🙂") { text_push_codepoint(reversed, code); }
    if text_push_codepoint(reversed, 0xd800) || reversed != "雪🙂" { return err("scalar append"); }
    let mut mapped = "";
    for code in text.iter_lowercase("ΟΣİ") { text_push_codepoint(mapped, code); }
    for code in text.iter_uppercase("ß") { text_push_codepoint(mapped, code); }
    if mapped != "οσi̇SS" { return err("scalar casing"); }
    for word in text.iter_words("Åsa  想像") { push(words, text.upper(word)); }
    if words != ["ÅSA", "想像"] || text.lines("A\\nB") != ["A", "B"] { return err("words"); }
    print(".await pub async fn ");
    return ok(host.step(math.saturating_int(lantern.length(found.offset))));
}
"""
CALLER = """
#![deny(unexpected_cfgs)]
include!("generated.rs");
mod host {
    #[allow(dead_code)]
    #[derive(Clone, Copy)]
    pub enum Key { Start, Stop }
    pub fn rv_step(length: u64) -> u64 { length + 1 }
}
fn main() {
    use rustv::*;
    assert!(rv_check_presence());
    let table = std::collections::BTreeMap::from([(String::from("old"), String::from("first"))]);
    let input = RvMap::from(table);
    let updated = rv_update_index(input.clone());
    assert_eq!(input.as_map().len(), 1);
    assert_eq!(updated.as_map()["new"], "second");
    // A borrowed lookup covers non-Clone host values too.
    struct Marker;
    let markers = RvMap::from(std::collections::BTreeMap::from([(0, Marker)]));
    assert!(markers.as_map().contains_key(&0));
    // Unique ownership must preserve both tree nodes and string buffers.
    let address = &updated.as_map()["old"] as *const String;
    let buffer = updated.as_map()["old"].as_ptr();
    let output = updated.into_map();
    assert_eq!(&output["old"] as *const String, address);
    assert_eq!(output["old"].as_ptr(), buffer);
    let mut fork = input.clone().into_map();
    fork.get_mut("old").unwrap().push('!');
    assert_eq!(input.as_map()["old"], "first");
    assert_eq!(fork["old"], "first!");
    assert!(RvMap::<String, u64>::new().into_map().is_empty());
    let p = rv_Point(2, lantern::rv_Vec2(3., 4.));
    let active = [false, true, true];
    let data = String::from("a3雪!b");
    let input = rv_tail(native::View::Read(data.as_bytes()), 1);
    let mut counts = [0, 42];
    assert_eq!(rv_filtered_label(input, native::Buffer::new(&mut counts), |c| c > 64), "雪b");
    assert_eq!(counts, [2, 42]);
    let mut stream = IntoIterator::into_iter([1, 4, 12, 25, 91]);
    assert_eq!(rv_take_four(|| stream.next().unwrap()), 42);
    assert_eq!(stream.next(), Some(91));
    assert_eq!(rv_count_cells(RvList::from_vec(vec![0, 2, 1]), |n| active[n as usize]), 2);
    let event = rv_Event::v_Click(p);
    assert_eq!(rv_callback(event), Ok(6));
    assert_eq!(event, rv_Event::v_Click(p));
    assert_eq!(rv_callback(rv_Event::v_Quit), Err("quit".into()));
}
"""


def reject(command, message):
    result = subprocess.run(command, text=True, capture_output=True, timeout=15)
    assert result.returncode and message in result.stderr, (result, message)


def locations(work, driver):
    source, output = work / "origin.rv", work / "origin.rs"
    source.write_text('// 🎨\nfn plus(int n) -> int {\n'
                      '    let label = "猫";\n    return n + false;\n}\n')
    args = [source, "-o", output]
    # Ordinary emission must reject this program before writing a module.
    for extra in ([], ["--source-map"]):
        reject([driver, "emit-sync", *extra, *args], "origin.rv:4:16: error[E0308]")
    assert not output.exists()
    # Cargo staging also needs mappings for expressions rejected by the host.
    emit = [driver, "emit-sync", "--for-cargo"]
    subprocess.run([*emit, *args], check=True)
    generated = output.read_bytes()
    original = source.read_bytes()
    modified = output.stat().st_mtime_ns
    command = [*emit, "--source-map"]
    spans = subprocess.check_output([*command, *args])
    assert spans == subprocess.check_output([*command, *args])
    assert output.read_bytes() == generated and output.stat().st_mtime_ns == modified
    matches = []
    needle = generated.rindex(b"false")
    for row in spans.splitlines():
        begin, end, start, stop = map(int, row.split())
        assert 0 <= begin < end <= len(generated)
        assert 0 <= start < stop <= len(original)
        generated[begin:end].decode()
        origin = original[start:stop].decode()
        if begin <= needle < end:
            matches.append(origin)
    assert matches[0] == "false" and "n + false" in matches, matches
    reject([*command, source, *args], "expects one .rv source")
    assert output.read_bytes() == generated
    output.unlink()


def byte_buffers(work, driver):
    """Standalone source must link from std alone, even without a text import."""
    source = work / "buffer.rv"
    source.write_text(r'''use std bytes;

fn complete_lines(bytes data, bool truncated) -> list<text> {
    let mut lines = list<text>();
    for raw in bytes.iter_first_lines(data, bytes.len(data)) {
        if truncated && !bytes.ends_with(raw, b"\n") { break; }
        let trimmed = option_unwrap_or(bytes.strip_suffix(raw, b"\n"), raw);
        if bytes.valid_utf8(trimmed) { push(lines, bytes.utf8_lossy(trimmed)); }
    }
    return lines;
}

fn offsets(bytes data, bytes pattern) -> list<option<int>> {
    return [bytes.find(data, pattern), bytes.rfind(data, pattern)];
}

fn fields(bytes data) -> option<bytes> {
    let pair = bytes.split_once(data, b":")?;
    let end = bytes.rsplit_once(pair.second, b":")?;
    return some(end.first);
}

fn blocks(bytes data) -> int {
    let mut size = 0;
    for chunk in bytes.chunks_exact(data, 2) { size += bytes.len(chunk); }
    return size;
}
''')
    module = work / "buffer.rs"
    subprocess.run([driver, "emit-sync", source, "-o", module], check=True)
    generated = module.read_text()
    assert not any(x in generated for x in ("memchr::", "rustv_std::", "#[path = ", "pub mod text {"))
    caller = work / "buffers.rs"
    caller.write_text(r'''
include!("buffer.rs");
fn main() {
    use rustv::*;
    let data: std::sync::Arc<[u8]> = b"one\n\xff\nlast".as_slice().into();
    assert_eq!(rv_complete_lines(data.clone(), true).as_slice(), ["one"]);
    assert_eq!(rv_complete_lines(data, false).as_slice(), ["one", "last"]);
    assert_eq!(rv_fields(b"1:\xff:3".as_slice().into()).as_deref(), Some(&b"\xff"[..]));
    assert_eq!(rv_blocks(b"abcde".as_slice().into()), 4);
    for n in [0, 1, 2, 16, 17, 18, 63, 80] {
        for period in [1, 2, 7, 31] {
            let data: Vec<u8> = (0..n).map(|i| i % period).collect();
            for k in 0..=data.len() {
                for needle in [&data[..k], &data[k..]] {
                    let expected = if needle.is_empty() {
                        [Some(0), Some(data.len() as u64)]
                    } else {
                        let mut windows = data.windows(needle.len());
                        [windows.clone().position(|w| w == needle).map(|n| n as u64),
                         windows.rposition(|w| w == needle).map(|n| n as u64)]
                    };
                    assert_eq!(rv_offsets(data.as_slice().into(), needle.into()).as_slice(), expected);
                }
            }
        }
    }
    let repeated = vec![b'a'; 50000];
    let mut pattern = vec![b'a'; 20000];
    *pattern.last_mut().unwrap() = b'b';
    assert_eq!(rv_offsets(repeated.into(), pattern.into()).as_slice(), [None, None]);
}
''')
    output = work / "buffers"
    subprocess.run(["rustc", "--edition=2018", "-Dwarnings", caller, "-o", output], check=True)
    subprocess.run([output], check=True, timeout=10)


def exercise(work):
    first, second = work / "types.rv", work / "logic.rv"
    first.write_text(TYPES)
    second.write_text(APP)
    generated = work / "generated.rs"
    caller = work / "caller.rs"
    caller.write_text(CALLER)
    binary = work / "caller"
    expected = None
    for stage in ("rustv0", "rustv1", "rustv2"):
        driver = BUILD / stage
        locations(work, driver)
        byte_buffers(work, driver)
        for a, b in [(first, second), (second, first)]:
            subprocess.run([driver, "emit-sync", a, b, "-o", generated], check=True)
            body = generated.read_text()
            assert "Option::is_none(&" in body and "Result::is_err(&" in body
            assert "rustv_modules::text::rv_iter_codepoints(" in body
            assert expected in (None, body), stage
            expected = body
        subprocess.run(["rustc", "--edition=2024", caller, "-o", binary], check=True)
        assert subprocess.check_output([binary], timeout=10) == b".await pub async fn \n"
        if stage == "rustv1":
            for edition in ("2018", "2021"):
                subprocess.run(["rustc", "--edition=" + edition, caller, "-o", binary], check=True)
                assert subprocess.check_output([binary], timeout=10) == b".await pub async fn \n"
        if stage == "rustv1" and shutil.which("clippy-driver"):
            subprocess.run(["clippy-driver", "--edition=2024", "-Dwarnings",
                            caller, "-o", binary], check=True)
        bad = work / "invalid.rv"
        for source, message in [
            ("fn task() { spawn task(); }", "spawn needs the async runtime"),
            ("use std seq; fn task() { seq.map([2], |n| { spawn task(); return n; }); }", "spawn needs the async runtime"),
            ("fn task() { await_rust(task()); }", "await_rust needs the async runtime"),
            ("fn task() { let v = await_rust(task()); }", "await_rust needs the async runtime"),
            ("fn task() { sleep(1); }", "sleep needs the async runtime"),
            ("fn task() { let timer = sleep(1); }", "sleep needs the async runtime"),
            ("use lantern; fn task() { lantern.run(); }", "lantern.run needs the async runtime"),
            ("use rust foo;", "synchronous modules support"),
            ("use sdk foo;", "synchronous modules support"),
            ("use std io;", "synchronous modules support"),
            ("use rust text;", "synchronous modules support"),
            ("use std bytes; use std bytes;", "duplicate or reserved module"),
            ("use std text; use std text;", "duplicate or reserved module"),
            ("use host; fn bad() { let k = host.Key::Start(1); }", "cannot take arguments"),
            ("use host; use host;", "duplicate host import"),
            ("use lantern engine; use lantern engine;", "duplicate engine import"),
            ("copy fn task() {}", "copy requires a struct or enum"),
            ("eq fn task() {}", "eq requires a struct or enum"),
            ("fn x(fn(int) -> int op) { op(); }", "callback op expects 1 argument"),
            ("fn x(fn() -> int op) { let item = op; }", "call op or pass it"),
            ("fn x(fn() -> int op) { op = 1; }", "cannot modify immutable binding op"),
            ("fn x(mut fn() -> int op) { op = 1; }", "cannot modify immutable binding op"),
            ("fn x(mut fn() -> int op) { y(op); } fn y(fn() -> int value) {}", "requires a mut fn"),
            ("fn x(mut fn() -> int op) { y(|| op()); } fn y(fn() -> int value) {}", "inside a read-only callback"),
            ("fn x(mut int n) { y(|| { n += 1; return n; }); } fn y(fn() -> int value) {}", "cannot modify immutable binding n"),
            ("fn a() { b(|x| x); } fn b(fn() -> int op) {}", "inline callback must take 0 arguments"),
            ("fn a() { b(c); } fn b(fn() -> int op) {} fn c(int x) -> int { return x; }",
             "callback c must take 0 arguments"),
            ("fn a(fn(int) -> int op) { b(op); } fn b(fn() -> int fn2) {}", "callback op expects 1 argument"),
        ]:
            bad.write_text(source)
            reject([driver, "emit-sync", bad, "-o", generated], message)
            assert generated.read_text() == body
        bad.write_text("use lantern engine; fn main() {}")
        reject([driver, "build", bad, "-o", binary], "needs emit-sync")
        reject([driver, "emit-sync", first, second, "-o", second], "output aliases source")
        alias = work / (stage + ".rs")
        os.link(caller, alias)
        reject([driver, "build", "--lantern-host", caller, first, "-o", alias],
               "output aliases source")
        assert caller.read_text() == CALLER and second.read_text() == APP
        reject([driver, "build", "--lantern-host", first, first, "-o", binary],
               "requires a Rust source file")
        reject([driver, "build", "--lantern-host", caller, first, "-o", binary],
               "requires a private LanternEngine SDK")
    print("All three compiler stages agree on synchronous callbacks and diagnostics")


with tempfile.TemporaryDirectory(prefix="RustV embedded ") as tmp:
    exercise(Path(tmp))
