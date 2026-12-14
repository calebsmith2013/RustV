// Call help must work for an unfinished program. The caret marker is a
// character outside RustV's token alphabet, distinct from callback pipes.
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const {context, completion, offset, repair} = require("../docs/completion.js");
const script = fs.readFileSync(path.join(__dirname, "../build/site/compiled/manual.js"), "utf8");
const manual = JSON.parse(script.slice(script.indexOf(" = ") + 3).trim().replace(/;$/, ""));
const entries = new Map(manual.api.map(e => [e.name, e]));
const fields = manual.apiFields;

function lookup(text, manual = false) {
    return context(text.replace("▏", ""), text.indexOf("▏"), entries, manual, fields);
}
function apply(text, expected, manual = false) {
    const site = lookup(text, manual);
    assert.equal(site.matches[0].name, expected, text);
    const source = text.replace("▏", "");
    const edit = completion(source, site, site.matches[0]);
    const result = source.slice(0, edit.start) + edit.value + source.slice(edit.end);
    return result.slice(0, edit.cursor) + "▏" + result.slice(edit.cursor + edit.selected);
}
const aliasTypes = "struct Meter(int ticks); type Entry<T> = (T, Meter); type Info = Entry<int>; ";
const info = aliasTypes + "fn inspect(Info data) { ";
assert.equal(apply(info + "data.▏", "data.0"), info + "data.0▏");
assert.equal(apply(info + "data.1.ti▏", "data.1.ticks"), info + "data.1.ticks▏");
assert.equal(apply(info + "let (_, m) = data; m.t▏", "m.ticks"), info + "let (_, m) = data; m.ticks▏");
assert.equal(apply(info + "let copy: Ent▏", "Entry", true), info + "let copy: Entry<▏>");
assert.equal(apply(info + "let copy: Inf▏", "Info", true), info + "let copy: Info▏");
const tupleFn = aliasTypes + "fn get(fn((int, int)) -> Meter measure, int value) -> (bool, Meter) { ";
assert.equal(lookup(tupleFn + "get(measure, ▏").call.arg, 1);
assert.equal(apply(tupleFn + "let (ok, m) = get(measure, 1); m.t▏", "m.ticks"),
    tupleFn + "let (ok, m) = get(measure, 1); m.ticks▏");
assert.equal(lookup("type A = B; type B = A; fn f(A x) { x.▏").matches, undefined);
const calls = "fn combine<T, U>(T a, U b) -> (T, U) { (a, b) } fn main() { ";
assert.equal(lookup(calls + "combine::<list<(text, int)>, bool>(items, ▏").call.arg, 1);
assert.equal(lookup(calls + "combine(combine::<int, bool>(1, false), ▏").call.arg, 1);
const art = "use lantern as art;\nfn main() { ";
const draw = "use lantern as art;\nfn draw(art.Frame p, art.Input e) -> result<unit> {\n";
const mouse = lookup(draw + "e.mouse_▏").matches[0];
assert.equal(mouse.name, "e.mouse_x");
assert.equal(mouse.entry.returns, "f32");
assert.equal(mouse.entry.name, "lantern.Input");
assert.equal(apply(draw + "e.el▏apsed", "e.elapsed"), draw + "e.elapsed▏");
assert.equal(apply(draw + 'print(f"{e.lef▏}");', "e.left"), draw + 'print(f"{e.left▏}");');
assert.equal(apply(draw + "let mut w = art.window(\"\", 320, 200); w.vol▏", "w.volume"),
    draw + "let mut w = art.window(\"\", 320, 200); w.volume▏");
