// Test the actual application modules in the same worker as the HTML file.
"use strict";
const {compiledGame} = require("../../web/worker.js");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const [root, demo] = process.argv.slice(2);
const checks = {};
function open(name, options = {}, allowError = false) {
    const bytes = fs.readFileSync(path.join(root, name + ".wasm"));
    const wasm = new WebAssembly.Module(bytes);
    assert.deepEqual(WebAssembly.Module.imports(wasm), []);
    const game = compiledGame(bytes);
    const first = game({args: [], ...options});
    if (!allowError) assert.ok(!first.error, first.error);
    return {first, step: (devices = {}, saves) => game({type: "step", devices, saves})};
}
require("./game_storage.cjs")(options => open("saves", options));
function save(name, number, result, tape) {
    const {frame: {width, height, data}, stdout} = result;
    const id = name + "-" + number + "-" + (checks[name] || []).length + ".rgba";
    fs.writeFileSync(path.join(root, id), data);
    (checks[name] ??= []).push({frame: number, width, height, file: id, stdout, tape});
}
function record(name, inputs) {
    const {first, step} = open(name, {record: true});
    const frames = [first.recorded];
    const tape = path.join(root, name + ".json");
    save(name, 0, first);
    let result = first;
    for (const devices of inputs) {
        result = step(devices);
        assert.ok(!result.error, result.error);
        assert.ok(result.recorded);
        assert.equal(result.game.number, frames.length);
        frames.push(result.recorded);
        save(name, result.game.number, result, tape);
    }
    const replay = JSON.stringify({version: 1, width: first.frame.width, height: first.frame.height, frames});
    fs.writeFileSync(tape, replay);
    const playback = open(name, {replay});
    assert.equal(playback.first.game.replay, frames.length);
    let final;
    for (const _ of inputs) final = playback.step();
    assert.equal(final.status, 0);
    assert.deepEqual(final.frame.data, result.frame.data);
    return result;
}
require("./web_messages.cjs")(fs.readFileSync(path.join(root, "entry.wasm")), true);
const spinning = record("stars", [{dt: 0.04}, {x: 25, y: 18, left: true}, {left: false}]);
assert.equal(spinning.stdout, "5 tips\n");
assert.equal(spinning.game.text, false);
const editing = record("entry", [
    {pressed: ["Left"], text: "雪\t🌷\nabc"}, {text: "x"},
    {pressed: ["Backspace"]}, {repeated: ["Backspace"]}, {repeated: ["Left"]},
    {pressed: ["Delete"], text: "ø"}, {pressed: ["Home"]}, {pressed: ["Backspace"]},
    {repeated: ["Right"]}, {pressed: ["End"]}, {repeated: ["Delete"]},
]);
assert.equal(editing.game.text, true);
assert.equal(editing.stdout, "ab@2\na雪🌷ab@4\na雪🌷ab@4\na雪🌷b@3\na雪b@2\na雪b@1\naøb@2\naøb@0\naøb@0\naøb@1\naøb@3\naøb@3\n");
const sketch = open("stars");
const quit = sketch.step({pressed: ["Escape"]});
assert.equal(quit.status, 0);
assert.deepEqual(quit.frame.data, sketch.first.frame.data);

const visit = path.join(__dirname, "../../examples/lantern/night_pass.json");
const visitDesk = open("pass", {replay: fs.readFileSync(visit, "utf8")});
let ticket = visitDesk.first;
assert.equal(ticket.game.replay, 41);
for (let tick = 0; tick < 41; tick++) {
    if (tick) ticket = visitDesk.step();
    assert.ok(!ticket.error, ticket.error);
    if ([0, 4, 10, 14, 20, 22, 28, 30, 32, 40].includes(tick)) save("pass", tick, ticket, visit);
    // The issue badge turns green only after submitting the resized form.
    const badge = (435 * ticket.frame.width + 210) * 4;
    const rgb = Array.from(ticket.frame.data.subarray(badge, badge + 3));
    assert.deepEqual(rgb, tick < 32 ? [236, 194, 149] : [22, 96, 85]);
}
assert.equal(ticket.status, 0);

