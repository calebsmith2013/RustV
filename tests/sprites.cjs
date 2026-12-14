// Source edits must be local even when two sprites have identical rows.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const sprite = require("../docs/sprites.js");
const {read, write} = sprite;

const source = [
    '// lantern.pixel_art(["1"], [0])',
    'use lantern as ink;',
    'fn tile() -> result<image> {',
    '    let s = "雪 ink.pixel_art([\\"0\\"], [0])";',
    '    return ink . pixel_art ( [ " 0", // paw',
    '        "10", ], [ 0xff_FF_80, 850, // outline',
    '    ], );',
    '}',
    'fn tray() -> result<image> { return lantern.pixel_art([" 0", "10"], [0, 1]); }',
].join("\r\n");
const project = read(source);
assert.equal(write(source, project), source);
assert.deepEqual(project.entries.map(entry => entry.name), ["tile", "tray"]);
const [tile] = project.entries;
assert.equal(tile.line, 5);
assert.deepEqual(tile.colors, ["#ffff80", "#000352"]);
tile.rows[1] = "1.";
tile.colors[1] = "#00000e";
tile.colors.push("#01c882");
const result = write(source, project);
assert.equal(result, source.replace('"10"', '"1."').replace("850", "14, 0x01c882"));
assert.deepEqual(read(result).entries[0].colors, tile.colors);
const art = sprite.create(project, 8);
assert.equal(art.name, "tile_2");
assert.equal(read(write(source, project)).entries[2].name, art.name);
const animation = sprite.create(project, 8, 4);
assert.deepEqual(animation.layout, {columns: 4, rows: 1});
const pose = sprite.pose(animation, 2);
sprite.fill(pose, {x: 0, y: 0}, 3);
sprite.putPose(animation, 2, pose);
assert.deepEqual(sprite.pose(animation, 1), Array(8).fill("........"));
assert.deepEqual(sprite.pose(animation, 2), Array(8).fill("33333333"));
const film = write(source, project);
assert.match(film, /fn tile_3\(\) -> result<list<ink\.Sprite>>/);
assert.match(film, /ink\.sheet\(ink\.sprite\(pixels\), 4, 1\)/);
assert.deepEqual(read(film).entries.at(-1).layout, animation.layout);
assert.equal(write(film, read(film)), film);
assert.throws(() => sprite.create(project, 32, 4), RangeError);
assert.throws(() => sprite.pose(animation, 4), RangeError);
assert.throws(() => sprite.putPose(animation, 3, ["bad"]), RangeError);
const four = 'use lantern as a; fn art() { let p = a.pixel_art(["0011","1100"],[0,1])?; ' +
    'return a.sheet(a.sprite(p), 2, 2,); }';
const multi = read(four);
assert.deepEqual([0, 1, 2, 3].map(i => sprite.pose(multi.entries[0], i)), [["00"], ["11"], ["11"], ["00"]]);
sprite.putPose(multi.entries[0], 1, [".1"]);
assert.equal(write(four, multi), four.replace("0011", "00.1"));
for (const form of ["1, 1", "0, 2", "3, 2", "COLUMNS, 2", "2, 2 + n"]) {
    assert.equal(read(four.replace("2, 2", form)).entries[0].layout, undefined);
}
assert.equal(read(four.replace("sprite(p)", "sprite(other)")).entries[0].layout, undefined);
// A sheet returned from a separate helper must retain its pose boundaries.
const pixels = 'fn strip() -> result<image> { return a.pixel_art(["0011","1100"], [0,1]); }';
const frames = 'fn walk() -> result<list<a.Sprite>> { return a.sheet(a.sprite(strip()?), 2, 1); }';
for (const text of [pixels + frames, frames + pixels]) {
    const source = "use lantern as a; " + text;
    const art = read(source);
    assert.equal(art.entries[0].name, "walk");
    assert.deepEqual(sprite.pose(art.entries[0], 1), ["11", "00"]);
    sprite.putPose(art.entries[0], 1, ["01", "11"]);
    assert.equal(write(source, art), source.replace('"0011","1100"', '"0001","1111"'));
}
for (const use of [frames + "fn other() { strip()?; }", frames.replace("2, 1", "3, 1"),
    frames.replace("2, 1", "n, 1"), frames.replace("strip()", "other()"), frames.replace("strip()", "strip(1)")]) {
    const entry = read("use lantern as a; " + pixels + use).entries[0];
    assert.equal(entry.name, "strip");
    assert.equal(entry.layout, undefined);
}
const several = 'use lantern; fn pose() { let mut up: image = lantern.pixel_art(["0"], [1])?;' +
    ' let down = lantern.pixel_art(["0"], [1])?; } fn icon() { let pixel = lantern.pixel_art(["0"],[2])?; }';