const brush = art + 'art.sketch("Harbor", 16, 20, |p, ev| ';
assert.equal(apply(brush + "ev.cl▏", "ev.clicked"), brush + "ev.clicked▏");
assert.equal(apply(brush + "{ let t = ev.elap▏", "ev.elapsed"), brush + "{ let t = ev.elapsed▏");
assert.equal(lookup(art + 'art.run(w, s, |p, input, state| { input.au▏').matches[0].name, "input.audio");
const lamp = art + "let base = art.burst(origin, 0, 1); let light = art.Burst::{ count: 7, ..base }; ";
assert.equal(lookup(lamp + "light.ori▏").matches[0].entry.returns, "art.Vec2");
assert.equal(apply(lamp + "light.origin.x▏", "light.origin.x"), lamp + "light.origin.x▏");
assert.equal(lookup(lamp + "for i, spark in art.sparks(light, 0.3)? { spark.pos▏").matches[0].name, "spark.position");
const alias = "use std editing as edit;\nstruct Player(edit.Line tag, int score);\nfn main() { let player = Player(unknown, 0); ";
assert.equal(lookup(alias + "player.tag.ca▏").matches[0].name, "player.tag.caret");
assert.equal(lookup(alias + "player.sc▏").matches[0].entry.offset, alias.indexOf("Player"));
const typed = "use lantern as art; use std history as h; use std seq; " +
    "struct Pair<A, B>(A first, B second); struct Star(art.Vec2 at, int color); " +
    "fn main() { let star = Star(art.Vec2(0.0, 1.0), 4); ";
