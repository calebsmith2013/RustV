// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");

module.exports = function saves(open) {
    const saved = n => ({demo: {visits: String(n)}});
    const snapshot = JSON.stringify(saved(7));
    for (const options of [{}, {record: true, saves: snapshot},
        {replay: JSON.stringify({version: 1, frames: [{}, {}]}), saves: snapshot}]) {
        const {first} = open(options);
        assert.equal(first.stdout, "practice 1\n", first.error);
        assert.equal(first.saves, undefined);
        assert.equal(first.invalidSaves, undefined);
    }
    const blank = open({saves: "{}"});
    assert.deepEqual(blank.first.saves, saved(1));
    const {first, step} = open({saves: snapshot});
    assert.equal(first.stdout, "saved 8\n", first.error);
    assert.deepEqual(first.saves, saved(8));
    assert.equal(step({}).saves, undefined, "unchanged frame should send no snapshot");
    const second = step({keys: ["Space"]});
    assert.equal(second.stdout, "saved 8\nsaved 9\n", second.error);
    assert.deepEqual(second.saves, saved(9));
    assert.deepEqual(first.saves, saved(8), "snapshots are independent");
    assert.deepEqual(step({keys: ["Backspace"]}).saves, {});
    const large = {a: "x".repeat(32768), b: "y".repeat(32768)};
    for (const saves of ["{", "[]", '{"bad app":{"flag":"ok"}}', '{"demo":{"visits":3}}',
        JSON.stringify({demo: {key: "a".repeat(32769)}}), JSON.stringify({a: large, b: large})]) {
        const {first} = open({saves});
        assert.equal(first.invalidSaves, true, first.error);
        assert.equal(first.stdout, "practice 1\n");
        assert.equal(first.saves, undefined, "preserve an unreadable save");
    }
};
