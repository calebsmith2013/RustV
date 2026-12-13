// Drive the same garden in the playground and the compiled web game.
"use strict";
const assert = require("node:assert/strict");

module.exports = function terrarium({first, step}) {
    const live = shot => {
        assert.ok(shot.game, shot.error || shot.stderr);
        const {data, width, height} = shot.frame;
        assert.deepEqual([width, height], [320, 180]);
        const colors = Buffer.from(data);
        const points = [];
        for (let y = 0; y < 18; y++) {
            for (let x = 0; x < 48; x++) {
                const offset = ((34 + y * 6) * width + 18 + x * 6) * 4;
                const color = colors.readUInt32BE(offset);
                if (color === 0xabef84ff || color === 0xffab66ff) points.push([x, y]);
                else assert.ok(color === 0x13353dff || color === 0x2d6663ff, "cell " + color.toString(16));
            }
        }
        return points;
    };
    const tick = devices => step({dt: 0.04, ...devices});
    const key = name => tick({pressed: [name]});
    const tap = (x, y) => tick({x, y, leftPressed: true, leftReleased: true});
    const draw = (x, y, end) => {
        tick({x, y, leftPressed: true, left: true});
        return tick({x: end, y, leftReleased: true});
    };
    const flowers = live(first);
    assert.equal(flowers.length, 144);
    assert.notDeepEqual(live(key("N")), flowers);
    key("Right");
    assert.deepEqual(live(tap(100, 156)), flowers, "three-step flower cycle");
    assert.deepEqual(live(tap(280, 156)), []);

    const row = [[22, 8], [23, 8], [24, 8]];
    const column = [[23, 7], [23, 8], [23, 9]];
    assert.deepEqual(live(draw(150, 82, 162)), row, "a fast swipe reaches its release point");
    assert.deepEqual(live(key("Z")), [], "undo removes the entire stroke");
    assert.deepEqual(live(key("Y")), row);
    assert.deepEqual(live(draw(162, 82, 150)), [], "starting on a plant erases");
    assert.deepEqual(live(tap(160, 156)), row);
    const turn = tap(100, 156);
    assert.deepEqual(live(turn), column);
    assert.equal(turn.stdout, "It blinks!\n");
    assert.deepEqual(live(key("N")), row);
    assert.deepEqual(live(key("Left")), column);
    assert.deepEqual(live(tap(40, 156)), column);
    for (let i = 0; i < 6; i++) tick();
    assert.deepEqual(live(key("Space")), row);
    for (let i = 0; i < 10; i++) tick();
    assert.deepEqual(live(tick()), row, "space pauses growth");
    const wild = live(key("R"));
    assert.ok(wild.length > 50);
    assert.deepEqual(live(key("C")), []);
    assert.deepEqual(live(key("Z")), wild);
    assert.equal(tick().stdout, "It blinks!\n", "one discovery per run");
};