const pair = typed + "let entry: Pair<list<Star>, h.Timeline<Star>> = value; ";
assert.equal(lookup(pair + "entry.se▏").matches[0].entry.returns, "h.Timeline<Star>");
assert.equal(lookup(pair + "entry.second.cu▏").matches[0].entry.name, "history.Timeline");
assert.equal(lookup(pair + "entry.second.current.at.y▏").matches[0].entry.returns, "f32");
assert.equal(lookup(pair + "for item in entry.first { item.co▏").matches[0].name, "item.color");
const slots = typed + "let slots: list<option<Star>> = values; ";
const stars = typed + "let line = [star, star]; let combo = [..line, star]; ";
assert.equal(lookup(stars + "for s in combo { s.co▏").matches[0].name, "s.color");
assert.equal(lookup(stars + "if let [s, ..] = [..combo] { s.at.x▏").matches[0].name, "s.at.x");
assert.equal(lookup(slots + "for let some(s) in [..slots, none()] { s.at.y▏").matches[0].name, "s.at.y");
assert.equal(lookup(slots + "let live = [for let some(s) in slots if s.at.x▏").matches[0].name, "s.at.x");
assert.equal(lookup(slots + "return [for let i, some(s) in slots if i > 1 { s.co▏").matches[0].name, "s.color");
assert.equal(lookup(stars + "for s in combo if s.at.y > 0 { s.co▏").matches[0].name, "s.color");
const positions = slots + "let points = [for let some(s) in slots if s.color > 0 { s.at }]; ";
assert.equal(lookup(positions + "for pos in points { pos.x▏").matches[0].entry.returns, "f32");
assert.equal(lookup(positions + "s.at.y▏").matches, undefined);
assert.equal(lookup(slots + "if let [some(s), ..] = slots { s.at.y▏").matches[0].name, "s.at.y");
assert.equal(lookup(slots + "let [.., some(s)] = slots else { return; }; s.co▏").matches[0].name, "s.color");
assert.equal(lookup(slots + "if let [_, ..more] = slots { for let some(s) in more { s.co▏").matches[0].name, "s.color");
assert.equal(lookup(slots + "if let [some(s), ..] = slots {} s.co▏").matches, undefined);
assert.equal(lookup(typed + "let rows: list<list<Star>> = values; for let [s, _] in rows { s.at.x▏").matches[0].name, "s.at.x");
const board = "use std grid as g; " + typed + "let board = g.filled(4, 3, star)?; ";
const columns = board + "let row = [for x in 0..4 if let some(s) = g.get(board, x, 0)";
assert.equal(lookup(columns + " && s.at.x▏").matches[0].name, "s.at.x");
assert.equal(lookup(columns + " { s.at.y▏").matches[0].name, "s.at.y");
assert.equal(lookup(board + "if let some(s) = g.get(board, 0, 0) { s.at.x▏").matches[0].name, "s.at.x");
const chain = board + "if ready && let some(c) = g.cell(board, i) && c.x > 0 && let some(s) = g.get(board, c.x, c.y)";
assert.equal(lookup(chain + " && s.at.x▏").matches[0].name, "s.at.x");
assert.equal(lookup(chain + " { c.y▏").matches[0].name, "c.y");
assert.equal(lookup(chain + " { } else { s.at.x▏").matches, undefined);
assert.equal(lookup(board + "let v = if let some(s) = g.get(board, x, y) && ok { s.co▏").matches[0].name, "s.color");
assert.equal(lookup(slots + "while let some(slot) = list_first(slots) && let some(s) = slot { s.at.y▏").matches[0].name, "s.at.y");
assert.equal(lookup(board + "g.map_indexed(board, |x, y, s| s.co▏").matches[0].name, "s.color");
assert.equal(lookup(board + "g.positions(board, |s| s.co▏").matches[0].name, "s.color");
assert.equal(lookup(board + "art.draw_grid(page, tiles, board, |p, t| { t.value.co▏").matches[0].name, "t.value.color");
assert.equal(lookup(board + "if tap && let some(t) = art.pick_tile(tiles, board, point) { t.center.y▏").matches[0].entry.returns, "f32");
assert.equal(lookup(board + "for cell in g.region(board, 0, 0) { cell.y▏").matches[0].name, "cell.y");
assert.equal(lookup(slots + "for let i, some(s) in slots { s.at.y▏").matches[0].name, "s.at.y");
assert.equal(lookup(slots + "for let some(Star::{at: pos, ..}) in slots { pos.x▏").matches[0].name, "pos.x");
assert.equal(lookup(slots + "if let some(s) = list_first(slots) { if let some(p) = s { p.co▏").matches[0].name, "p.color");
assert.equal(lookup(slots + "for let some(s) in slots {} s.co▏").matches, undefined);
assert.equal(lookup(pair + "let Pair::{second: trail, ..} = entry; trail.current.co▏").matches[0].name, "trail.current.color");
const table = typed + "let groups: map<text,result<Star,art.Vec2>> = table; ";
assert.equal(lookup(table + "for let key, ok(s) in groups { s.co▏").matches[0].name, "s.color");
assert.equal(lookup(table + "for let _, err(pos) in groups { pos.x▏").matches[0].name, "pos.x");
assert.equal(lookup(typed + "let pair = Pair(star, 4); pair.first.a▏").matches[0].entry.returns, "art.Vec2");
const stack = typed + "let trail = h.start(star, 3); let prior = h.undo(trail); ";
assert.equal(lookup(stack + "prior.current.co▏").matches[0].name, "prior.current.color");
assert.equal(lookup(stack + "h.edit(trail, |p| p.at.x▏").matches[0].name, "p.at.x");
assert.equal(lookup(stack + "seq.map(prior.past, |p| p.at.y▏").matches[0].name, "p.at.y");
assert.equal(lookup(typed + "art.run(w, star, |p, e, s| { s.at.x▏").matches[0].name, "s.at.x");
assert.equal(lookup(pair + "let bad: Pair<Star, = no; bad.fi▏").matches, undefined);
const mutable = typed.replace("fn main", "fn visit(mut fn(Star) -> unit see) {} fn paint(Star s) {} fn main");
assert.equal(lookup(mutable + "visit(|s| { s.co▏").matches[0].name, "s.color");
assert.equal(apply(mutable + "visit(pain▏", "paint", true), mutable + "visit(paint▏");
assert.equal(lookup(art + "let clock = art.metronome(120)?; clock.bea▏").matches[0].name, "clock.beat");
assert.equal(lookup(draw + "if e.left { let e = 2; e.▏").matches, undefined);
assert.equal(lookup(draw + "if e.left { let e = 2; } e.ela▏").matches[0].name, "e.elapsed");
assert.equal(lookup(draw + "let mut e: art.Vec2 = cursor; e.▏").matches.length, 2);
assert.equal(lookup(draw + "ok(()) }\nfn main() { e.▏").matches, undefined);
assert.equal(lookup(draw + 'print("e.el▏");'), undefined);
assert.equal(apply(art + "art.star▏", "art.star"), art + "art.star(▏)");
assert.equal(apply(art + "art.star▏ry(1)", "art.star"), art + "art.star▏(1)");
assert.equal(apply(art + "sta▏", "art.stamp", true), art + "art.stamp(▏)");
assert.equal(apply(art + 'print(f"bee {art.cen▏}");', "art.center"), art + 'print(f"bee {art.center(▏)}");');
const both = lookup(art + "art.ce▏").matches.map(choice => choice.name);
assert.ok(both.includes("art.cell") && both.includes("art.center"));
assert.equal(lookup(art + "art.star(p, art.Vec2(10.0, 20.0), ▏").call.arg, 2);
assert.equal(lookup(art + 'art.text(p, x, y, 1, "hi , ))", ▏').call.arg, 5);
assert.equal(lookup(art + "art.frame(1, // )\n ▏").call.arg, 1);
assert.equal(lookup(art + 'art.▏').matches.length, manual.api.filter(e => e.module === "lantern" && e.browser).length);
for (const part of ["// art.▏", '"art.st▏"', '"▏', 'f"art.st▏"', '"say \\"art.▏\\""'])
    assert.equal(lookup(art + part, true), undefined);