const breakfast = path.join(__dirname, "../../examples/lantern/stack.json");
const cafe = open("stack", {replay: fs.readFileSync(breakfast, "utf8")});
let served = cafe.first;
assert.equal(served.game.replay, 170);
const notes = [];
let ringing = false;
for (let tick = 0; tick < 170; tick++) {
    if (tick) served = cafe.step();
    const playing = served.effects?.some(effect => effect.kind === "stereo" && effect.data.length);
    if (playing && !ringing) notes.push(tick);
    ringing = playing;
    if ([0, 15, 20, 56, 120, 146, 169].includes(tick)) save("stack", tick, served, breakfast);
}
assert.equal(served.stdout, "Breakfast is served!\n");
assert.equal(served.status, 0);
assert.deepEqual(notes, [22, 51, 83, 111, 140]);
assert.equal(open("stack", {args: ["--silent"]}).first.game.audio, false);

const hive = path.join(__dirname, "../../examples/lantern/honey.json");
const bee = open("honey", {replay: fs.readFileSync(hive, "utf8")});
let solved = bee.first;
assert.equal(solved.game.replay, 202);
for (let tick = 0; tick < 202; tick++) {
    if (tick) solved = bee.step();
    if ([0, 12, 44, 71, 97, 128, 147, 201].includes(tick)) save("honey", tick, solved, hive);
}
assert.equal(solved.stdout, "Three flowers!\n");
assert.equal(solved.status, 0);

const trek = path.join(__dirname, "../../examples/lantern/peaks.json");
const trip = open("peaks", {replay: fs.readFileSync(trek, "utf8")});
let view = trip.first;
assert.equal(view.game.replay, 120);
for (let tick = 0; tick < 120; tick++) {
    if (tick) view = trip.step();
    if ([0, 24, 48, 72, 96, 119].includes(tick)) save("peaks", tick, view, trek);
}
assert.equal(view.stdout, "Postcard 0042\nPostcard 0043\nPostcard 0044\nPostcard 0043\nPostcard 0042\n");
assert.equal(view.status, 0);
assert.equal(open("peaks", {args: ["9999"]}).step({pressed: ["Right"]}).stdout,
    "Postcard 9999\nPostcard 0000\n");
assert.equal(open("peaks", {args: ["0"]}).step({pressed: ["Left"]}).stdout,
    "Postcard 0000\nPostcard 9999\n");

const reef = path.join(__dirname, "../../examples/lantern/jelly.json");
const jelly = open("jelly", {replay: fs.readFileSync(reef, "utf8")});
let choir = jelly.first;
assert.equal(choir.game.replay, 192);
for (let tick = 0; tick < 192; tick++) {
    if (tick) choir = jelly.step();
    if ([0, 10, 19, 28, 46, 59, 79, 108, 117, 128, 164, 173, 191].includes(tick)) {
        save("jelly", tick, choir, reef);
    }
    assert.equal(choir.stdout, tick < 173 ? "" : "All three reefs!\n");
}
assert.equal(choir.status, 0);

require("./terrarium.cjs")(open("terrarium"));
const seeds = path.join(__dirname, "../../examples/lantern/terrarium.json");
const terrarium = open("terrarium", {replay: fs.readFileSync(seeds, "utf8")});
let plot = terrarium.first;
assert.equal(plot.game.replay, 91);
for (let tick = 0; tick < 91; tick++) {
    if (tick) plot = terrarium.step();
    if ([0, 7, 16, 18, 24, 25, 35, 44, 53, 62, 78, 90].includes(tick)) {
        save("terrarium", tick, plot, seeds);
    }
    assert.equal(plot.stdout, tick < 35 ? "" : "It blinks!\n");
}
assert.equal(plot.status, 0);

