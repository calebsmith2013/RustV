// Exercise the same controls on the interpreter and the compiled games.
"use strict";
const assert = require("node:assert/strict");

module.exports = function historyChecks(open) {
    const controls = (name, args) => {
        const session = open(name, args);
        const step = devices => {
            const output = session.step({dt: 0.04, ...devices});
            assert.ok(output.game, output.error || output.stderr || name);
            return output;
        };
        let lines = 0;
        const key = k => step({pressed: [k]});
        return {
            key, step,
            tap: (x, y) => step({x, y, leftPressed: true, leftReleased: true}),
            read(k) {
                const output = key(k).stdout.trimEnd().split("\n");
                assert.equal(output.length, ++lines);
                return output.at(-1);
            },
        };
    };

    const six = "001011112222333344445555";
    const seven = six.slice(4) + "80D8";
    for (const args of [[], ["--silent"]]) {
        const base = controls("parade", args);
        assert.equal(base.read("P"), "40C8C0E392856B11");
    }
    assert.equal(controls("parade", ["80d8"]).read("P"), "80D8");
    const sky = controls("parade", ["--silent", six]);
    sky.key("Space");
    assert.equal(sky.read("P"), seven);
    sky.tap(158, 164); // Undo brings back the oldest light.
    assert.equal(sky.read("P"), six);
    sky.tap(186, 164);
    assert.equal(sky.read("P"), seven);
    sky.key("N");
    sky.key("Z");
    assert.equal(sky.read("P"), seven);
    sky.key("Backspace");
    sky.key("Right");
    sky.key("Space");
    sky.key("Y"); // The new color started a different branch.
    assert.equal(sky.read("P"), six.slice(4) + "80D9");

    const desk = controls("pocket", []);
    const fox = desk.read("E");
    desk.step({x: 21, y: 45, leftPressed: true, left: true});
    desk.step({x: 184, y: 45, left: true});
    desk.step({leftReleased: true});
    const stripe = desk.read("E");
    assert.notEqual(stripe, fox);
    desk.key("Z");
    assert.equal(desk.read("E"), fox, "one undo covers the whole drag");
    desk.key("R"); // Restoring the unchanged fox keeps the redo.
    desk.key("Y");
    assert.equal(desk.read("E"), stripe);
    desk.key("Z");
    desk.tap(21, 45);
    desk.key("Y");
    const dot = desk.read("E");
    assert.notEqual(dot, stripe);
    assert.notEqual(dot, fox);
};
