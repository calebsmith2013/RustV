// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {createRunner} = require("../build/worker.cjs");
const binary = new WebAssembly.Module(fs.readFileSync(path.join(__dirname, "../build/rustv-frontend.wasm")));
const run = source => createRunner()({source, binary, args: [], stdin: ""});
for (const [name, expected] of [
    ["collection_literals", "read 1\nread 2\nread 1\nread 3\n4 5 11\n"],
    ["collection_literals_json", "5 3 2\n"],
    ["comprehensions", "bound 0\nbound 6\nread 2\nread bad\ncollected\n"],
    ["signed", "-9223372036854775808 -3 acbdx\n"]
]) {
    const result = run(fs.readFileSync(path.join(__dirname, name + ".rv"), "utf8"));
    assert.equal(result.status, 0, result.error || result.stderr);
    assert.equal(result.stdout, expected);
}
const generic = run(`use std grid;
struct Row<T>(list<T> items);
fn count<K: ord, V>(map<K, V> m) -> int { map_len(m) }
fn main() -> result<unit> {
    let data = grid.from_rows([for line in ["ab", "cd"] { [for ch in line { ch }] }])?;
    let row = Row([for i in 0..2 { i + 3 }]);
    let keys = count(map["k" => row.items[1]]);
    let other = count(map[3 => true]);
    print(f"{data.width} {keys} {other}");
    ok(())
}`);
assert.equal(generic.status, 0, generic.error || generic.stderr);
assert.equal(generic.stdout, "2 1 1\n");
const typed = run(`use std json;
fn main() -> result<unit> {
    let rows = map<text, list<int>>["a" => json.decode("[3,5]")?];
    let numbers = list<int>[for n in ["1","2"] { json.decode(n)? }];
    let tags = set<int>[for n in numbers { json.decode(int_text(n))? }];
    let some(pair) = map_get(rows, "a") else { return err("missing"); };
    print(f"{pair[1]} {set_len(tags)}");
    ok(())
}`);
assert.equal(typed.status, 0, typed.error || typed.stderr);
assert.equal(typed.stdout, "5 2\n");
for (const [expr, pattern] of [
    ['map["a", 1]', /expected =>/],
    ["set[..]", /expected a set expression/],
    ["map[for n in 0..2 { n }]", /needs a \(key, value\) pair/],
    ["map[1.0 => 2]", /ordered/],
    ["map[1 => 2, 2 => false]", /expected int/],
    ["set[1, false]", /expected int/],
    ["list<int>[false]", /expected int/],
    ["map[1 => 3, ..set[3]]", /expected map/],
    ["set[1, ..[2,3]]", /expected set/],
    ["set[for i in 0..20000 { i }]", /collection is too large|execution limit/]
]) {
    const bad = run("fn main() { let v = " + expr + "; }");
    assert.notEqual(bad.status, 0, expr);
    assert.match(bad.error || bad.stderr, pattern, expr);
}
console.log("Browser collection literals, typed JSON, comprehensions and scope passed");
