// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const build = path.resolve(process.argv[2] || "build");
const {createRunner, execute} = require(path.join(build, "worker.cjs"));
const binary = new WebAssembly.Module(fs.readFileSync(path.join(build, "rustv-frontend.wasm")));
const input = (source, options) => ({binary, source, args: [], stdin: "", ...options});
function traceProgram(source, options) {
    const args = input(source, options);
    const normal = execute(args);
    assert.equal(normal.trace, undefined);
    const {trace, ...result} = execute({...args, trace: true});
    assert.deepEqual(result, normal, "inspection must preserve program behavior");
    assert.ok(trace, result.error);
    assert.doesNotThrow(() => JSON.stringify(trace));
    return {trace, ...result};
}

const helper = `module score_board;
pub struct Play(int points);
pub fn twice(int n) -> Play {
    let first = n;
    return Play(first * 2);
}
`;
const main = `use local score_board as board;
fn main() {
    let mut n = 4;
    n += 1;
    let item = board.twice(n);
    print(int_text(item.points));
}
`;
const filename = "levels/solo.rv";
const assets = [[filename, Buffer.from(helper)]];
{
    const traceFrom = {file: filename, line: 4, visit: 1};
    const {trace, stdout} = execute(input(main, {assets, trace: true, traceFrom}));
    assert.equal(stdout, "10\n");
    assert.deepEqual(trace.from, {...traceFrom, hits: 1});
    assert.deepEqual(trace.steps[0].stack, ["main", "score_board.twice"]);
    assert.equal(trace.steps[0].file, filename);
    assert.equal(trace.steps[0].locals[0].value, "5");
    assert.equal(trace.steps.length, 5);
    // Counting statement visits ignores function-return events, even on
    // a line that was also reached as a statement in another source file.
    const skipped = execute(input(main, {assets, trace: true, traceFrom: {...traceFrom, line: 3}}));
    assert.equal(skipped.trace.steps.length, 0);
    assert.equal(skipped.trace.from.hits, 0);
    assert.equal(skipped.stdout, stdout);
    for (const visit of [0, 1.5, "2", Infinity]) {
        const bad = execute(input(main, {assets, trace: true, traceFrom: {...traceFrom, visit}}));
        assert.match(bad.error, /positive visit/);
    }
}
{
    const source = `fn main() {
    let mut total = 0;
    for i in 0..2000 {
        total += i;
    }
    print(int_text(total));
}`;
    const args = input(source, {trace: true});
    const normal = execute(args);
    assert.equal(normal.trace.truncated, true);
    for (const visit of [10, 1999, 2001]) {
        const traceFrom = {file: "main.rv", line: 4, visit};
        const {trace, stdout, status} = execute({...args, traceFrom});
        assert.equal(status, 0);
        assert.equal(stdout, normal.stdout);
        assert.deepEqual(trace.profile, normal.trace.profile);
        assert.deepEqual(trace.from, {...traceFrom, hits: 2000});
        if (visit > 2000) assert.deepEqual(trace.steps, []);
        else assert.equal(trace.steps[0].locals.find(x => x.name === "i").value, String(visit - 1));
        assert.equal(trace.truncated, visit === 10);
        if (visit === 1999) assert.equal(trace.steps.length, 4);
    }
}
{
    const {trace, stdout} = traceProgram(main, {assets});
    assert.equal(stdout, "10\n");
    assert.equal(trace.truncated, false);
    const {steps} = trace;
    assert.deepEqual(steps.map(s => s.line), [3, 4, 5, 4, 5, 3, 6, 2]);
    assert.deepEqual(steps[1].locals, [{name: "n", type: "int", value: "4", mutable: true}]);
    assert.equal(steps[2].locals[0].value, "5");
    assert.deepEqual(steps.slice(3, 6).map(s => s.file), [filename, filename, filename]);
    assert.deepEqual(steps[4].stack, ["main", "score_board.twice"]);
    assert.equal(steps[5].result.type, "score_board.Play");
    assert.equal(steps[5].result.value, "score_board.Play(points = 10)");
    assert.equal(steps[6].stdout, 0);
    assert.equal(steps[7].stdout, stdout.length);
    assert.equal(steps[7].result.type, "unit");
    assert.ok(!JSON.stringify(trace).includes("__rv_local_"));
}
{
    const {trace, stdout} = traceProgram(`use std seq;
fn main() {
    let factor = 2;
    let numbers = seq.map([1, 2], |n| n * factor);
    let mut score = map<text, int>();
    put(score, "🦊", numbers[1]);
    let data = hex"0041ff";
    let maybe = some(numbers);
    let mut total = 0;
    for n in numbers {
        total += n;
    }
    print(f"{total}");
}
`);
    assert.equal(stdout, "6\n");
    const callback = trace.steps.find(s => s.action === "callback");
    assert.deepEqual(callback.stack, ["main", "callback"]);
    assert.deepEqual(callback.locals.map(x => x.value), ["1", "2"]);
    assert.deepEqual(trace.steps.filter(s => s.line === 11).map(s => s.locals[0].value), ["2", "4"]);
    const last = trace.steps.at(-1);
    const locals = Object.fromEntries(last.locals.map(x => [x.name, x.value]));
    assert.equal(locals.total, "6");
    assert.equal(locals.data, 'hex"0041ff" · 3 bytes');
    assert.equal(locals.maybe, "some([2, 4])");
    assert.equal(locals.score, '{"🦊": 4}');
    assert.equal(trace.stdout.slice(0, last.stdout), stdout);
    assert.ok(trace.steps.every(s => s.file === "main.rv" && s.line <= 14), "hide SDK statements");
}
{
    const broken = traceProgram('fn main() {\n    let xs = [1];\n    print(int_text(xs[4]));\n}');
    assert.match(broken.error, /index out of bounds/);
    assert.equal(broken.trace.steps.at(-1).line, 3);
    assert.equal(broken.trace.steps.at(-1).locals[0].value, "[1]");
    const syntax = execute(input("fn main( {", {trace: true}));
    assert.ok(syntax.error && !syntax.trace);
}
{
    const {trace, stdout} = traceProgram(`fn main() {
    let mut sum = 0;
    for n in 0..1600 { sum += n; }
    print(int_text(sum));
}`);
    assert.equal(stdout, "1279200\n");
    assert.equal(trace.truncated, true);
    assert.equal(trace.steps.length, 512);
    assert.deepEqual(trace.profile.lines[0], {file: "main.rv", line: 3, hits: 1601});
    assert.equal(trace.profile.statements, 1603);
    assert.ok(trace.profile.work > trace.profile.statements && trace.profile.work < trace.profile.workLimit);
    const fields = Array.from({length: 20}, (_, i) => "let data" + i + " = message;").join("\n");
    const heavy = traceProgram('use std text;\nfn main(){ let message = text.repeat("🦊", 512);' +
        fields + ' for _ in 0..500 { print("ok"); } }');
    assert.equal(heavy.stdout, "ok\n".repeat(500));
    assert.ok(heavy.trace.truncated && heavy.trace.steps.length < 512);
    assert.ok(Buffer.byteLength(JSON.stringify(heavy.trace.steps)) < 385 * 1024);
    const last = heavy.trace.steps.at(-1);
    assert.equal(last.locals.length, 16);
    assert.equal(last.more, true);
    assert.match(last.locals[0].value, /…/);
    assert.doesNotMatch(last.locals[0].value, /\\ud8|\uFFFD/i);
}
{
    const source = fs.readFileSync(path.join(__dirname, "storage_game.rv"), "utf8");
    const game = createRunner(), reference = createRunner();
    for (const [i, message] of [input(source), {type: "step", devices: {}},
        {type: "step", devices: {keys: ["Space"]}}, {type: "step", devices: {}}].entries()) {
        const active = i % 2 === 0;
        const {trace, ...result} = game({...message, trace: active});
        assert.deepEqual(result, reference(message));
        assert.equal(result.game.number, i);
        if (!active) { assert.equal(trace, undefined); continue; }
        const draw = trace.steps.find(s => s.stack.at(-1) === "draw");
        assert.equal(draw.locals[0].type, "lantern.Frame");
        assert.equal(draw.locals[0].value, "96 × 64");
        assert.equal(draw.depth, 1);
        assert.equal(trace.profile.frame, true);
        assert.ok(trace.profile.space > 0 && trace.profile.space < trace.profile.spaceLimit);
        assert.ok(!JSON.stringify(trace).includes("rgba"));
        if (i) assert.ok(trace.steps.every(s => s.stack[0] === "draw"));
    }
    assert.deepEqual(game({type: "dispose"}), {});
}
console.log("Trace snapshots passed scopes, callbacks, local modules, errors, limits and Lantern frame parity");
