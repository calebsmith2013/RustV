// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const build = path.resolve(process.argv[2] || "build");
const {createRunner} = require(path.join(build, "worker.cjs"));
const binary = new WebAssembly.Module(fs.readFileSync(path.join(build, "rustv-frontend.wasm")));
const run = source => createRunner()({binary, source, args:[], stdin:""});
assert.match(run("use std json; struct Bag(int n); fn a<T: json>(T x) {} fn main() { a(Bag(1)); }").error,
    /expected a JSON-compatible type/);
assert.match(run("fn a<T: json>(T v) {} fn main() {}").error, /the json bound requires use std json/);
const demo = run(fs.readFileSync(path.resolve(__dirname, "../examples/generic_totals.rv"), "utf8"));
assert.ok(!demo.error, demo.error);
assert.equal(demo.stdout, "Score: 11\nTeam: Blue Birds\nGap: 12\nGap: 8\nGap: 1.5\nGap: 0.75\n");
const outcomes = run(fs.readFileSync(path.join(__dirname, "outcome_pairs.rv"), "utf8"));
assert.equal(outcomes.status, 0, outcomes.error || outcomes.stderr);
assert.equal(outcomes.stdout, "combine\nid=8 3 2 4\n");
for (const expr of ["option.unzip(some((2,)))", "option.collect([1])", "result.partition([some(1)])", "result.collect([false])"]) {
    const bad = run("use std option; use std result; fn main() { " + expr + "; }");
    assert.match(bad.error || "", /optional pair|expected option|expected result/, expr);
}
const readings = `struct Reading(text label);
fn present<T>(option<T> value) -> bool { none() != value }
fn measure() -> option<Reading> { print("once"); some(Reading("ready")) }
`;
const presence = run(readings + `fn main() {
    let empty: option<Reading> = none();
    let full = some(Reading("ready"));
    if empty != none() || none() == full || !present(full) || present(empty) { return; }
    if none() != none() || !(none() == (none())) { return; }
    if (none()) == measure() || false && measure() != none() { return; }
    if let some(item) = full { print(item.label); }
}`);
assert.ok(!presence.error, presence.error);
assert.equal(presence.stdout, "once\nready\n");
const snapshots = run(`eq struct Reading(text label);
copy enum Light { On, Off }
fn main() {
    let a = some(Reading("yes"));
    let b: option<Reading> = none();
    if a == a && b == b && Light::On != Light::Off { print("ok"); }
}`);
assert.ok(!snapshots.error, snapshots.error);
assert.equal(snapshots.stdout, "ok\n");
const empty = run(fs.readFileSync(path.join(__dirname, "empty_payloads.rv"), "utf8"));
assert.ok(!empty.error, empty.error);
assert.equal(empty.stdout, 'vacant\nno ticket\nempty\n{"number":null}\n{}\n');

// Unlike a literal presence check, these operations require equality on
// Reading even when no Reading was created. Do not run a skipped callback.
const declarations = `use std option;
use std result;
struct Reading(text label);
struct Shelf<T>(option<T> slot);
fn blank() -> option<Reading> { none() }
fn require_eq<T: eq>(T item) -> bool { true }
fn make(int item) -> Reading { print("unexpected callback"); Reading("hi") }
fn missing() -> result<int> { err("missing") }
fn converted() -> result<Reading> { let number = missing()?; ok(make(number)) }
fn vacant() -> option<Reading> { let number: option<int> = none(); some(make(number?)) }
`;
for (const body of [
    "let same = blank() == blank();",
    "let a = blank(); let alias = a; let same = alias == alias;",
    "let a: Shelf<Reading> = Shelf(none()); let same = a.slot == a.slot;",
    "let a: option<option<Reading>> = some(none()); let same = a == a;",
    "let a: list<option<Reading>> = [none()]; let same = a[0] == a[0];",
    "let a = list<Reading>(); let same = list_first(a) == list_get(a, 0);",
    "let mut a = list<Reading>(); let same = list_last(a) == list_pop(a);",
    "let mut a = map<int,Reading>(); let same = map_get(a, 2) == map_take(a, 2);",
    'let mut a = map<int,Reading>(); let old = map_set(a, 2, Reading("A")); let same = old == old;',
    "let a = list<Reading>(); let same = a == a;",
    "let a: option<option<Reading>> = none(); let b = option.flatten(a); let same = b == b;",
    "let a = option.filter(blank(), |x| false); let same = a == a;",
    "let a: option<int> = none(); let b = option.map(a, make); let same = b == b;",
    "let a = result.map(missing(), make); let same = a == a;",
    "let same = converted() == converted();",
    "let same = vacant() == vacant();",
    "let a: option<result<Reading>> = none(); if let ok(v) = option.transpose(a) { let same = v == v; }",
    "let a: result<option<Reading>> = ok(none()); let b = result.transpose(a); let same = b == b;",
    'let a = result.map(missing(), |n| Reading("hi")); let same = a == a;',
    'let a = bool_then_some(false, Reading("hi")); let same = a == a;',
    "let a = option.zip(blank(), some(1)); let same = a == a;",
    "let (a, b) = option.unzip(option.zip(blank(), some(1))); let same = a == a;",
    "let a = option.collect(list<option<Reading>>()); let same = a == a;",
    "let a = result.zip(converted(), missing()); let same = a == a;",
    "let a = result.zip_with(missing(), missing(), |a, b| -> Reading { make(a) }); let same = a == a;",
    "let a = result.collect(list<result<Reading>>()); let same = a == a;",
    "let (a, b) = result.partition(list<result<Reading>>()); let same = a == a;",
    "let same = require_eq(blank());",
]) {
    const output = run(declarations + "fn main() { " + body + " }");
    assert.match(output.error || "", /Reading needs an eq or copy/, body);
    assert.doesNotMatch(output.stdout || "", /unexpected callback/, body);
}
for (const [source, expected] of [
    [readings + 'fn main() { let a = some(Reading("x")); let same = a == a; }', /Reading needs an eq or copy/],
    [readings + 'fn main() { let a: option<Reading> = none(); let same = a == a; }', /Reading needs an eq or copy/],
    [readings + 'fn main() { let a: option<list<Reading>> = none(); let same = a != a; }', /Reading needs an eq or copy/],
    [readings + 'fn main() { let b: option<Reading> = none(); let same = b != some(Reading("x")); }', /Reading needs an eq or copy/],
    [readings + 'fn main() { let a = Reading("x"); let same = a == a; }', /Reading needs an eq or copy/],
    ['enum Light { On, Off } fn main() { let b = Light::Off != Light::On; }', /Light needs an eq or copy/],
    ['fn main() { let b = none() == 1; }', /expected option, received int/],
    ["fn a<T: eq + eq>() {} fn main() {}", /duplicate bound eq/],
    ["fn a<T: number>(T x) {} fn main() { a(true); }", /number.*requires int/],
    ["fn a<T: show + add>(T x) {} fn main() { a(false); }", /add.*requires text/],
    ["fn a<T: add + ord>(T x) {} fn main() { a(1.0); }", /totally ordered/],
    ["fn a<T: show>(T x) {} fn main() { a([1]); }", /interpolation requires text/],
    ['struct Pair<T: number>(T value); fn main() { Pair("no"); }', /number.*requires int/],
]) assert.match(run(source).error, expected);
console.log("Playground generic functions, records and combined bounds passed");
