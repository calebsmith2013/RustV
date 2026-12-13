// Run browser programs with the staged compiler and worker. Reuse the same
// sessions to render gallery frames without running games on the reader's CPU.
"use strict";
const fs = require("node:fs");
const zlib = require("node:zlib");
const path = require("node:path");
const folder = path.resolve(process.argv[2] || "build");
const {createRunner} = require(path.join(folder, "worker.cjs"));
const binary = new WebAssembly.Module(fs.readFileSync(path.join(folder, "rustv-frontend.wasm")));

function uint32(n) {
    const value = Buffer.alloc(4);
    value.writeUInt32BE(n);
    return value;
}

function chunk(name, bytes) {
    const block = Buffer.concat([Buffer.from(name), bytes]);
    let crc = 0xffffffff;
    for (const byte of block) {
        crc ^= byte;
        for (let j = 0; j < 8; ++j) crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0);
    }
    return Buffer.concat([uint32(bytes.length), block, uint32(~crc >>> 0)]);
}

// The frame is already RGBA8. Preserve every pixel and pack unfiltered rows.
function png({data, width, height}) {
    const stride = 4 * width;
    if (width < 1 || height < 1 || data.length !== stride * height) throw new Error("Invalid frame");
    const rows = Buffer.alloc((stride + 1) * height);
    for (let i = 0; i < height; ++i) rows.set(data.subarray(i * stride, (i + 1) * stride), i * (stride + 1) + 1);
    const header = Buffer.concat([uint32(width), uint32(height), Buffer.from([8, 6, 0, 0, 0])]);
    return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"), chunk("IHDR", header),
        chunk("IDAT", zlib.deflateSync(rows, {level: 9})), chunk("IEND", Buffer.alloc(0))]);
}

const frames = {};
for (const lesson of JSON.parse(fs.readFileSync(0, "utf8"))) {
    const {id, source, files, exampleReplay, gallery} = lesson;
    const assets = (files || []).map(([key, bytes]) =>
        [Buffer.from(key, "base64").toString(), Buffer.from(bytes, "base64")]);
    const run = createRunner();
    let result = run({source, binary, assets, replay: exampleReplay, args: lesson.args || [], stdin: lesson.stdin || ""});
    if (result.error || result.status || !!lesson.live !== !!result.game) {
        throw new Error(id + " failed in the playground. " + (result.error || result.stderr || "Check the entry point."));
    }
    // A live lesson may print later during its input recording. The replay
    // tests check those outputs and pixels through the last frame.
    if (!result.game && lesson.output !== undefined && result.stdout !== lesson.output) {
        throw new Error(id + " printed " + JSON.stringify(result.stdout) + ", expected " + JSON.stringify(lesson.output));
    }
    if (!gallery) continue;
    const posterFrame = gallery.frame;
    if (!Number.isInteger(posterFrame) || posterFrame < 0 || posterFrame > 300) {
        throw new Error(id + " needs a poster frame between 0 and 300");
    }
    for (let i = 0; i < posterFrame && result.game; ++i) result = run({type: "step", devices: {}});
    if (result.error || result.status || !result.frame || result.game?.number !== posterFrame) {
        throw new Error(id + " failed to draw the expected frame. " + (result.error || result.stderr || ""));
    }
    frames[id] = png(result.frame).toString("base64");
}
process.stdout.write(JSON.stringify(frames));
