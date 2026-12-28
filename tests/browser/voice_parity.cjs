// SPDX-License-Identifier: GPL-3.0-only
// Compare every pitch and unquantized stereo sample, before the PCM16 writer.
"use strict";
const assert = require("node:assert/strict");
const {execFileSync} = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");

const root = path.resolve(__dirname, "../..");
const folder = fs.mkdtempSync(path.join(os.tmpdir(), "lantern voices "));
try {
    const sysroot = execFileSync("python3", ["-c",
        "from build_web_frontend import sysroot; print(sysroot(False))"],
        {cwd: path.join(root, "tools"), encoding: "utf8"}).trim();
    const native = path.join(folder, "voice");
    execFileSync("make", ["-s", "build/tests/media/voice_parity.rs", "build/sound.rs"], {cwd: root});
    const source = path.join(root, "build/tests/media/voice_parity.rs");
    const args = ["--edition=2021", "-C", "opt-level=2", source];
    execFileSync("rustc", [...args, "-o", native]);
    execFileSync("rustc", [...args, "--sysroot", sysroot, "--target", "wasm32-unknown-unknown",
        "--crate-type=cdylib", "-o", native + ".wasm"]);
    const module = new WebAssembly.Module(fs.readFileSync(native + ".wasm"));
    assert.deepEqual(WebAssembly.Module.imports(module), []);
    const wasm = new WebAssembly.Instance(module).exports;
    const stride = 4 + 6144 * 8;
    let total = 0;
    for (let kind = 1; kind <= 6; kind++) {
        const expected = execFileSync(native, [String(kind)], {maxBuffer: 16 * 1024 * 1024});
        assert.equal(expected.length, stride * 189);
        const offset = wasm.samples(kind);
        const result = Buffer.from(wasm.memory.buffer, offset, expected.length);
        if (!expected.equals(result)) {
            const i = expected.findIndex((b, j) => result[j] !== b);
            const note = Math.floor(i / stride);
            const pos = i % stride;
            const hz = expected.readFloatLE(note * stride);
            const field = pos < 4 ? "frequency" : "frame " + Math.floor((pos - 4) / 8);
            assert.fail("Instrument " + kind + ", " + hz + " Hz, " + field + " differed");
        }
        total += expected.length;
    }
    console.log("Native and WebAssembly matched", total, "bytes across six instruments and 189 pitch names");
} finally {
    fs.rmSync(folder, {recursive: true, force: true});
}
