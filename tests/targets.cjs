// SPDX-License-Identifier: GPL-3.0-only
// Exercise the same catalog and source files that the offline manual ships.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {scan, commands} = require("../docs/targets.js");
const {projectFiles, projectPage, isTestSource, applicationFiles} = require("../docs/project.js");
const site = process.env.RUSTV_DOCS || path.join(__dirname, "../build/site");
const source = fs.readFileSync(path.join(site, "compiled/manual.js"), "utf8");
const manual = JSON.parse(source.slice(source.indexOf(" = ") + 3).trim().replace(/;$/, ""));
const entries = new Map(manual.api.map(entry => [entry.name, entry]));
const ui = fs.readFileSync(path.join(__dirname, "../docs/targets.js"), "utf8");
for (const [, key, anchor] of ui.matchAll(/href="#guide\/([\w-]+)(?:\/([\w-]+))?"/g)) {
    const page = manual.pages[key];
    assert.ok(page && (!anchor || page.headings.some(item => item.anchor === anchor)), key + "/" + anchor);
}
const inspect = (source, assets) => scan({source, assets}, entries, manual.targetProfiles);
const files = obj => Object.entries(obj).map(([key, data]) => [key, Buffer.from(data)]);
const library = inspect('fn name() -> text { "fn test_fake() {}" } // fn test_comment() {}',
    files({"tests/numbers.rv": "fn test_one() {} fn\ntest_two() {} fn bench_three() {}"}));
assert.equal(library.testCount, 2);
assert.equal(library.testFiles, 1);
for (const file of ["tests/score.rv", "a.test.rv", "score_test.rv", "_test.rv"]) assert.ok(isTestSource(file), file);
for (const file of ["tests/.hidden.rv", "tests/example/demo.rv", "lib/score.test.rv", ".hidden_test.rv",
    "src/tests/preview.rv", "tests/fixtures/score.txt", "testing.rv", "test.rv"]) assert.ok(!isTestSource(file), file);
const mixedFiles = files({"score_test.rv": "use std http; fn test_score() { http.get(); }",
    "logic/score.rv": "fn score() -> int { 42 }", "tests/fixtures/a.txt": "hello"});
assert.deepEqual(applicationFiles(mixedFiles), mixedFiles.slice(1));
const running = inspect("use lantern; fn main() { lantern.sketch(game); }", mixedFiles);
assert.ok(running.playable && !running.blockers.size && running.testCount === 1);
assert.ok(commands(running).includes("rustv test"));
assert.ok(commands(running).includes("rustv play --tests"));
const page = JSON.parse(projectPage("@@OPTIONS@@", "", {source: "", assets: mixedFiles}));
assert.deepEqual(projectFiles(page.files).map(([name]) => name), ["logic/score.rv", "tests/fixtures/a.txt"]);
assert.deepEqual(commands(library), ["rustv check --lib", "rustv test"]);
assert.deepEqual(commands(library, true), ["rustv check --lib", "rustv test"]);
const helper = [
    "module distance;",
    "use std http as web;",
    'fn fetch() { let marker = "⛵"; web.get("test"); }',
].join("\r\n");
const project = inspect([
    "use local distance as http;",
    "use std text as label;",
    'fn main() { http.get(); print(f"{label.trim(title)}"); }',
    "// use sdk zip_writer; http.get();",
    'fn name() -> text { "use rust url; use native; http.get()" }',
].join("\n"), files({"src/boat.rv": helper, "scene.txt": "use native;"}));
assert.equal(project.files, 2);
assert.ok(project.calls.has("text.trim"));
assert.deepEqual([...project.full], ["http"]);
assert.deepEqual([...project.blockers.keys()], ["http.get"]);
const {file, start, end, line} = project.blockers.get("http.get");
assert.equal(file, "src/boat.rv");
assert.equal(line, 3);
assert.equal(helper.slice(start, end), "web.get");
assert.deepEqual(commands(project), ["rustv doctor --quick", "rustv check", "rustv run"]);

const mixed = inspect([
    "use std json; use std qr; use std raster; use std sdl;",
    "use sdk zip_writer as box; use rust url as address;",
    "fn main() { json.read_zstd(path); box.create([], 100); address.parse(txt); }",
].join("\n"));
assert.deepEqual([...mixed.packages], ["zip_writer"]);
assert.deepEqual([...mixed.crates], ["url"]);
assert.deepEqual([...mixed.graphics], ["qr", "raster", "sdl"]);
assert.deepEqual([...mixed.full], ["json.read_zstd"]);
assert.ok(mixed.blockers.has("zip_writer.create"));
assert.ok(mixed.blockers.has("use rust url"));
assert.ok(!mixed.calls.has("url.parse"));
assert.equal(inspect("use std json; fn main() {}").full.size, 0);
assert.equal(inspect("use std encoding; fn main() { encoding.open_aes256_gcm(a,b,c,d); }").full.size, 0);
assert.ok(inspect("use lantern engine;").host);
assert.ok(inspect("use native;").native);
assert.deepEqual(commands(inspect("use native;")), ["rustv doctor --quick"]);
assert.deepEqual(commands(inspect("fn answer() -> int { 42 }")), ["rustv check --lib"]);
assert.deepEqual(commands(inspect('fn main() { print("ok"); }'), true), ["rustv check", "rustv test", "rustv run"]);
const game = inspect("use lantern as art; use std regex; fn main() { art . sketch(draw); }");
assert.ok(game.playable && game.engine && game.graphics.has("lantern"));
assert.deepEqual([...game.excluded], ["regex"]);
assert.deepEqual(commands(game), ["rustv doctor --quick", "rustv check", "rustv play"]);
assert.ok(!inspect("use lantern; use sdk gzip; fn main() { lantern.frame(10, 10); }").playable);
assert.ok(!inspect('fn print(text name) {} fn main() { print("my version"); }').calls.size);
assert.ok(inspect('use std seq; use std text as t; fn main() { seq.map(words, t.lower); }').calls.has("text.lower"));
assert.ok(!inspect("use local place as http; fn main() { http.get(); }").calls.size);
assert.ok(!inspect("use std desktop; fn main() {}").blockers.size); // Only imports require the full SDK here.

let examples = 0, games = 0;
for (const program of [...manual.lessons, ...manual.guideExamples]) {
    const report = inspect(program.source, projectFiles(program.files || []));
    assert.equal(report.blockers.size, 0, program.id + " " + [...report.blockers.keys()]);
    if (program.live) {
        assert.ok(report.playable && commands(report).includes("rustv play"), program.id);
        games++;
    }
    examples++;
}
for (const guide of Object.values(manual.apiGuides)) {
    for (const topic of guide.topics.filter(item => item.play)) {
        const report = inspect(topic.source);
        assert.equal(report.blockers.size, 0, topic.id + " " + [...report.blockers.keys()]);
        examples++;
    }
}
assert.ok(examples > 300 && games > 15);
console.log(examples, "runnable examples including", games, "live programs passed project target checks");
