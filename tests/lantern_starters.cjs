// SPDX-License-Identifier: GPL-3.0-only
// Run the exact files created by the CLI through the browser test worker.
"use strict";
const assert = require("node:assert/strict");
const {execFileSync} = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const build = path.resolve(__dirname, "../build");
const driver = path.resolve(process.argv[2] || path.join(build, "rustv1"));
const {createRunner} = require(path.join(build, "worker.cjs"));
const run = createRunner();
const manual = fs.readFileSync(path.join(build, "site/compiled/manual.js"), "utf8");
const lessons = JSON.parse(manual.slice(manual.indexOf(" = ") + 3).trim().replace(/;$/, "")).lessons;
const samples = new Map(lessons.filter(item => item.gallery).map(item => [item.source, item.starterTests]));
const binary = new WebAssembly.Module(fs.readFileSync(path.join(build, "rustv-frontend.wasm")));
const work = fs.mkdtempSync(path.join(os.tmpdir(), "RustV sample tests "));
const cli = (...args) => execFileSync(driver, args, {cwd: work, encoding: "utf-8", timeout: 30000});
let projects = 0, cases = 0;
try {
    for (const {name, tests} of JSON.parse(cli("new", "--lantern", "--list", "--json"))) {
        cli("new", "--lantern", "--template", name, "--with-tests", name);
        const folder = path.join(work, name);
        const source = fs.readFileSync(path.join(folder, "main.rv"), "utf8");
        const assets = [];
        for (const file of fs.readdirSync(folder, {recursive: true})) {
            const item = path.join(folder, file);
            if (file === "main.rv" || file === "RustV.toml" || !fs.statSync(item).isFile()) continue;
            assets.push([file.split(path.sep).join("/"), fs.readFileSync(item)]);
        }
        const included = assets.filter(([file]) => file.endsWith("_test.rv"));
        assert.deepEqual(included.map(([file]) => file).sort(), [...tests].sort(), name);
        const bundled = samples.get(source).map(([key, data]) =>
            [Buffer.from(key, "base64").toString("utf8"), Buffer.from(data, "base64")]);
        assert.deepEqual(new Map(bundled), new Map(included), name);
        const names = cli("test", "--list", name).trim().split("\n").map(line => line.split(" ")[0]);
        const result = run({type: "tests", binary, source, assets, args: [], stdin: "", testNames: names});
        assert.equal(result.status, 0, name + "\n" + (result.error || result.stdout));
        assert.deepEqual(result.tests.map(t => t.name), names, name);
        assert.ok(names.includes("test_arrival"), name);
        cases += names.length;
        projects++;
    }
    assert.ok(projects > 0);
    assert.equal(projects, samples.size);
    console.log(projects, "Lantern starters passed", cases, "generated tests in the browser worker");
} finally {
    fs.rmSync(work, {recursive: true, force: true});
}
