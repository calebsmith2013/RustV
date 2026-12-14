// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {createRunner} = require("../build/worker.cjs");
const binary = new WebAssembly.Module(fs.readFileSync(path.join(__dirname, "../build/rustv-frontend.wasm")));
const run = source => createRunner()({source, binary, args: [], stdin: ""});
for (const [file, expected] of [
    ["type_arguments", "x 11 12 11\n"],
    ["type_arguments_json", "requests 7 hits 5 misses 2\n"]
]) {
    const result = run(fs.readFileSync(path.join(__dirname, file + ".rv"), "utf8"));
    assert.equal(result.status, 0, result.error || result.stderr);
    assert.equal(result.stdout, expected);
}
for (const [statement, expected] of [
    ["let p = pair::<int>(1, 2);", /pair expects 2 type arguments/],
    ["let p = pair::<int, int>(1, true);", /expected int/],
    ["let p = pair::<>(1, true);", /expected at least one type argument/],
    ["let p = Boxed::<int>(true);", /expected int/],
    ["let p = Boxed::<int>::{item: true};", /expected int/],
    ["let p = some::<text>(true);", /expected text/],
    ["let p = err::<int>(false);", /expected text/],
    ["let mut items = empty::<int>(); push(items, true);", /expected int/],
    ["let p = f::<bool>();", /expects 0 type arguments/]
]) {
    const source = "fn main() { " + statement + " }\n" +
        "fn pair<A,B>(A a, B b) -> (A,B) { (a,b) } struct Boxed<T>(T item); " +
        "fn empty<T>() -> list<T> { list<T>() } fn f() -> int { 0 }";
    const failure = run(source);
    assert.match(failure.error || failure.stderr, expected, statement);
}
console.log("Playground explicit type arguments, constructors and decoders passed");