const harbor = path.join(__dirname, "../../examples/lantern/parade.json");
const parade = open("parade", {replay: fs.readFileSync(harbor, "utf8")});
let show = parade.first;
assert.equal(show.game.replay, 90);
for (let tick = 0; tick < 90; tick++) {
    if (tick) show = parade.step();
    if ([0, 17, 27, 38, 56, 63, 68, 78, 89].includes(tick)) save("parade", tick, show, harbor);
}
assert.equal(show.stdout, "80D8\n");
assert.equal(show.status, 0);
const single = open("parade", {args: ["--silent", "80d8"]});
for (const flags of [[], ["--silent"]]) {
    const {first} = open("parade", {args: [...flags, "80D8", "41A2"]}, true);
    assert.match(first.error || first.stderr, /Choose just one postcard code/);
}
assert.equal(single.first.game.audio, false);
assert.equal(single.step({pressed: ["P"]}).stdout, "80D8\n");

const lagoon = path.join(__dirname, "../../examples/lantern/lily.json");
const frog = open("lily", {replay: fs.readFileSync(lagoon, "utf8")});
let leap = frog.first;
assert.equal(leap.game.replay, 140);
for (let tick = 0; tick < 140; tick++) {
    if (tick) leap = frog.step();
    if ([0, 24, 44, 74, 88, 115, 139].includes(tick)) save("lily", tick, leap, lagoon);
}
assert.equal(leap.stdout, "Five lights!\n");
assert.equal(leap.status, 0);
assert.equal(open("lily", {args: ["--silent"]}).first.game.audio, false);

const subject = path.join(__dirname, "../../examples/lantern/lens.json");
const camera = open("lens", {replay: fs.readFileSync(subject, "utf8")});
let photo = camera.first;
assert.equal(photo.game.replay, 139);
for (let tick = 0; tick < 139; tick++) {
    if (tick) photo = camera.step();
    if ([0, 14, 22, 57, 68, 96, 102, 138].includes(tick)) save("lens", tick, photo, subject);
}
assert.equal(photo.stdout, "Photo of AMBER\nPhoto of TIDE\nPhoto of PLUM\n");
assert.equal(photo.status, 0);

for (const name of ["postcard", "loom", "reef", "tiles", "lighting"]) {
    const {first, step} = open(name);
    assert.equal(first.still, true);
    assert.equal(first.status, 0);
    assert.equal(first.game, null);
    assert.deepEqual(first.effects, []);
    assert.match(step().error, /stopped/);
    save(name, 0, first);
    if (name === "lighting") assert.equal(first.stdout, "lighting\n");
    if (name === "postcard") {
        assert.deepEqual(first.file, {name: "out.bin", data: Uint8Array.of(0, 255, 128, 127)});
        assert.equal(first.stdout, "postcard\n");
        assert.deepEqual([...first.frame.data], [...Array(20).fill(0), 0x12, 0xa4, 255, 7]);
    }
}
for (const [options, expected] of [
    [{args: ["1"]}, /did not create a canvas/],
    [{args: ["1", "2"]}, /paint failed/],
    [{args: ["1", "2", "3"]}, /code 7/],
    [{record: true}, /still drawing/],
    [{replay: "{}"}, /still drawing/],
]) {
    const {first} = open("postcard", options, true);
    assert.match(first.error, expected);
    assert.equal(first.frame, undefined);
}
const jumps = path.join(__dirname, "../../examples/lantern/sunskip.json");
const course = open("sunskip", {replay: fs.readFileSync(jumps, "utf8")});
let finalJump = course.first;
assert.equal(finalJump.game.replay, 1026);
for (let tick = 0; tick < 1026; tick++) {
    if (tick) finalJump = course.step();
    assert.ok(!finalJump.error, finalJump.error);
    if ([72, 124, 608, 1025].includes(tick)) save("sunskip", tick, finalJump, jumps);
}
assert.equal(finalJump.game, null);
assert.equal(finalJump.stdout, "High five!\n");

