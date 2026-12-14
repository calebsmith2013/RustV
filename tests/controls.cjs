// SPDX-License-Identifier: GPL-3.0-only
// Replay identical button, stick and trigger samples on both web backends.
"use strict";
const fs = require("node:fs"), path = require("node:path"), assert = require("node:assert/strict");

module.exports = function checkControls(launch, save) {
    const tape = path.join(__dirname, "controls.json");
    const player = launch({replay: fs.readFileSync(tape, "utf8")});
    let action = player.first;
    assert.equal(action.game?.replay, 8, action.error || action.stderr);
    for (let tick = 0; tick < 8; tick++) {
        if (tick) action = player.step();
        assert.ok(!action.error && !action.stderr, action.error || action.stderr);
        if (tick < 7) assert.equal(action.game?.number, tick);
        if (save) save("actions", tick, action, tape);
    }
    assert.ok(!action.game);
    assert.equal(action.status, 0);
    assert.equal(action.stdout, "Space / Cross / Tap\nstart\nforward\nSpace\nforward\nSouth\n" +
        "forward\nend\nstart\nend\nTap\nstart\nS\nend\n");
};
