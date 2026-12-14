// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const build = path.resolve(process.argv[2] || "build");
const {createRunner} = require(path.join(build, "worker.cjs"));
const binary = new WebAssembly.Module(fs.readFileSync(path.join(build, "rustv-frontend.wasm")));
const run = source => createRunner()({binary, source, args:[], stdin:""});
for (const [file, output] of [
    ["../examples/pattern_captures.rv", "Comets opened with 3 and played 2 more games\nBonus for 3\nBonus for 5\n"],
    ["pattern_captures.rv", "teal-teal\nother\n5 from 3\n6 = 6\n3 with 2 left\nautumn\n3 in true\nwhole\n"],
]) {
    const result = run(fs.readFileSync(path.join(__dirname, file), "utf8"));
    assert.ok(!result.error, result.error);
    assert.equal(result.stdout, output);
}
for (const [body, error] of [
    ["match 7 { 1..=9 as n {} 7 {} _ {} }", /unreachable match arm/],
    ["if let some(x) as x = some(1) {}", /duplicate binding x/],
    ["match 4 { 4 as a | 5 as b {} _ {} }", /bind the same names/],
    ["match 3 { 3 as a {} _ {} } print(int_text(a));", /unknown value a/],
]) assert.match(run("fn main() { " + body + " }").error, error);
console.log("Whole-value captures, guard retries, loops and located coverage errors passed in the playground");