require("./pearlight.cjs")(options => open("pearlight", options));
const orchard = path.join(__dirname, "../../examples/lantern/pearlight.json");
const harvest = open("pearlight", {replay: fs.readFileSync(orchard, "utf8")});
let basket = harvest.first;
assert.equal(basket.game.replay, 610);
let orchardPause;
for (let tick = 0; tick < 610; tick++) {
    if (tick) basket = harvest.step();
    assert.ok(!basket.error && !basket.stderr, basket.error || basket.stderr);
    assert.equal(basket.saves, undefined, "replays must not write a high score");
    if (tick === 74) orchardPause = Buffer.from(basket.frame.data);
    if (tick === 80) assert.deepEqual(Buffer.from(basket.frame.data), orchardPause);
    if ([0, 16, 50, 75, 80, 103, 120, 213, 230, 430, 570, 609].includes(tick)) {
        save("pearlight", tick, basket, orchard);
    }
}
assert.equal(basket.game, null);
assert.equal(basket.stdout, "Harvest home!\n");

const right = {keys: ["Right"], dt: 0.025};
require("./contacts.cjs")(options => open("contacts", options, true), save);
require("./focus.cjs")(options => open("focus", options, true), save);
const flowerFile = path.join(__dirname, "../../docs/tutorials/rose.json");
const flower = open("rose", {replay: fs.readFileSync(flowerFile, "utf8")});
let petals = flower.first;
const taps = flower.first.game.replay;
for (let tick = 0; tick < taps; tick++) {
    if (tick) petals = flower.step();
    if ([0, 36, 52, 75, 93, 123, 160, 178, taps - 1].includes(tick)) save("rose", tick, petals, flowerFile);
}
assert.equal(petals.stdout, "Starlight\n");
assert.equal(petals.status, 0);
const letters = path.join(__dirname, "../../examples/lantern/air_mail.json");
const route = open("mail", {replay: fs.readFileSync(letters, "utf8")});
let flight = route.first;
assert.equal(flight.game.replay, 283);
for (let tick = 0; tick < 283; tick++) {
    if (tick) flight = route.step();
    assert.ok(!flight.error, flight.error);
    if ([0, 12, 32, 47, 88, 109, 168, 209, 225, 282].includes(tick)) save("mail", tick, flight, letters);
}
assert.equal(flight.stdout, "Special delivery!\n");
assert.equal(flight.status, 0);
const winds = path.join(__dirname, "../../docs/tutorials/sky_carp.json");
const school = open("carp", {replay: fs.readFileSync(winds, "utf8")});
let silk = school.first;
assert.equal(silk.game.replay, 179);
for (let tick = 0; tick < 179; tick++) {
    if (tick) silk = school.step();
    assert.ok(!silk.error, silk.error);
    if ([0, 21, 34, 49, 66, 67, 115, 131, 178].includes(tick)) save("carp", tick, silk, winds);
}
assert.equal(silk.stdout, "Tailwind!\n");
assert.equal(silk.status, 0);
const cableTape = path.join(__dirname, "../../docs/tutorials/night_line.json");
const cable = open("night", {replay: fs.readFileSync(cableTape, "utf8")});
let car = cable.first;
const pickups = [];
assert.equal(car.game.replay, 166);
for (let tick = 0; tick < 166; ++tick) {
    if (tick) car = cable.step();
    assert.ok(!car.error, car.error);
    if (car.effects.length) {
        pickups.push([tick, car.effects.length]);
        const block = car.effects[0];
        assert.equal(block.segment, 2205, "pickup at " + tick);
        assert.equal(block.data.length, 4410);
        assert.ok(block.data.some(value => value !== 0));
    }
    if ([0, 7, 13, 33, 42, 64, 102, 125, 131, 165].includes(tick)) save("night", tick, car, cableTape);
}
// One 220 ms pickup spans five 50 ms updates. Require every block and
// no duplicates, extra starts or gaps between the first and last.
const pickupStarts = [13, 42, 72, 102, 131];
assert.deepEqual(pickups, pickupStarts.flatMap(start =>
    Array.from({length: 5}, (_, i) => [start + i, 1])));
