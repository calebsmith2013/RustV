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
    const escaped = open({saves: '{"d\\u0065mo":{"\\u0076isits":"7","label":"\\ud83c\\udf75\\n"}}'});
    assert.deepEqual(escaped.first.saves, {demo: {visits: "8", label: "🍵\n"}});
    // A backup reader and a live session must agree about which value
    // the user saved. Never overwrite ambiguous JSON during recovery.
    for (const invalid of ['{"demo":{"visits":"3","\\u0076isits":"7"}}',
        '{"demo":{"visits":"3"},"d\\u0065mo":{"visits":"7"}}']) {
        const rejected = open({saves: invalid}).first;
        assert.equal(rejected.invalidSaves, true);
        assert.equal(rejected.saves, undefined);
        assert.equal(rejected.stdout, "practice 1\n");
        const good = open({saves: snapshot});
        const update = good.step({}, invalid);
        assert.equal(update.invalidSaves, true);
        assert.equal(update.saves, undefined);
        assert.deepEqual(good.step({keys: ["Space"]}).saves, saved(9));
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
    // A page can refresh a clean session at a frame boundary. No write
    // should echo to the page until the program changes a value itself.
    const live = open({saves: snapshot});
    const fresh = live.step({}, JSON.stringify(saved(19)));
    assert.equal(fresh.saves, undefined);
    assert.equal(fresh.invalidSaves, undefined);
    assert.deepEqual(live.step({keys: ["Space"]}).saves, saved(20));
    const damaged = live.step({}, '{"demo": {"visits": 9}}');
    assert.equal(damaged.invalidSaves, true);
    assert.equal(damaged.saves, undefined);
    assert.deepEqual(live.step({keys: ["Space"]}).saves, saved(21));
    assert.equal(live.step({}, "{}").saves, undefined);
    assert.deepEqual(live.step({keys: ["Space"]}).saves, saved(1));
    const privateRun = open({record: true});
    const hidden = privateRun.step({keys: ["Space"]}, snapshot);
    assert.equal(hidden.saves, undefined);
    assert.equal(hidden.invalidSaves, true);
    assert.equal(hidden.stdout, "practice 1\npractice 2\n");
    assert.equal(JSON.stringify(hidden.recorded).includes("visits"), false);
    const large = {a: "x".repeat(32768), b: "y".repeat(32768)};
    for (const saves of ['{"demo":{"bad":"\\ud800"}}', '{"demo":{"a":"a",}}', "{", "[]", '{"bad app":{"flag":"ok"}}', '{"demo":{"visits":3}}',
        JSON.stringify({demo: {key: "a".repeat(32769)}}), JSON.stringify({a: large, b: large})]) {
        const {first} = open({saves});
        assert.equal(first.invalidSaves, true, first.error);
        assert.equal(first.stdout, "practice 1\n");
        assert.equal(first.saves, undefined, "preserve an unreadable save");
    }
};
