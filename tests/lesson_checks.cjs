// SPDX-License-Identifier: GPL-3.0-only
// Run the unmodified and solved challenges through the shipped interpreter.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const build = path.resolve(__dirname, "../build");
const {createRunner} = require(path.join(build, "worker.cjs"));
const binary = new WebAssembly.Module(fs.readFileSync(path.join(build, "rustv-frontend.wasm")));
const assignment = fs.readFileSync(path.join(build, "site/compiled/manual.js"), "utf8");
const manual = JSON.parse(assignment.slice(assignment.indexOf(" = ") + 3).trim().replace(/;$/, ""));
const answers = fs.readFileSync(path.join(__dirname, "lesson_solutions.rv"), "utf8");
const lessons = manual.lessons.filter(item => item.checks);

const run = createRunner();
function trial(source, checks, options) {
    const result = run({binary, source, checks, args: [], stdin: "", ...options});
    assert.equal(result.error, undefined);
    assert.equal(result.status, 0);
    assert.equal(result.stderr, "");
    assert.equal(result.checks.length, checks.cases.length);
    return result;
}

let total = 0;
assert.ok(lessons.length > 0);
for (const {id, source, output, goal, checks} of lessons) {
    const fn = new RegExp("^fn " + checks.name + "\\([^]*?^}", "m");
    const solution = source.replace(fn, answers.match(fn)[0]);
    assert.notEqual(source, solution);
    const first = trial(source, checks);
    assert.equal(first.stdout, output, id);
    const missed = first.checks.findIndex(row => !row.pass);
    assert.ok(missed >= 0 && first.checks.some(row => row.pass), id);
    const traced = trial(source, checks, {trace: true, traceCase: missed});
    assert.deepEqual(traced.checks, first.checks);
    assert.ok(traced.trace.steps.length && traced.trace.steps.at(-1).stack.includes(checks.name));
    assert.equal(traced.trace.stdout, "");
    const solved = trial(solution, checks);
    assert.equal(solved.stdout, goal, id);
    assert.deepEqual(solved.checks.filter(row => !row.pass), [], id);
    const fake = trial("fn main() { print(" + JSON.stringify(goal.trimEnd()) + "); }", checks);
    assert.ok(fake.checks.every(row => !row.pass && row.error.includes(checks.name)), id);
    total += solved.checks.length;
}

const cases = {name: "signal", cases: [{args: [false], expected: 3}, {args: [true], expected: 4}]};
const isolated = trial('fn signal(bool b) -> int { print("hidden"); if b { return 4; } 2 / 0 }\nfn main() { print("visible"); }', cases);
assert.equal(isolated.stdout, "visible\n");
assert.match(isolated.checks[0].error, /zero/);
assert.equal(isolated.checks[1].pass, true);
const wrong = trial('fn signal(int n) -> int { n }\nfn main() {}', cases);
assert.ok(wrong.checks.every(row => !row.pass && row.error.includes("int")));
const broken = run({binary, args: [], stdin: "", source: "fn main( {", checks: cases});
assert.ok(broken.error && !broken.checks);

console.log(lessons.length, "starters, traces, solutions and", total, "function cases passed");