assert.equal(car.stdout, "All five aboard!\n");
assert.equal(car.status, 0);
const pad = {pad: {buttons: [true], axes: [-0.75, 0, 0, 0, 0, 0]}};
require("./controls.cjs")(options => open("actions", options), save);
record("glow", [right, right, right, {}, pad, {left: true, x: 44, y: 10}, {x: 44, y: 10}]);
record("kingfisher", [{pressed: ["Space"]}, {leftPressed: true, leftReleased: true}, pad, {}]);
require("./aurora.cjs")(open("aurora", {args: ["--silent"]}));
const postTape = path.join(__dirname, "../../docs/tutorials/aurora_post.json");
const post = open("aurora", {replay: fs.readFileSync(postTape, "utf8")});
let card = post.first, solvedCard;
assert.equal(card.game.replay, 136);
for (let frame = 0; frame < 136; ++frame) {
    if (frame) card = post.step();
    assert.ok(card.frame, card.error || card.stderr);
    if ([0, 7, 23, 32, 35, 43, 50, 58, 85, 95, 101, 111, 114, 135].includes(frame)) {
        save("aurora", frame, card, postTape);
    }
    if (frame === 7) solvedCard = Buffer.from(card.frame.data);
    assert.equal(card.stdout, frame < 114 ? "" : "Postcard delivered!\n");
}
assert.equal(card.status, 0);
const delivered = Buffer.from(card.frame.data);
for (let y = 36; y < 260; ++y) {
    const start = 4 * (416 * y + 16), end = start + 384 * 4;
    assert.ok(solvedCard.subarray(start, end).equals(delivered.subarray(start, end)), "postcard row " + y);
}
const studioTape = path.join(__dirname, "../../docs/tutorials/pocket_pixels.json");
const studio = open("pocket", {replay: fs.readFileSync(studioTape, "utf8")});
let desk = studio.first;
for (let frame = 0; frame < 64; ++frame) {
    if (frame) desk = studio.step();
    assert.ok(desk.frame, desk.error || desk.stderr);
    if ([0, 16, 25, 32, 39, 45, 57, 63].includes(frame)) save("pocket", frame, desk, studioTape);
}
assert.equal(desk.stdout, require("../../docs/tutorials/lessons.json").find(item => item.id === "pocket").goal);
assert.equal(desk.status, 0);
require("./lantern_captures.cjs")(args => open("captures", {args}));
require("./lantern_history.cjs")((name, args) => open(name, {args}));
record("flutter", [{dt: 0.13}, {dt: 0.15}, {dt: 0.25}]);
const ferry = record("ferry", [{keys: ["Space"]}, {}, {}, {leftPressed: true}, {}, pad]);
assert.equal(ferry.stdout, "150\n");
assert.ok(ferry.effects.find(e => e.kind === "stereo").data.some(sample => Math.abs(sample) > 0.05));
record("garden", [{}, {leftPressed: true, x: 215, y: 95}, {}, {keys: ["Space"]}, {},
    {keys: ["Q"]}, {}, {leftPressed: true, x: 246, y: 163}, {},
    {keys: ["C"]}, {}, {keys: ["R"]}, {}, {keys: ["B"]}, pad]);
const teaTape = path.join(__dirname, "../../docs/tutorials/tea.json");
const tray = open("tea", {replay: fs.readFileSync(teaTape, "utf8")});
let cup = tray.first, paused;
assert.equal(cup.game.replay, 167);
for (let frame = 0; frame < 167; frame++) {
    if (frame) cup = tray.step();
    assert.ok(!cup.error && !cup.stderr, cup.error || cup.stderr);
    if (frame === 19 || frame === 73) paused = cup.frame.data.slice();
    // Focus has returned by frame 31. Wait for the player to resume.
    if ((frame > 19 && frame < 36) || (frame > 73 && frame < 82)) assert.deepEqual(cup.frame.data, paused);
    if (frame === 36 || frame === 82) assert.notDeepEqual(cup.frame.data, paused);
    if ([0, 18, 19, 35, 36, 49, 72, 73, 81, 103, 154, 166].includes(frame)) save("tea", frame, cup, teaTape);
}
assert.equal(cup.status, 0);
assert.equal(cup.stdout, "Tea is served!\n");

