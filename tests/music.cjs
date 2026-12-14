// Compare the interpreter's RustV mixer with the compiled LanternEngine
// game. Check exact sample bits as well as control and rendering behavior.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const {compiledGame} = require("../web/worker.js");
const {createRunner} = require("../build/worker.cjs");
const binary = new WebAssembly.Module(fs.readFileSync(path.join(__dirname, "../build/rustv-frontend.wasm")));
const folder = process.argv[2];

function compare(name, file, steps, assets = [], options = {}) {
    const app = compiledGame(fs.readFileSync(path.join(folder, name + ".wasm")));
    const run = createRunner();
    const source = fs.readFileSync(path.join(__dirname, file), "utf8");
    const input = {args: [], ...options};
    let a = run({binary, source, assets, stdin: "", ...input}), b = app(input);
    let total = 0;
    for (let i = 0; i <= steps.length; i++) {
        if (i) {
            const event = {type: "step", devices: steps[i - 1]};
            a = run(event);
            b = app(event);
        }
        const label = name + " frame " + i;
        for (const output of [a, b]) {
            assert.ok(!output.error && !output.stderr, label + " " + (output.error || output.stderr));
        }
        assert.equal(a.stdout, b.stdout, label);
        assert.deepEqual(a.file, b.file, label + " file output");
        assert.equal(a.game?.number, b.game?.number, label);
        if (!a.game) assert.equal(a.status, b.status, label + " exit status");
        assert.ok(Buffer.from(a.frame.data).equals(Buffer.from(b.frame.data)), label + " RGBA");
        const sound = result => result.effects.find(effect => effect.kind === "stereo");
        assert.equal(sound(a)?.segment, sound(b)?.segment, label + " audio start times");
        const left = sound(a)?.data || new Float32Array(), right = sound(b)?.data || new Float32Array();
        assert.equal(left.length, right.length, label + " samples");
        if (!Buffer.from(left.buffer).equals(Buffer.from(right.buffer))) {
            const at = left.findIndex((v, k) => !Object.is(v, right[k]));
            assert.fail(label + " sample " + at + ", playground " + left[at] + ", SDK " + right[at]);
        }
        total += left.length;
    }
    console.log(name, steps.length + 1, "matching frames and", total, "identical audio samples");
    return {total, stdout: a.stdout};
}

compare("music", "lantern_music.rv", [{}, {}, {}]);
const tea = fs.readFileSync(path.join(__dirname, "../docs/tutorials/tea.json"), "utf8");
assert.equal(compare("tea", "../docs/tutorials/tea.rv", playbackSteps(tea), [], {replay: tea}).total, 105840);
const jumps = fs.readFileSync(path.join(__dirname, "../examples/lantern/sunskip.json"), "utf8");
const rings = compare("sunskip", "../examples/lantern/sunskip.rv", playbackSteps(jumps), [], {replay: jumps});
assert.equal(rings.stdout, "High five!\n");
assert.equal(rings.total, 198450);
const grove = fs.readFileSync(path.join(__dirname, "../examples/lantern/pearlight.json"), "utf8");
assert.deepEqual(compare("pearlight", "../examples/lantern/pearlight.rv", playbackSteps(grove), [], {replay: grove}),
    {total: 458640, stdout: "Harvest home!\n"});
const loopLab = fs.readFileSync(path.join(__dirname, "../docs/tutorials/loop_lab.json"), "utf8");
compare("loop", "../docs/tutorials/loop_lab.rv", playbackSteps(loopLab), [], {replay: loopLab});
compare("stars", "../docs/tutorials/stars.rv", [{}, {dt: 0.035}, {x: 18, y: 5, left: true}, {}]);
const drops = Array.from({length: 76}, () => ({}));
drops[3] = {pressed: ["Space"]};
drops[34] = {leftPressed: true, leftReleased: true};
drops[70] = {pressed: ["R"]};
const stack = "../examples/lantern/stack.rv";
assert.ok(compare("stack", stack, drops).total > 0);
const replay = fs.readFileSync(path.join(__dirname, "../examples/lantern/stack.json"), "utf8");
function playbackSteps(replay) {
    // Runs of identical input can span multiple ticks. Startup plays tick zero.
    const count = JSON.parse(replay).frames.reduce((n, row) => n + (row.ticks ?? 1), 0);
    return Array.from({length: count - 1}, () => ({}));
}
const tape = playbackSteps(replay);
assert.equal(tape.length, 169);
const played = compare("stack", stack, tape, [], {replay});
assert.equal(played.stdout, "Breakfast is served!\n");
assert.ok(played.total > 0);
assert.deepEqual(compare("stack", stack, tape, [], {replay, args: ["--silent"]}),
    {total: 0, stdout: played.stdout});
const hive = fs.readFileSync(path.join(__dirname, "../examples/lantern/honey.json"), "utf8");
assert.deepEqual(compare("honey", "../examples/lantern/honey.rv", playbackSteps(hive), [], {replay: hive}),
    {total: 0, stdout: "Three flowers!\n"});
const trek = fs.readFileSync(path.join(__dirname, "../examples/lantern/peaks.json"), "utf8");
assert.deepEqual(compare("peaks", "../examples/lantern/peaks.rv", playbackSteps(trek), [], {replay: trek}),
    {total: 0, stdout: "Postcard 0042\nPostcard 0043\nPostcard 0044\nPostcard 0043\nPostcard 0042\n"});
const pond = fs.readFileSync(path.join(__dirname, "../examples/lantern/lily.json"), "utf8");
const lights = compare("lily", "../examples/lantern/lily.rv", playbackSteps(pond), [], {replay: pond});
assert.equal(lights.stdout, "Five lights!\n");
assert.ok(lights.total > 0);
const steps = Array.from({length: 132}, () => ({}));
steps.push(
    {pressed: ["Space"]}, {}, {leftPressed: true, x: 215, y: 95}, {}, {keys: ["B"]}, {},
    {keys: ["Q"]}, {}, {leftPressed: true, x: 246, y: 163}, {},
    {keys: ["Space"]}, {}, {keys: ["C"], dt: 0.013}, {}, {keys: ["R"]}, {},
    {keys: ["E"]}, {dt: 0.25}, {dt: 0.125}, {leftPressed: true, x: 214, y: 163}, {},
    {keys: ["B"], dt: 0.045}, {}, {pad: {buttons: [true], axes: [0, 0, 0, 0, 0, 0]}}, {},
);
compare("garden", "../docs/tutorials/garden.rv", steps);
const files = ["boat.png", "greeting.txt", "horn.wav"].map(name => ["ferry/" + name,
    fs.readFileSync(path.join(__dirname, "../docs/tutorials/ferry", name))]);
compare("ferry", "../docs/tutorials/ferry.rv", [
    {leftPressed: true}, ...Array.from({length: 34}, () => ({})), {keys: ["Space"]}, {dt: 0.037}
], files);
const night = fs.readFileSync(path.join(__dirname, "../docs/tutorials/night_line.json"), "utf8");
assert.equal(compare("night", "../docs/tutorials/night_line.rv", playbackSteps(night), [], {replay: night}).total, 97020);
const aurora = fs.readFileSync(path.join(__dirname, "../docs/tutorials/aurora_post.json"), "utf8");
const stamp = fs.readFileSync(path.join(__dirname, "../docs/tutorials/post/aurora.bmp"));
assert.equal(compare("aurora", "../docs/tutorials/aurora_post.rv", playbackSteps(aurora),
    [["post/aurora.bmp", stamp]], {replay: aurora}).total, 326340);
