// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const cp = require("node:child_process");
const {createRunner} = require("../build/worker.cjs");
const {compiledGame} = require("../web/worker.js");
const root = path.resolve(__dirname, "..");
const binary = new WebAssembly.Module(fs.readFileSync(path.join(root, "build/rustv-frontend.wasm")));
const run = source => createRunner()({source, binary, args: [], stdin: ""});
const expected = '{"levels":[{"name":"Orchard","coins":18446744073709551615}],"names":{"2":"A","12":"B"},"badges":[3,8],"icon":[0,255],"delta":-9223372036854775808}\nGrove 7\n';
const program = fs.readFileSync(path.join(__dirname, "typed_json.rv"), "utf8");
const result = run(program);
assert.equal(result.status, 0, result.error || result.stderr);
assert.equal(result.stdout, expected);
const sparse = run(fs.readFileSync(path.join(__dirname, "sparse_records.rv"), "utf8"));
assert.equal(sparse.status, 0, sparse.error || sparse.stderr);
const prefix = 'use std json; json struct Data(list<int> scores); fn main() -> result<unit> { ';
const mismatch = run(prefix + 'let n: Data = json.decode("{\\"scores\\":[1,true]}")?; return ok(()); }');
assert.match(mismatch.stderr, /\$\.scores\[1\].*expected int/);
const unclear = run(prefix + 'let n = json.decode("[]")?; return ok(()); }');
assert.match(unclear.error, /give json.decode a type/);
const saves = fs.readFileSync(path.join(__dirname, "versioned_storage.rv"), "utf8");
const saved = run(saves);
assert.equal(saved.status, 0, saved.error || saved.stderr);
assert.equal(saved.stdout, '{"level":2,"stars":3}\n');
console.log("Playground typed JSON and versioned saves passed");
if (process.argv[2]) {
    const compiler = path.resolve(process.argv[2], "rustv1");
    const dir = fs.mkdtempSync(path.join(os.tmpdir(), "typed json "));
    try {
        const application = 'use lantern;\n' + program.replace('let land =',
            'let page = lantern.frame(64, 32)?;\n    lantern.clear(page, 0x163451);\n    let land =');
        fs.writeFileSync(path.join(dir, "main.rv"), application);
        assert.equal(run(application).stdout, expected);
        const exec = (...args) => cp.execFileSync(compiler, args, {cwd: dir, encoding: "utf8", timeout: 90000});
        assert.equal(exec("run", "main.rv"), expected);
        exec("web", "main.rv", "-o", "level.wasm");
        const wasm = compiledGame(fs.readFileSync(path.join(dir, "level.wasm")))({args: []});
        assert.equal(wasm.stdout, expected, wasm.error || wasm.stderr);
        assert.equal(wasm.frame.width, 64);
        const progress = 'use lantern;\n' + saves.replace('let app =',
            'let page = lantern.frame(32, 32)?; lantern.clear(page, 0x123456); let app =');
        fs.writeFileSync(path.join(dir, "main.rv"), progress);
        exec("web", "main.rv", "-o", "progress.wasm");
        const restored = compiledGame(fs.readFileSync(path.join(dir, "progress.wasm")))({args: []});
        assert.equal(restored.stdout, saved.stdout, restored.error || restored.stderr);
        const tools = fs.readFileSync(path.join(__dirname, "sequence_tools.rv"), "utf8");
        const check = tools.replace("use std test;", "use lantern;")
            .replace("fn main()", "fn verify<T: eq>(T a, T b) { if a != b { print(\"mismatch\"); } }\nfn main()")
            .replaceAll("test.equal(", "verify(")
            .replace("let part =", "let page = lantern.frame(32, 32)?; lantern.clear(page, 0); let part =");
        fs.writeFileSync(path.join(dir, "main.rv"), check);
        exec("web", "main.rv", "-o", "text.wasm");
        const lines = compiledGame(fs.readFileSync(path.join(dir, "text.wasm")))({args: []});
        assert.equal(lines.stdout, "Sequences passed\n", lines.error || lines.stderr);
        console.log("Native and compiled WebAssembly typed JSON matched the playground");
    } finally { fs.rmSync(dir, {recursive: true, force: true}); }
}