const loopTape = path.join(__dirname, "../../docs/tutorials/loop_lab.json");
require("./loop_lab.cjs")(open("loop", {args: ["--silent"]}));
const deck = open("loop", {replay: fs.readFileSync(loopTape, "utf8")});
let cut = deck.first;
assert.equal(cut.game?.replay, 100);
for (let tick = 0; tick < 100; tick++) {
    if (tick) cut = deck.step();
    assert.ok(cut.frame, cut.error || cut.stderr);
    assert.equal(!!cut.file, tick === 82);
    if (cut.file) {
        assert.equal(cut.file.name, "loop-2-5-6.wav");
        fs.writeFileSync(path.join(root, "expected.wav"), cut.file.data);
    }
    if ([0, 5, 13, 25, 30, 48, 55, 66, 69, 82, 99].includes(tick)) save("loop", tick, cut, loopTape);
}
assert.equal(cut.status, 0);
assert.equal(cut.stdout, "loop-2-5-6.wav\n");
const song = open("music");
const channel = result => result.effects.find(e => e.kind === "stereo").data;
const raw = channel(song.first);
assert.equal(raw.length, 8820);
assert.ok(raw.every((value, i) => value === (i % 2 ? 0.5 : 0)));
const chord = channel(song.step());
assert.ok(chord.some((value, i) => !(i % 2) && Math.abs(value) > 0.01));
assert.ok(chord.every((value, i) => !(i % 2) || value === 0));
const overlap = song.step().effects[0];
assert.equal(overlap.segment, 4410);
assert.equal(overlap.data.length, overlap.segment * 2);
assert.ok(overlap.data.some(v => v === 1 || v === -1));
assert.ok(overlap.data.every(v => v >= -1 && v <= 1));
const tail = song.step();
assert.equal(channel(tail).length, overlap.data.length);
assert.ok(channel(tail).some(value => value !== 0));
assert.equal(tail.stdout, "music matched\n");
const bells = record("bells", [{keys: ["A"]}, {}, {left: true, x: 150, y: 52}, {}, {keys: ["D"]}]);
const wave = bells.effects[0].data;
assert.ok(wave.length > 1000 && wave.length % 2 === 0);
assert.ok(wave.some(sample => Math.abs(sample) > 0.01));
for (let i = 0; i < wave.length; i += 2) {
    assert.ok(Number.isFinite(wave[i]) && Math.abs(wave[i]) <= 1);
    assert.equal(wave[i], wave[i + 1]);
}
assert.equal(open("bells", {args: ["--silent"]}).first.game.audio, false);
const controls = 'Drag or press </script><script>window.outside=true</script> ☂';
const custom = open("custom", {args: [controls]});
assert.equal(custom.first.stdout, controls + "\n");
assert.equal(custom.first.game.title, "Sky </script> 雨");
assert.deepEqual([...custom.first.frame.data.slice(0, 4)], [82, 206, 204, 255]);
const chip = (21 * 48 + 45) * 4;
assert.deepEqual([...custom.first.frame.data.slice(chip, chip + 8)], [82, 206, 204, 255, 255, 34, 68, 255]);
save("custom", 0, custom.first);
assert.equal(custom.step({pressed: ["E"]}).error, "callback error");
assert.match(open("glow").step({keys: ["bad key"]}).error, /unknown key/);
assert.equal(open("glow").step({pressed: ["Escape"]}).status, 0);
assert.throws(() => open("cove", {replay: '{"version":1,"frames":[{"ticks":0}]}'}), /ticks/);
const replay = fs.readFileSync(demo, "utf8");
const cove = open("cove", {replay});
let frame = cove.first;
assert.equal(frame.game.replay, 268);
for (let number = 0; number < 268; number++) {
    if (number) frame = cove.step();
    assert.ok(!frame.error, frame.error);
    if ([0, 8, 42, 171, 214, 267].includes(number)) save("cove", number, frame, demo);
}
assert.equal(frame.status, 0);
assert.equal(frame.stdout, "The cove is lit!\n");
fs.writeFileSync(path.join(root, "checks.json"), JSON.stringify(checks));
console.log("Standalone games compiled without imports. Assets, controls, recordings, stereo samples and replays passed.");