for (const part of ["player.art.st▏", "2.▏", "user.st▏", "seq.map▏"])
    assert.ok(!lookup(art + part)?.matches?.length);

const seq = "use std seq as s; use std text as t; fn main() { ";
assert.equal(apply(seq + 's.map(["🌱"], t.low▏', "t.lower"), seq + 's.map(["🌱"], t.lower▏');
assert.equal(apply(seq + 's.map(["🌱"], |x| t.low▏', "t.lower"), seq + 's.map(["🌱"], |x| t.lower(▏)');
assert.equal(lookup(seq + "s.fold([1, 2], 0, |a, b| a + ▏").call.arg, 2);
assert.equal(lookup(seq + "s.map([1], |n| -> result<list<int>, int> { return ▏").call.arg, 1);
assert.equal(lookup(seq + "s.fold(map<text, list<int>>(), 0, ▏").call.arg, 2);
assert.equal(lookup(seq + "s.fold([1, 2], 0, |a,b| a + 1)▏").call, undefined);
assert.equal(apply("fn main() { let p = tween.smo▏", "tween.smooth", true),
    "use std tween;\nfn main() { let p = tween.smooth(▏)");
assert.equal(apply("// use std math;\nfn main() { let p = math.pi▏", "math.pi", true),
    "// use std math;\nuse std math;\nfn main() { let p = math.pi()▏");
assert.equal(apply("fn main() { let xs = list▏", "list", true), "fn main() { let xs = list<▏>()");
assert.deepEqual(lookup("fn print() {} fn main() { print▏", true).matches
    .filter(c => c.name === "print").map(c => c.entry.offset), [3]);
assert.ok(!lookup("fn print( fn main() { print▏", true).matches.some(c => c.name === "print"));
assert.ok(!lookup("▏use lantern; fn main() {}", true).matches);
assert.equal(apply("fn main() { ▏print(1); }", "print", true), "fn main() { print▏(1); }");
const local = "use lantern as art; use std seq;\n// 🦆 fn pretend() {}\n" +
    "copy struct Duck(int id, art.Vec2 spot,);\n" +
    "fn pond(map<int, list<Duck>> by_id,\n    int row, // pond number\n) -> result<Duck> {\n";
const constants = 'const SKY: int = 0x112233;\nconst TAG = "const SLOT = 3;";\nfn main() { ';
assert.equal(apply(constants + "let ink = SK▏", "SKY", true), constants + "let ink = SKY▏");
assert.equal(apply(constants + 'print(f"{TA▏}");', "TAG", true), constants + 'print(f"{TAG▏}");');
assert.equal(lookup(constants + "SK▏", true).matches[0].entry.returns, "int");
assert.equal(lookup(constants + "TA▏", true).matches[0].entry.offset, constants.indexOf("TAG"));
assert.ok(!lookup(constants + "SLO▏", true).matches.some(c => c.name === "SLOT"));
assert.equal(lookup("const FO▏", true).matches, undefined);
const pond = lookup(local + "pond(by_id, ▏").call;
const generic = "fn adapt<T: ord, U>(list<T> items, fn(T) -> U apply) -> list<U> {}\nfn main() { ";
const adapt = lookup(generic + "adapt([2], ▏").call;
assert.equal(adapt.entry.generics, "<T: ord, U>");
assert.equal(lookup(generic.replace("T: ord", "T: add + show") + "adapt([2], ▏").call.entry.generics,
    "<T: add + show, U>");
