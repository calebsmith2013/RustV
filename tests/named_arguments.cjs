// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {createRunner} = require("../build/worker.cjs");
const binary = new WebAssembly.Module(fs.readFileSync(path.join(__dirname, "../build/rustv-frontend.wasm")));
const run = (source, assets = []) => createRunner()({binary, source, assets, args: [], stdin: ""});
const fixture = run(fs.readFileSync(path.join(__dirname, "named_arguments.rv"), "utf8"));
assert.equal(fixture.status, 0, fixture.error || fixture.stderr);
assert.equal(fixture.stdout, "read 3\nread 1\nread 2\nread 8\ntotal=123 456 24 96\n");
const moduleSource = `module orders;
fn count() -> int { 42 }
pub fn apply<T>(T item, int count, fn(T, int) -> int f) -> int { f(item, count) }
pub fn pair(text key, int amount) -> text { f"{key} {amount}" }
`;
const crossFile = run(`use std json;
use local orders as cart;
fn count() -> int { 4 }
fn main() -> result<unit> {
    let value = cart.apply::<int>(f: |a, b| a * b, count: count(), item: 3);
    print(cart.pair(amount: json.decode("7")?, key: int_text(value)));
    ok(())
}`, [["ops.rv", Buffer.from(moduleSource)]]);
assert.equal(crossFile.status, 0, crossFile.error || crossFile.stderr);
assert.equal(crossFile.stdout, "12 7\n");
for (const [call, error] of [
    ["f(thrid: 3)", /unknown parameter thrid.*\n.*third/],
    ["f(1, first: 2, third: 3)", /supplied more than once/],
    ["f(third: 3, 1, 2)", /positional arguments must come before/],
    ["f(first: 1, second: 2)", /missing argument third/],
    ["f(third:)", /expected a value for argument third/],
    ["f(second: 2, third: false, first: 1)", /expected int/]
]) {
    const bad = run("fn f(int first, int second, int third) {}\nfn main() { " + call + "; }");
    assert.match(bad.error || bad.stderr, error, call);
}
console.log("Browser named calls, argument order, local modules, decoding and callbacks passed");
