// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {createRunner} = require("../build/worker.cjs");
const binary = new WebAssembly.Module(fs.readFileSync(path.join(__dirname, "../build/rustv-frontend.wasm")));
const run = (source, trace) => createRunner()({binary, source, trace, args: [], stdin: ""});
const source = fs.readFileSync(path.join(__dirname, "try_blocks.rv"), "utf8");
const fixture = run(source, true);
assert.equal(fixture.status, 0, fixture.error || fixture.stderr);
assert.equal(fixture.stdout, "15 10 11 2\n");
assert.ok(fixture.trace.steps.some(s => s.locals.some(v => v.name === "boxed" && v.value === "some(none())")));
const typed = run(fs.readFileSync(path.join(__dirname, "try_blocks_json.rv"), "utf8"));
assert.equal(typed.stdout, "37 12 true\n", typed.error || typed.stderr);
for (const [statement, expected] of [
    ["let a = try result { some(2)? };", /try result needs a result before \?/],
    ['let a = try option { parse_int("9")? };', /try option needs an option before \?/],
    ["let a = try option { 3? };", /\? expects an option or result/],
    ["let a = try option { break; };", /break outside a loop/],
    ["let a = try result { let b = 1; b }; print(int_text(b));", /unknown value b/],
    ["let a = try option { [2][4] };", /index out of bounds/],
    ["let a = try result { loop {} };", /execution limit/]
]) {
    const failure = run("fn main() { " + statement + " }");
    assert.notEqual(failure.status, 0, statement);
    assert.match(failure.error || failure.stderr, expected, statement);
}
console.log("Browser try blocks, nested propagation, typed values, trace and control flow passed");
