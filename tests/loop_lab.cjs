// SPDX-License-Identifier: GPL-3.0-only
// The editor and compiled game should offer the same cuts, including
// when the player drags right to left or crosses the end of the tape.
"use strict";
const assert = require("node:assert/strict");

module.exports = function edits({first, step}) {
    const at = (x, left) => ({x, y: 161, left});
    const frames = 7350;
    const exportCut = (game, tape, from, through) => {
        assert.ok(game.file, game.error || game.stderr || "missing WAV");
        assert.equal(game.file.name, "loop-" + tape + "-" + from + "-" + through + ".wav");
        const file = Buffer.from(game.file.data);
        assert.equal(file.toString("ascii", 0, 4), "RIFF");
        assert.equal(file.toString("ascii", 8, 16), "WAVEfmt ");
        assert.equal(file.readUInt32LE(4), file.length - 8);
        assert.equal(file.readUInt16LE(20), 1);
        assert.equal(file.readUInt16LE(22), 2);
        assert.equal(file.readUInt32LE(24), 44100);
        assert.equal(file.readUInt16LE(34), 16);
        assert.equal(file.toString("ascii", 36, 40), "data");
        assert.equal(file.readUInt32LE(40), file.length - 44);
        assert.equal(file.length, 44 + frames * (through - from + 1) * 4);
        return file.subarray(44);
    };
    assert.ok(first.game && !first.file, first.error || first.stderr);
    const full = exportCut(step({keys: ["S"]}), 1, 3, 6);
    assert.ok(full.some(value => value !== 0));
    assert.equal(step(at(271, true)).file, undefined);
    step(at(228, true));
    const reverse = exportCut(step({...at(228, false), keys: ["S"]}), 1, 5, 6);
    assert.deepEqual(reverse, full.subarray(frames * 4 * 2));
    // Extend to beat 7, shift to the right edge, grow backward, then shrink.
    for (const key of ["Up", "Right", "Up", "Down"]) step({keys: [key]});
    const shifted = exportCut(step({keys: ["S"]}), 1, 5, 7);
    assert.deepEqual(shifted.subarray(0, reverse.length), reverse);
    step(at(61, true));
    step(at(494, true));
    const firstFour = exportCut(step({...at(494, false), keys: ["S"]}), 1, 1, 4);
    assert.deepEqual(firstFour.subarray(frames * 4 * 2), full.subarray(0, frames * 4 * 2));
    // The third tape has a silent second beat.
    for (let i = 0; i < 2; i++) { step({keys: ["N"]}); step({}); }
    step(at(95, true));
    step(at(95, false));
    const rest = exportCut(step({x: 333, y: 211, left: true}), 3, 2, 2);
    assert.ok(rest.every(value => value === 0));
};
