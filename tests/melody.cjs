// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const music = require("../docs/melody.js");
const lesson = id => fs.readFileSync(path.join(__dirname, "../docs/tutorials/" + id + ".rv"), "utf8");

for (let n = 11; n <= 120; n++) assert.equal(music.key(music.name(n)), n);
for (const note of ["C", "H5", "A-1", "A9", "bB3", "G##4", "E4#"]) assert.equal(music.key(note), undefined);
assert.equal(music.key("Bb3"), music.key("a#3"));
for (const [id, count] of [["garden", 1], ["loop_lab", 3], ["aurora_post", 1]]) {
    const source = lesson(id), project = music.read(source);
    assert.equal(project.entries.length, count);
    for (const entry of project.entries) music.validate(entry);
    assert.equal(music.write(project), source, "reading leaves source byte-for-byte intact");
}
const garden = music.read(lesson("garden")), bass = garden.entries[0];
assert.equal(bass.pattern.name, "BASS_LINE");
assert.equal(bass.bpm.name, "TEMPO");
bass.pattern.value = "A2 ~ C3 . | E3 . E3 .";
bass.bpm.value = "220";
assert.equal(music.write(garden), garden.source.replace(bass.pattern.original, bass.pattern.value)
    .replace("TEMPO = 240", "TEMPO = 220"));

const text = [
    "use lantern as a;",
    '// a.melody("pluck", "C4", 90)',
    'const LINE: text = "C4 ~ D4 ."; // 🎼 stay put',
    'const BEAT = 1_80;',
    'fn theme() {',
    '    let hidden = "a.melody(\\"bell\\", \\"G4\\", 88)";',
    '    a.melody("bell", LINE, BEAT,);',
    '    a.melody("triangle", // keep this',
    '        "C4", BEAT);',
    '    a.melody("pluck", text_join(["C3"], " "), 180);',
    '    a.melody("pluck", "E4", 10 + 170);',
    '}',
].join("\n");
const project = music.read(text), [first, second] = project.entries;
assert.equal(project.entries.length, 2);
assert.equal(first.bpm, second.bpm);
assert.equal(first.bpm.value, "180");
assert.equal(music.write(project), text);
second.bpm.value = "160";
first.voice.value = "saw";
second.pattern.value = "E4+G4 ~";
assert.equal(music.write(project), text.replace("1_80", "160").replace('"bell", LINE', '"saw", LINE')
    .replace('"C4", BEAT', '"E4+G4 ~", BEAT'));
assert.equal(music.read(text.replace("fn theme()", "fn theme(int BEAT)")).entries.length, 0);
const added = music.create(project);
assert.equal(added.label, "theme_2");
assert.ok(music.write(project).includes("fn theme_2() -> result<a.Sound>"));
assert.equal(music.read(music.write(project)).entries.length, 3);

const score = music.parse("C4+E4 ~ | . Bb3");
assert.deepEqual(score.beats.map(b => b.keys), [[60, 64], [60, 64], [], [58]]);
assert.equal(music.change(score, 0, "higher"), "C#4+F4 ~ | . B3");
assert.equal(music.change(score, 0, "lower"), "B3+D#4 ~ | . A3");
assert.equal(music.change(score, 0, 60), "E4 ~ | . Bb3");
assert.equal(music.change(score, 0, 67), "C4+E4+G4 ~ | . Bb3");
assert.equal(music.change(score, 1, 67), "C4+E4 G4 | . Bb3");
assert.equal(music.change(score, 2, "~"), "C4+E4 ~ | ~ Bb3");
assert.equal(music.change(score, 3, "."), "C4+E4 ~ | . .");
assert.equal(music.change(score, 3, 58), "C4+E4 ~ | . .");
assert.equal(music.change(score, 1, "add"), "C4+E4 ~ | . Bb3 .");
assert.equal(music.change(music.parse("C4 | F4 |"), 0, "remove"), "C4");
assert.throws(() => music.change(music.parse("C4"), 0, "remove"), /one beat/);
assert.throws(() => music.change(music.parse("B#8"), 0, "higher"), /octaves/);
assert.throws(() => music.change(music.parse("Cb0"), 0, "lower"), /octaves/);
assert.throws(() => music.change(score, 0, "~"), /previous/);
assert.throws(() => music.change(music.parse("C4+D4+E4+F4+G4+A4"), 0, 71), /seventh/);
for (const value of ["", "| |", "~ C4", "A4++B4", "C4+A4+C4+A4+C4+A4+C4", "C8 | Z4"]) {
    assert.throws(() => music.parse(value));
}
added.pattern.value = "C4 " + "~ ".repeat(16);
added.bpm.value = "30";
assert.throws(() => music.write(project), /32 seconds/);
added.bpm.value = "1";
assert.throws(() => music.write(project), /480/);
const withBreak = lesson("garden").replace("E3 ~ B2", "E3\\n~\\tB2");
const escaped = music.read(withBreak);
assert.equal(escaped.entries[0].pattern.value, "E3\n~\tB2 . | G3 ~ D3 .");
escaped.entries[0].voice.value = "sine";
assert.equal(music.write(escaped), withBreak.replace('"pluck", BASS_LINE', '"sine", BASS_LINE'));
const large = music.read("use lantern;\n// " + "☂".repeat(10908));
music.create(large);
assert.throws(() => music.write(large), /32 KiB/);
console.log("Melody source edits, literal boundaries, chords, rests, holds and transposition passed");
