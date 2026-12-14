// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {createRunner} = require("../build/worker.cjs");
const binary = new WebAssembly.Module(fs.readFileSync(path.join(__dirname, "../build/rustv-frontend.wasm")));
const run = source => createRunner()({binary, source, args: [], stdin: ""});
const fixture = run(fs.readFileSync(path.join(__dirname, "map_operations.rv"), "utf8"));
assert.equal(fixture.status, 0, fixture.error || fixture.stderr);
assert.equal(fixture.stdout, "read a\nread b\ncombine a\ncombine b\nmerge a\n3 changes\n");
const capture = run(`use std collections as c;
struct Entry(int total);
fn main() -> result<unit> {
    let original = map[1 => Entry(3)];
    let one = c.update(original, 1, |v| some(Entry(option_unwrap_or(v, Entry(0)).total + 2)));
    let other = c.merge_with(one, original, |_, a, b| Entry(a.total + b.total));
    let table = c.map_values(other, |k, item| (item.total, k));
    let some((total, key)) = map_get(table, 1) else { return err("missing"); };
    print(f"{key} {total}");
    ok(())
}`);
assert.equal(capture.stdout, "1 8\n", capture.error || capture.stderr);
for (const [call, error] of [
    ["map_vlaues(map[2 => 4], |_, x| x)", /did you mean `map_values`/],
    ["map_values(map[2 => 4], |x| x)", /inline callback must take 2 arguments/],
    ["merge_with(map[1 => 2], map[2 => 3], |x, y| x)", /inline callback must take 3 arguments/],
    ["keys_by_value(map[1 => 2.0])", /ordered/],
    ["update(map[2 => 5], 1, |_| false)", /expected option/]
]) {
    const failure = run("use std collections; fn main() { collections." + call + "; }");
    assert.match(failure.error || failure.stderr, error, call);
}
console.log("Browser ordered map callbacks, aggregation, errors and snapshots passed");
