// SPDX-License-Identifier: GPL-3.0-only
// Run the same input script through the manual and standalone export.
"use strict";
const fs = require("node:fs"), path = require("node:path"), assert = require("node:assert/strict");
const tape = path.join(__dirname, "contacts.json"), replay = fs.readFileSync(tape, "utf8");

module.exports = function checkContacts(launch, save) {
    const player = launch({replay});
    assert.equal(player.first.game?.replay, 12, player.first.error);
    let result = player.first;
    for (let i = 0; i < 12; i++) {
        if (i) result = player.step({});
        assert.ok(!result.error && !result.stderr, result.error || result.stderr);
        if (i < 11) assert.equal(result.game.number, i);
        if (save) save("contacts", i, result, tape);
    }
    assert.equal(result.stdout, "pinch\ncancel\ntap\n");
    assert.equal(result.status, 0);
    const live = launch({record: true});
    const capture = [live.first.recorded];
    const frames = JSON.parse(replay).frames;
    for (const entry of frames.slice(1)) {
        const {ticks, ...sample} = entry;
        let devices = sample;
        for (let j = 0; j < (ticks || 1); j++) {
            if (j) devices = {...devices, contacts: devices.contacts.filter(p => !p.released)
                .map(p => ({...p, pressed: false, dx: 0, dy: 0}))};
            const step = live.step(devices);
            assert.ok(step.recorded, step.error || step.stderr);
            capture.push(step.recorded);
        }
    }
    const recorded = launch({replay: JSON.stringify({version: 1, frames: capture})});
    assert.equal(recorded.first.game?.replay, 12, recorded.first.error);
    for (let i = 1; i < 12; i++) result = recorded.step({});
    assert.equal(result.stdout, "pinch\ncancel\ntap\n");
    assert.equal(result.status, 0);
    for (const [contacts, message] of [
        [[{id: 0}], /positive/], [[{id: 1}, {id: 1}], /unique/],
        [Array.from({length: 17}, (_, i) => ({id: i + 1})), /16 contacts/],
        [[{id: 1, pressure: -0.0001}], /pressure/],
        [[{id: 1, tiltX: -91, kind: "pen"}], /tilt/],
        [[{id: 1, eraser: true}], /require a pen/],
        [[{id: 1, canceled: true}], /released/],
        [[{id: 1, kind: "camera"}], /unknown variant/],
        [[{id: 1, typo: 7}], /unknown field/],
    ]) {
        const invalid = JSON.stringify({version: 1, frames: [{contacts}]});
        assert.match(launch({replay: invalid}).first.error, message);
    }
};
