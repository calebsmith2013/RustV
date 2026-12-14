// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const build = path.resolve(process.argv[2] || "build");
const {createRunner} = require(path.join(build, "worker.cjs"));
const binary = new WebAssembly.Module(fs.readFileSync(path.join(build, "rustv-frontend.wasm")));
const run = source => createRunner()({binary, source, args:[], stdin:""});
const demo = run(fs.readFileSync(path.resolve(__dirname, "../examples/generic_totals.rv"), "utf8"));
assert.ok(!demo.error, demo.error);
assert.equal(demo.stdout, "Score: 11\nTeam: Blue Birds\nGap: 12\nGap: 8\nGap: 1.5\nGap: 0.75\n");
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
