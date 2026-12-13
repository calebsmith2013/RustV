// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {read, encode, step, edit} = require("../docs/tune.js");
const base = [
    '// const FAKE = 10;',
    'const SAY = "雪 // \\"star\\"";',
    'const NIGHT: bool = true;',
    'const INK: int = 0xFE_FF_43; // <b>Gold</b>',
    'const BIG = 18_446_744_073_709_551_615;',
    'const LOW = -9_223_372_036_854_775_808i64;',
    'const RATE: f32 = 0.85;',
    'const FALL = -1.00f64;',
    'const EARLY = 1.0e-8;',
    'const EMPTY = ""; const HALF = RATE / 2.0;',
    'fn main() { print("const FAKE = 0;"); }',
    'fn bad() { const LOCAL = 0; }',
    'const TAIL = 0;',
    ''
].join("\n");
const fields = read(base);
assert.deepEqual(fields.map(f => f.name), ["SAY", "NIGHT", "INK", "BIG", "LOW", "RATE", "FALL", "EARLY", "EMPTY", "TAIL"]);
assert.deepEqual(fields.map(f => f.value), ['雪 // "star"', "true", "#feff43", "18446744073709551615",
    "-9223372036854775808", "0.85", "-1.00", "1.0e-8", "", "0"]);
assert.equal(fields[2].note, "<b>Gold</b>");
const original = fields.map(f => f.value);
assert.equal(edit(base, fields, original).text, base);
const tricky = '"; fn surprise() { print("no"); } // \\🕯';
const values = [tricky, "false", "#ffffff", ...original.slice(3)];
values[6] = "-1.5";
const changed = edit(base, fields, values);
assert.deepEqual(read(changed.text).map(f => f.value), values);
assert.equal(changed.text.slice(changed.spot.start, changed.spot.end), JSON.stringify(tricky));
assert.equal(changed.spot.line, 2);
assert.equal(changed.text, base.replace(fields[0].raw, JSON.stringify(tricky)).replace("true", "false")
    .replace("0xFE_FF_43", "0xffffff").replace("-1.00f64", "-1.5f64"));
assert.throws(() => edit(" " + base, fields, values), /changed/);
assert.throws(() => edit(base, fields, ["a".repeat(32768), ...values.slice(1)]), /32 KiB/);
for (const [n, bad] of [[0, "multi\nline"], [1, "yes"], [2, "#12"], [3, "-0"], [3, "18446744073709551616"],
    [3, "1; return"], [4, "-9223372036854775809"], [5, "2e99"], [5, "20 + 3"], [6, "1e500"]]) {
    assert.equal(encode(fields[n], bad), undefined);
}
assert.equal(step(fields[3], original[3], 1), undefined);
assert.equal(step(fields[3], original[3], -1), "18446744073709551614");
assert.equal(step(fields[4], original[4], 1), "-9223372036854775807");
assert.equal(step(fields[4], original[4], -1), undefined);
assert.equal(step(fields[5], original[5], 1), "0.86");
assert.equal(step(fields[5], "0.00", -1), "-0.01");
assert.equal(step(fields[6], original[6], 1), "-0.99");
assert.equal(step(fields[7], original[7], -1), "0.9e-8");
assert.equal(encode(fields[5], "3"), "3.0");
assert.equal(encode(fields[6], "4"), "4f64");
assert.equal(encode(fields[4], "3"), "3i64");
assert.equal(step(fields[9], "0", -1), undefined);
assert.equal(read('const X = range(1, 3); const B = 1 * 3; const C = 2 + A;').length, 0);
assert.equal(read('const BAD: int = false; const TEXT = f"{COUNT}";').length, 0);
assert.equal(read('const BIG: int = 0xff32; const UNKNOWN = hex"1234";').length, 0);
assert.equal(read('fn main(){ print(f"const PHONY = 42; {1}"); }').length, 0);
for (const name of ["stack", "lily", "honey", "peaks", "stars", "lens", "garden", "parade"]) {
    const folder = ["stars", "garden"].includes(name) ? "docs/tutorials" : "examples/lantern";
    const source = fs.readFileSync(path.join(__dirname, "..", folder, name + ".rv"), "utf8");
    const settings = read(source);
    assert.ok(settings.length >= 3);
    if (name === "garden") assert.deepEqual(settings.map(f => f.name), ["TEMPO", "INSTRUMENT", "NOTE_GAIN", "BASS_LINE"]);
    if (name === "parade") assert.equal(settings.find(f => f.name === "POSTCARD").type, "text");
    assert.equal(edit(source, settings, settings.map(f => f.value)).text, source);
}
console.log("Eight starter programs, typed values, literal boundaries and exact integer edits passed");
