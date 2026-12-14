// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const build = path.resolve(process.argv[2] || "build");
const example = path.resolve(__dirname,"../examples/modules");
const {createRunner} = require(path.join(build, "worker.cjs"));
const binary = new WebAssembly.Module(fs.readFileSync(path.join(build, "rustv-frontend.wasm")));
const read = name => fs.readFileSync(path.join(example, name), "utf8");
const assets = ["day.rv","rewards.rv","night.rv"].map(name=>[name,Buffer.from(read(name))]);
const run = (source, helpers=assets)=>createRunner()({binary, source, assets:helpers, args:[], stdin:""});
const good = read("main.rv");
for (const files of [assets, assets.slice().reverse()]) {
    const result = run(good, files);
    assert.ok(!result.error,result.error);
    assert.equal(result.stdout,"Day 32 / Night 26\nBase 13\nCoins 5\n");
}
const missing = run(good.replace("day.reward", "day.rewadr"));
assert.match(missing.error, /main\.rv:\d+:\d+: unknown member of module deliveries rewadr.*\n.*reward/);
const hidden=run("use local night;\nfn main(){night.bonus();}");
assert.match(hidden.error,/night.bonus is private/);
assert.ok(!hidden.error.includes("__rv_local_"));
const problem=run(good,assets.map(([name, data])=>[name, name==="rewards.rv" ?
    Buffer.from(data.toString().replace("bonus()", "bonus(3)")):data]));
assert.match(problem.error,/rewards\.rv:\d+:\d+: .*deliveries.bonus/);
console.log("Playground local modules, aliases, shared private functions and located errors passed");
