// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const fs = require("node:fs"), path = require("node:path"), assert = require("node:assert/strict");
const tape = path.join(__dirname, "focus.json");
module.exports = function checkFocus(launch, save) {
    function play(replay, compare) {
        const player = launch({replay});
        let result = player.first;
        assert.equal(result.game?.replay, 8, result.error || result.stderr);
        for (let i = 0; i < 8; i++) {
            // Playback must override any live browser focus changes.
            if (i) result = player.step({focused: false, focusLost: true});
            assert.ok(!result.error && !result.stderr, result.error || result.stderr);
            if (compare) compare("focus", i, result, tape);
        }
        assert.equal(result.stdout, "out\nin\nout\nin\n");
        assert.equal(result.status, 0);
    }
    play(fs.readFileSync(tape, "utf8"), save);
    const samples = [{}, {keys: ["W"], left: true}, {focused: false}, {focused: false},
        {}, {}, {focusLost: true, focusGained: true}, {}];
    const recorder = launch({record: true}), frames = [];
    for (const [index, sample] of samples.entries()) {
        const result = index === 0 ? recorder.first : recorder.step(sample);
        assert.ok(result.recorded, result.error || result.stderr);
        const {focused, focusLost, focusGained} = result.recorded;
        assert.deepEqual([focused, focusLost, focusGained], [
            index === 2 || index === 3 ? false : undefined,
            index === 2 || index === 6 ? true : undefined,
            index === 4 || index === 6 ? true : undefined,
        ]);
        frames.push(result.recorded);
    }
    play(JSON.stringify({version: 1, frames}));
};
