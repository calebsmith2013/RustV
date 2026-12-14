// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {createRunner} = require("../build/worker.cjs");
const binary = new WebAssembly.Module(fs.readFileSync(path.join(__dirname, "../build/rustv-frontend.wasm")));
const run = source => createRunner()({source, binary, args: [], stdin: ""});
for (const [file, expected] of [
    ["type_aliases", "size 4 5 4\nenabled true\n"],
    ["alias_json", '{"values":[["a",7],["b",9]]}\n']
]) {
    const result = run(fs.readFileSync(path.join(__dirname, file + ".rv"), "utf8"));
    assert.equal(result.status, 0, result.error || result.stderr);
    assert.equal(result.stdout, expected);
}
const generic = run("type T = text; type Duo<T> = (T, T); fn f<T>(T x) -> Duo<T> { (x, x) } " +
    'fn main() { let (a, b): Duo<int> = f(3); let c: T = "ok"; print(f"{a} {b} {c}"); }');
assert.equal(generic.stdout, "3 3 ok\n", generic.error);
const files = createRunner()({
    source: 'use local data as d; fn main(){ let pair: d.Entry<int> = ("count", 4); print(f"{pair.0} {pair.1}"); }',
    binary, args: [], stdin: "", assets: [["data.rv", new TextEncoder().encode(
        "module data; type Key = text; pub type Entry<T> = (Key, T);")]]
});
assert.equal(files.stdout, "count 4\n", files.error);
for (const [source, message] of [
    ["type Bad = option<Bad>; fn main() {}", /recursive type alias Bad/],
    ["type A = B; type B = A; fn main() {}", /recursive type alias B/],
    ["type Pair<T> = (T,T); fn main() { let a: Pair = (1,2); }", /Pair expects 1 type argument/],
    ["type Pair<T> = (T,T); fn main() { let a: Pair<int, text> = (1,2); }", /Pair expects 1 type argument/],
    ["type Id = int; fn main() { let n: Id = true; }", /expected int/]
]) {
    const result = run(source);
    assert.match(result.error || result.stderr, message, source);
}
console.log("Playground generic type aliases and typed JSON passed");
