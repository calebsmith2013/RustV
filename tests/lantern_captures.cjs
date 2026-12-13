// Run the exact same input trace in the playground and the compiled player.
"use strict";
const assert = require("node:assert/strict");

module.exports = function captures(open) {
    for (const mode of ["sketch", "game"]) {
        const args = mode === "game" ? ["--game"] : [];
        const {first, step} = open(args);
        assert.ok(first.game, first.error || first.stderr);
        assert.equal(first.stdout, mode + " 0 0\n");
        const tap = {x: 2, y: 4, leftPressed: true, leftReleased: true};
        const second = step(tap);
        assert.equal(second.stdout, first.stdout + mode + " 1 1\n");
        const third = step({});
        assert.equal(third.stdout, second.stdout + mode + " 2 1\n");
        assert.deepEqual([...third.frame.data.slice(0, 4)], [0, 0, 19, 255]);
        assert.equal(step(tap).stdout, third.stdout + mode + " 3 2\n");
        assert.equal(open(args).first.stdout, first.stdout, "a new run resets captures");
    }
};
