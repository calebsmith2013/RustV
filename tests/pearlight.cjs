// SPDX-License-Identifier: GPL-3.0-only
// Play a short losing run without a recording so the player publishes saves.
"use strict";
const assert = require("node:assert/strict");

module.exports = function harvest(open) {
    const {first, step} = open({args: ["--silent"], saves: "{}"});
    assert.ok(first.game && !first.saves, first.error || first.stderr);
    const writes = [];
    function frame(input = {}) {
        const r = step({dt: 0.05, ...input});
        assert.ok(r.game && !r.error && !r.stderr, r.error || r.stderr);
        assert.equal(r.effects.length, 0, "muted game");
        if (r.saves) writes.push(r.saves);
        return Buffer.from(r.frame.data);
    }
    function hold(n, input) {
        let pixels;
        for (let i = 0; i < n; i++) pixels = frame(input);
        return pixels;
    }
    const heart = (pixels, index) => pixels.readUInt32BE((12 * 320 + 231 + index * 18) * 4);
    frame({pressed: ["Return"]});
    const started = hold(20);
    const away = frame({focused: false});
    assert.ok(frame({focusGained: true}).equals(away), "returning to a round keeps it paused");
    frame({pressed: ["P"]});
    const suspended = frame({x: 300, y: 11, leftPressed: true});
    assert.deepEqual(hold(3, {keys: ["A"]}), suspended);
    frame({pressed: ["P"]});
    // Move the basket with one tap. Let the next pear fall, hit a thorn,
    // then miss the last pear. The 10 points must survive the restart.
    frame({x: 122, y: 135, leftPressed: true});
    const good = hold(26);
    const lost = hold(35);
    assert.notEqual(heart(lost, 2), heart(good, 2));
    frame({x: 84, y: 135, leftPressed: true});
    const thorn = hold(34);
    assert.notEqual(heart(thorn, 1), heart(good, 1));
    assert.deepEqual(writes, []);
    hold(60);
    const saved = {"rustv.pearlight": {best: "10"}};
    assert.deepEqual(writes, [saved]);
    frame({pad: {pressed: ["South"]}});
    const restarted = hold(20);
    for (let i = 0; i < 3; i++) assert.equal(heart(restarted, i), heart(good, i));
    assert.deepEqual(writes, [saved]);
    // Tapping the title after using the preview tools refocuses the game
    // and presses the button in a single tick. One tap should start play.
    const tap = open({args: ["--silent"], saves: "{}"});
    tap.step({dt: 0.05, focused: false});
    tap.step({dt: 0.05, focusGained: true, x: 160, y: 96, leftPressed: true, leftReleased: true});
    let ready;
    for (let i = 0; i < 20; i++) ready = tap.step({dt: 0.05});
    assert.ok(ready.game && Buffer.from(ready.frame.data).equals(started), "start on the first tap back");
    const again = open({args: ["--silent"], saves: JSON.stringify(saved)}).first;
    assert.ok(again.game && !again.saves);
    assert.ok(!Buffer.from(first.frame.data).equals(Buffer.from(again.frame.data)), "show best on title");
    const damaged = open({args: ["--silent"], saves: '{"rustv.pearlight":{"best":"?"}}'}).first;
    assert.ok(damaged.game && !damaged.saves && !damaged.stderr, "damaged score must not block play");
};
