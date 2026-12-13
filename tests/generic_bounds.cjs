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
for (const [source, expected] of [
    ["fn a<T: eq + eq>() {} fn main() {}", /duplicate bound eq/],
    ["fn a<T: number>(T x) {} fn main() { a(true); }", /number.*requires int/],
    ["fn a<T: show + add>(T x) {} fn main() { a(false); }", /add.*requires text/],
    ["fn a<T: add + ord>(T x) {} fn main() { a(1.0); }", /totally ordered/],
    ["fn a<T: show>(T x) {} fn main() { a([1]); }", /interpolation requires text/],
    ['struct Pair<T: number>(T value); fn main() { Pair("no"); }', /number.*requires int/],
]) assert.match(run(source).error, expected);
console.log("Playground generic functions, records and combined bounds passed");
