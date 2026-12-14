// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {createRunner} = require("../build/worker.cjs");
const binary = new WebAssembly.Module(fs.readFileSync(path.join(__dirname, "../build/rustv-frontend.wasm")));
const run = source => createRunner()({source, binary, args: [], stdin: ""});
for (const [file, expected] of [
    ["tuples", "red 12 14 ok\na 4\nb 3\nred 4 8\n10 2\n"],
    ["comparison_reads", "last first left\n"],
    ["callback_patterns", "a7 c5 12 2\n"],
    ["pair_operations", "seq.zip_exact needs equal lengths, got 3 and 2\n10 3\nduplicate key at entry 2\nb 2\n"],
    ["tuple_json", '{"pair":["A",18446744073709551615],"units":[[0],[1]]}\n7 a true\n']
]) {
    const result = run(fs.readFileSync(path.join(__dirname, file + ".rv"), "utf8"));
    assert.equal(result.status, 0, result.error || result.stderr);
    assert.equal(result.stdout, expected);
}
for (const [body, pattern] of [
    ["let (x, x) = (3, 4);", /duplicate binding x/],
    ["let (a, b, c) = (3, 4);", /tuple pattern/],
    ["let v = (3, 4); print(v.2);", /tuple has 2 fields/],
    ["let v = (3, 4); print(v.01);", /invalid tuple index 01/],
    ["let v: (int, bool) = (3, 4);", /expected bool/],
    ["let mut v = (3, false); v.1 = 2;", /expected bool/],
    ["let mut (x, y) = (3, false); y = 2;", /expected bool/],
    ["let v: (int,) = (1, 2);", /tuple with 1 field,/]
]) {
    const result = run("fn main() { " + body + " }");
    assert.notEqual(result.status, 0, body);
    assert.match(result.error || result.stderr, pattern, body);
}
for (const [pattern, problem] of [
    ["(x, x)", /duplicate binding x/],
    ["(_, true)", /a callback pattern must always match/],
    ["some(value)", /a callback pattern must always match/],
    ["[first, ..]", /a callback pattern must always match/],
    ["(x, y, z)", /tuple pattern/]
]) {
    const result = run("use std seq; fn main() { seq.map([(1, true)], |" + pattern + "| 0); }");
    assert.notEqual(result.status, 0, pattern);
    assert.match(result.error || result.stderr, problem, pattern);
}
for (const input of ["[1]", "[(1,)]", "[(1, 2, 3)]"]) {
    const result = run("use std seq; fn main() { let pair = seq.unzip(" + input + "); }");
    assert.notEqual(result.status, 0, input);
    assert.match(result.error || result.stderr, /seq.unzip expects a list of pairs/, input);
}
console.log("Playground tuple types, patterns, updates, JSON and pair operations passed");