const sheet = read(several);
const one = read('use lantern; fn main() { let koi = lantern.pixel_art(["0"], [1])?; }');
assert.equal(one.entries[0].name, "koi");
assert.deepEqual(sheet.entries.map(e => e.name), ["up", "down", "icon"]);
sheet.entries[1].colors[0] = "#99aaff";
assert.equal(write(several, sheet), several.replace('down = lantern.pixel_art(["0"], [1]',
    'down = lantern.pixel_art(["0"], [' + 0x99aaff + ']'));

for (const body of [
    'draw.pixel_art(["0"], [0])', 'lantern.pixel_art(build(), [0])',
    'lantern.pixel_art(["0"], owned)', 'lantern.pixel_art(["0"], [0xffffff + 1])',
    'lantern.pixel_art(["0"], [0x1000000])', 'lantern.pixel_art(["1"], [0])',
    'lantern.pixel_art(["0", ".."], [0])', 'lantern.pixel_art([""], [0])',
    'lantern.pixel_art(["' + ".".repeat(65) + '"], [0])',
    'lantern.pixel_art(["0"], [' + "0,".repeat(17) + '])',
    'lantern.pixel_art(["0"], [0]', 'lantern.pixel_art(["0"], [0], extra)',
    'lantern.pixel_art(["\\x30"], [0])', 'x.lantern.pixel_art(["0"], [0])',
]) {
    const text = "use lantern; fn main() { " + body + "; }";
    assert.equal(read(text).entries.length, 0, body);
    assert.equal(write(text, read(text)), text);
}
assert.equal(read('// use lantern;\nlantern.pixel_art(["0"], [0])').entries.length, 0);

const shared = 'use lantern as a;\nconst INK: int = 0x18_20_42;\n' +
    'fn mark() { return a.pixel_art(["01"], [INK, INK])?; }\n';
const pair = read(shared);
assert.deepEqual(pair.entries[0].colors, ["#182042", "#182042"]);
assert.equal(write(shared, pair), shared);
pair.entries[0].colors[1] = "#9fefaf";
assert.equal(write(shared, pair), shared.replace("[INK, INK]", "[INK, 0x9fefaf]"));
for (const expression of ["0x182042 + 1", "OTHER", "color()", "true", '"text"', "0x1000000"]) {
    assert.equal(read(shared.replace("0x18_20_42", expression)).entries.length, 0);
}
assert.equal(read(shared.replace("const INK", "// const INK")).entries.length, 0);
assert.equal(read("const INK = 0x111111;\n" + shared).entries.length, 0);

const rows = ["  ...", "  .0.", ".0..0", "0.00.", ".0..0"];
sprite.fill(rows, {x: 0, y: 0}, 10);
assert.deepEqual(rows, ["AAAAA", "AAA0A", "A0AA0", "0.00.", ".0..0"]);
sprite.stroke(rows, {x: 0, y: 0}, {x: 4, y: 4}, 15);
assert.deepEqual(rows, ["FAAAA", "AFA0A", "A0FA0", "0.0F.", ".0..F"]);
sprite.fill(rows, {x: 0, y: 0}, 15);
const lower = ["aA0"];
sprite.fill(lower, {x: 0, y: 0}, -1);
assert.deepEqual(lower, ["..0"]);

let total = 0;
for (const item of require("../docs/tutorials/lessons.json")) {
    const text = fs.readFileSync(path.join(__dirname, "..", item.path), "utf8");
    const loaded = read(text);
    assert.equal(write(text, loaded), text, item.id);
    if (item.id === "cove" || item.id === "flutter") {
        const wings = loaded.entries.find(item => item.name === "wings");
        assert.deepEqual(wings.layout, {columns: 2, rows: 1});
        assert.equal(sprite.pose(wings, 0)[0], "011.......110");
        assert.equal(sprite.pose(wings, 1)[0], ".".repeat(13));
    }
    if (item.id === "stack") assert.deepEqual(loaded.entries.map(entry => entry.name), ["kitten", "coffee"]);
    if (item.id === "lily") assert.deepEqual(loaded.entries.map(entry => entry.name), ["frog"]);
    if (item.id === "pearlight") {
        assert.deepEqual(loaded.entries.map(entry => entry.name), ["panda", "fruit", "burr", "heart"]);
        const panda = loaded.entries[0];
        assert.equal(panda.colors[0], "#1d193b");
        panda.rows[0] = "0" + panda.rows[0].slice(1);
        assert.equal(write(text, loaded), text.replace('"..000...........000.."', '"0.000...........000.."'));
    }
    if (item.id === "lens") assert.deepEqual(loaded.entries.map(entry => entry.name), ["amber", "tide", "plum"]);
    total += loaded.entries.length;
}
console.log(total, "lesson sprites round-tripped without source changes");
