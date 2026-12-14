// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {createRunner} = require("../build/worker.cjs");
const binary = new WebAssembly.Module(fs.readFileSync(path.join(__dirname, "../build/rustv-frontend.wasm")));
const run = source => createRunner()({source, binary, args: [], stdin: ""});
const result = run(fs.readFileSync(path.join(__dirname, "loop_values.rv"), "utf8"));
assert.equal(result.status, 0, result.error || result.stderr);
assert.equal(result.stdout, "found 5 at 2, 17 10\n");
const decoded = run(`use std json;
fn main() -> result<unit> {
    let numbers: list<int> = loop { if true { break json.decode("[3,5]")?; } };
    print(int_text(numbers[1]));
    ok(())
}`);
assert.equal(decoded.status, 0, decoded.error || decoded.stderr);
assert.equal(decoded.stdout, "5\n");
for (const [body, pattern] of [
    ["break 1;", /break outside a loop/],
    ["loop { while true { break 1; } }", /only loop can break with a value/],
    ["loop { for x in [1] { break x; } }", /only loop can break with a value/],
    ["loop { seq.map([1], |x| { break x; }); }", /break outside a loop/],
    ["let n: int = loop { break false; };", /expected int/],
    ["let x = loop { 42 };", /use break/],
    ["loop {}", /execution limit reached/],
    ["let x = loop { continue; };", /execution limit reached/]
]) {
    const failure = run("use std seq; fn main() { " + body + " }");
    assert.notEqual(failure.status, 0, body);
    assert.match(failure.error || failure.stderr, pattern, body);
}
console.log("Playground loop values, scope, type hints and execution limits passed");
