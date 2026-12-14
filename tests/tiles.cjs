// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const tiles = require("../docs/tiles.js");
const sprite = require("../docs/sprites.js");

const declaration = "ink.tile_map(ink.Vec2(1.0, 2.0), 8, 1_6, [sky, sea,], [";
const rows = "[0x0, 1, 2], // ⚓ keep the names and spaces\r\n    [2, 0, 1,],";
const source = [
    "use lantern as ink;",
    "// " + declaration + rows.split("\r")[0] + "])",
    'const FOAM = 0xc9fffd;',
    "fn draw(ink.Sprite sky) -> result<ink.TileMap> {",
    '    let text = "⚓ ink.tile_map(spot,1,1,[sky],[[0]])";',
    '    let sea = ink.sprite(ink.pixel_art(["0.", "00"], [FOAM])?);',
    "    let coast = " + declaration + rows + "],)?;",
    "    " + declaration + rows + "])",
    "}",
    "fn other(ink.Sprite sea) -> result<ink.TileMap> {",
    "    ink.tile_map(p, W + 2, H, [sea], [[1]])",
    "}",
].join("\r\n");
const project = tiles.read(source);
assert.equal(tiles.write(source, project), source);
assert.deepEqual(project.entries.map(e => e.name), ["coast", "draw", "other"]);
const [first, second, third] = project.entries;
assert.deepEqual([first.width, first.height, first.line], [8, 16, 7]);
assert.equal(source.slice(first.start, first.end), declaration + rows + "],)");
assert.deepEqual(first.rows, [".01", "1.0"]);
assert.equal(first.tiles[0].image, undefined);
assert.deepEqual(first.tiles[1].image.colors, ["#c9fffd"]);
assert.equal(third.tiles[0].image, undefined);
assert.ok(Number.isNaN(third.width));
sprite.stroke(first.rows, {x: 0, y: 0}, {x: 0, y: 0}, 1);
sprite.fill(second.rows, {x: 1, y: 1}, 0);
assert.equal(tiles.write(source, project), source.replace(rows, rows.replace("0x0", "0x2"))
    .replace(rows, rows.replace("2, 0, 1", "2, 1, 1")));
const added = tiles.create(project, 8, 6);
assert.equal(added.name, "landscape");
assert.throws(() => tiles.create(project, 65, 1), RangeError);
sprite.stroke(added.rows, {x: 1, y: 0}, {x: 6, y: 5}, 2);
const more = tiles.write(source, project);
assert.doesNotMatch(more, /[^\r]\n/);
assert.equal(tiles.write(more, tiles.read(more)), more);
assert.deepEqual(tiles.read(more).entries.at(-1).rows, added.rows);
assert.ok(tiles.read(more).entries.at(-1).tiles.every(tile => tile.image));
const collision = tiles.read("use lantern as meadow;\nconst landscape = 2;");
const fresh = tiles.create(collision, 1, 1);
assert.equal(fresh.name, "landscape_2");
assert.equal(fresh.tiles[0].name, "meadow_2");

const map = rows => "use lantern; lantern.tile_map(p, 16, 16, [one, two], " + rows + ")";
for (const invalid of ["[]", "[[]]", "rows", "[[1], [1, 2]]", "[[1 + 1]]", "[[1.0]]", "[[1; 2]]",
    "[[2, 3]]", "[[-1]]", "[[value]]", "[[0x_1]]", "[[1],", "[[" + "1,".repeat(65) + "]]", "[" + "[1],".repeat(65) + "]"]) {
    assert.deepEqual(tiles.read(map(invalid)).entries, [], invalid);
}
assert.deepEqual(tiles.read(map("[[0]]").replace("use lantern;", "")).entries, []);
assert.deepEqual(tiles.read(map("[[0]]").replace("[one, two]", "palette")).entries, []);
const palette = "[" + Array.from({length: 16}, (_, i) => "s" + i).join(",") + "]";
const sixteen = map("[[0, 16]]").replace("[one, two]", palette);
assert.deepEqual(tiles.read(sixteen).entries[0].rows, [".F"]);
assert.equal(tiles.id("F"), 16);
assert.equal(tiles.id("."), 0);

const guide = fs.readFileSync(path.join(__dirname, "../docs/api/lantern.md"), "utf8");
const cove = guide.split("## Paint a tile map\n")[1].split("```rustv playground\n")[1].split("```")[0];
const lesson = tiles.read(cove);
assert.equal(tiles.write(cove, lesson), cove);
assert.deepEqual(lesson.entries.map(e => e.name), ["cove"]);
assert.deepEqual(lesson.entries[0].tiles.map(t => t.name), ["wave", "sand", "palm", "chest"]);
assert.ok(lesson.entries[0].tiles.every(t => t.image));
assert.deepEqual(sprite.read(cove).entries.map(t => t.name), ["wave", "sand", "palm", "chest"]);
assert.equal(lesson.entries[0].rows[3][9], "3");
console.log("Map IDs, sprite previews, literal edits, helpers and Pocket Cove round trips passed");
