// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const root = path.resolve(__dirname, "..");
const {createRunner} = require(path.join(root, "build/worker.cjs"));
const binary = new WebAssembly.Module(fs.readFileSync(path.join(root, "build/rustv-frontend.wasm")));
const run = createRunner();
const sign = fs.readFileSync(path.join(root, "docs/tutorials/test-a-sign.rv"), "utf8");
const fixture = fs.readFileSync(path.join(root, "docs/tutorials/tests/fixtures/greeting.txt"));
function execute(source, files) {
    return run({binary, source, args: [], stdin: "", assets: Object.entries(files).map(([k, v]) => [k, Buffer.from(v)])});
}
const files = {"tests/fixtures/greeting.txt": fixture};
assert.equal(execute(sign, files).stdout, "HELLO\n");
assert.match(execute(sign, {}).stderr, /tests\/fixtures\/greeting\.txt/);
const checks = sign.replace('print(sign(test.fixture("greeting.txt")?));', 'test_source_size()?; test_greeting()?;');
assert.match(execute(checks, files).error, /expected "HELLO!", received "HELLO"/);
assert.equal(execute(checks.replace("text.upper(word)", 'text.upper(word) + "!"'), files).status, 0);

const source = "fn main() -> result<unit> { verify() }";
const helper = String.raw`use std test;
fn verify() -> result<unit> {
    test.equal(test.fixture("small/雪.txt")?, "⛵\n");
    test.equal(test.fixture_bytes("bad")?, hex"80ff");
    test.equal(test.fixture("empty")?, "");
    test.expect(is_err(test.fixture("bad")), "UTF-8");
    for path in ["", "../secret", "small/../../secret", "/secret", "C:/secret", "..\\secret", "missing"] {
        test.expect(is_err(test.fixture(path)), "rejected fixture");
    }
    return ok(());
}`;
const nested = execute(source, {"sub/file.rv": helper, "tests/fixtures/small/雪.txt": "⛵\n",
    "tests/fixtures/empty": "", "tests/fixtures/bad": [128, 255], "tests/secret": "private"});
assert.equal(nested.status, 0, nested.error || nested.stderr);
console.log("Browser text, binary, nested and invalid fixtures and assertion messages passed");
