// Test the puzzle through visible pixels and device input in both runtimes.
"use strict";
const assert = require("node:assert/strict");

module.exports = function exercisePostcard({first, step}) {
    const board = result => {
        assert.ok(result.frame, result.error || result.stderr);
        assert.equal(result.frame.width, 416);
        assert.equal(result.frame.height, 312);
        return Array.from({length: 6}, (_, index) => {
            // Sample the interior, away from the focused and held outlines.
            const rows = [64, 112, 160, 208, 250].map(y => {
                const start = (416 * y + 20 + index * 64) * 4;
                return Buffer.from(result.frame.data.subarray(start, start + 56 * 4));
            });
            return Buffer.concat(rows).toString("base64");
        });
    };
    const press = (x, y = 150) => step({x, y, left: true, leftPressed: true});
    const release = (x, y = 150) => step({x, y, leftReleased: true});
    const click = (x, y = 150) => { press(x, y); return release(x, y); };
    const drag = (a, b) => { press(48 + a * 64); return release(48 + b * 64); };
    const key = name => { step({keys: [name]}); return step({}); };

    const picture = board(click(208, 283));
    assert.equal(new Set(picture).size, 6);
    const order = result => board(result).map(strip => picture.indexOf(strip));
    const initial = [3, 0, 5, 4, 1, 2];
    assert.deepEqual(order(first), initial);
    assert.deepEqual(order(click(48)), [0, 1, 2, 3, 4, 5], "peek blocks edits");
    assert.deepEqual(order(key("P")), initial);
    press(48);
    assert.deepEqual(order(release(400)), initial);
    click(48);
    click(48);
    assert.deepEqual(order(click(112)), initial, "second tap cancels selection");
    key("Backspace");

    const solve = start => {
        let next = start;
        let swaps = 0;
        for (let i = 0; i < 6; i++) {
            const piece = order(next).indexOf(i);
            assert.ok(piece >= i);
            if (piece === i) continue;
            next = drag(i, piece);
            swaps++;
        }
        assert.deepEqual(board(next), picture);
        assert.match(next.stdout, /Postcard delivered!\n$/);
        return {swaps, next};
    };
    const original = solve(first);
    assert.equal(original.swaps, 4);
    const restored = click(289, 285);
    assert.notDeepEqual(board(restored), picture, "undo remains available after the win");
    assert.equal(solve(restored).swaps, 1);
    // Sattolo's shuffle must be a six-cycle. Check this through the drawing
    // rather than duplicating the shuffle's number generator in JavaScript.
    let last;
    for (let i = 0; i < 5; ++i) {
        const start = i % 2 ? key("N") : click(365, 285);
        const positions = order(start);
        assert.deepEqual(positions.slice().sort(), [0, 1, 2, 3, 4, 5]);
        assert.ok(positions.every((id, index) => id !== index));
        assert.notDeepEqual(positions, last);
        last = positions;
        assert.equal(solve(start).swaps, 5);
    }
};
