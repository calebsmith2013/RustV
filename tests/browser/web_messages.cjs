// SPDX-License-Identifier: GPL-3.0-only
// Feed the actual worker ABI. JSON.stringify would remove duplicate
// keys and always produce well-formed UTF-8 before the RustV reader.
"use strict";
const assert = require("node:assert/strict");

module.exports = function checkMessages(bytes, game) {
    const wasm = new WebAssembly.Instance(new WebAssembly.Module(bytes)).exports;
    const decoder = new TextDecoder("utf-8", {fatal: true});
    function send(action, source) {
        const input = Buffer.from(source);
        const at = wasm.reserve(input.length);
        assert.ok(at);
        new Uint8Array(wasm.memory.buffer, at, input.length).set(input);
        const size = wasm[action]();
        const reply = new Uint8Array(wasm.memory.buffer, wasm.message(), size);
        return JSON.parse(decoder.decode(reply));
    }
    assert.match(send("start", '{"args":[],"args":[]}').error, /duplicate field/);
    assert.match(send("start", '{"args":["ok",false]}').error, /\$\.args\[1\]: expected path string/);
    assert.match(send("start", '{"unexpected":0}').error, /unknown field/);
    assert.ok(send("start", [123, 34, 255, 34, 58, 48, 125]).error);
    assert.equal(send("start", "{} []").error, "$: trailing characters at line 1 column 4");
    assert.match(send("start", '{"args":[],"\\u0061rgs":[]}').error, /duplicate field/);
    if (!game) {
        const many = JSON.stringify({args: Array(257).fill("")});
        assert.match(send("start", many).error, /256 arguments/);
        const large = JSON.stringify({stdin: "茶".repeat(10923)});
        assert.match(send("start", large).error, /32 KiB/);
        assert.match(send("start", '{"replay":"{}"}').error, /console program/);
    }
    if (game) {
        const first = send("start", '{"record":true}');
        assert.ok(first.game && first.recorded);
        const encoded = Buffer.from('{"demo":{"visits":"90"}}');
        const slot = wasm.reserve(encoded.length);
        new Uint8Array(wasm.memory.buffer, slot, encoded.length).set(encoded);
        assert.equal(wasm.refresh_saves(), 0, "recordings decline external saves");
        const bad = send("step", '{"pad":{"axes":[0,"bad"]}}');
        assert.match(bad.error, /\$\.pad\.axes\[1\]/);
        assert.ok(send("step", '{"text":"a","text":"b"}').error);
        assert.match(send("step", '{"dt":61}').error, /dt must be/);
        assert.match(send("step", '{"contacts":[{"id":0}]}').error, /contact IDs/);
        assert.match(send("step", '{"keys":["A","A"]}').error, /duplicate key/);
        assert.ok(send("step", "{} []").error);
        const next = send("step", '{"text":"\\ud83c\\udf31"}');
        assert.equal(next.recorded.text, "🌱");
        assert.equal(next.game.number, 1);
    }
};