assert.deepEqual(adapt.entry.types, ["list<T>", "fn(T) -> U"]);
assert.equal(adapt.entry.returns, "list<U>");
assert.equal(apply(generic + "ada▏", "adapt", true), generic + "adapt(▏)");
assert.equal(apply(generic + "adapt([2], int_tex▏", "int_text", true), generic + "adapt([2], int_text▏");
assert.deepEqual(pond.entry.types, ["map<int, list<Duck>>", "int"]);
assert.equal(pond.entry.returns, "result<Duck>");
assert.equal(pond.arg, 1);
assert.equal(pond.entry.offset, local.indexOf("pond"));
assert.equal(apply(local + "Du▏", "Duck", true), local + "Duck(▏)");
assert.equal(lookup(local + "Duck(2, ▏").call.entry.args[1], "spot");
assert.equal(apply(local + "seq.map(rows, po▏", "pond", true), local + "seq.map(rows, pond▏");
const higher = "fn update(mut list<int> xs, fn (int, int) -> int combine, fn() -> int seed,) -> list<int> {}\n" +
    "fn add(int a, int b) -> int { return a + b; }\nfn zero() -> int { return 0; }\nfn main() { ";
assert.deepEqual(lookup(higher + "update([0], ▏").call.entry.types, ["mut list<int>", "fn(int, int) -> int", "fn() -> int"]);
assert.equal(apply(higher + "update([0], ad▏", "add", true), higher + "update([0], add▏");
assert.equal(apply(higher + "update([0], add, ze▏", "zero", true), higher + "update([0], add, zero▏");
assert.equal(apply(higher + "update([0], |a,b| ad▏", "add", true), higher + "update([0], |a,b| add(▏)");
const nested = "fn lookup(map<text, int> m, fn(map<text, int>, text,) -> option<int> read) -> option<int> {}\n";
const read = lookup(nested + "fn main() { lookup(m, ▏").call;
assert.deepEqual(read.entry.args, ["m", "read"]);
assert.equal(read.entry.types[1], "fn(map<text, int>, text,) -> option<int>");
assert.equal(read.entry.returns, "option<int>");
assert.ok(!lookup(local + "pre▏", true).matches.some(c => c.name === "pretend"));
assert.ok(!lookup(local + "art.▏").matches.some(c => c.name === "pond"));
assert.ok(!lookup("fn main() { ▏", true).matches.some(c => !c.entry.browser));
const broken = '// keep\nfn main() { print("🍯"); art.circel(); }';
const col = [...broken.split("\n")[1].split("art.")[0]].length + 1;
const issue = "main.rv:2:" + col + ": unknown function art.circel\n  = did you mean `art.circle`?";
assert.equal(offset(broken, 2, col), broken.indexOf("art."));
const fix = repair(broken, issue);
assert.equal(broken.slice(0, fix.start) + fix.value + broken.slice(fix.end), broken.replace("circel", "circle"));
assert.equal(repair(broken.replace("circel", "circle"), issue), undefined);
const fieldIssue = "main.rv:1:13: unknown field tilte in Job::Post\n  = did you mean `title`?";
const fieldFix = repair("Job::Post::{tilte: x}", fieldIssue);
assert.equal(fieldFix.start, 12);
assert.equal(fieldFix.end, 17);
assert.equal(fieldFix.value, "title");
assert.equal(repair("Job::Post::{title: x}", fieldIssue), undefined);
assert.equal(repair(broken, issue.replace("art.circle", "art.circle();")), undefined);
const imp = repair("// keep\nmath.abs(0.0)", "main.rv:2:1: unknown value math\n  = add `use std math;` at the top of this file");
assert.equal(imp.start, 8);
assert.equal(imp.value, "use std math;\n");
const sequence = repair("q.filtre()", "main.rv:1:3: unknown sequence operation seq.filtre\n  = did you mean `filter`?");
assert.equal(sequence.value, "filter");
console.log("Editor suggestions, aliases, imports, signatures and completion edits passed");
