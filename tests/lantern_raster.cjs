// SPDX-License-Identifier: GPL-3.0-only
// Compare the optimized drawing paths with the four-sample f32 definition.
"use strict";
const fs = require("node:fs");
const path = require("node:path");
const assert = require("node:assert/strict");
const root = path.join(__dirname, "../build");
const {createRunner} = require(path.join(root, "worker.cjs"));
const binary = new WebAssembly.Module(fs.readFileSync(path.join(root, "rustv-frontend.wasm")));
const run = createRunner();
const source = `
use lantern;
struct Art(lantern.Sprite opaque, lantern.Sprite alpha);

fn paint(lantern.Frame page, lantern.Input event, Art art) -> result<option<Art>> {
    lantern.transparent(page);
    let p = lantern.contacts(event);
    if list_len(p) == 3 {
        lantern.triangle(page, lantern.Vec2(p[0].x, p[0].y), lantern.Vec2(p[1].x, p[1].y),
                         lantern.Vec2(p[2].x, p[2].y), 0xd8b2a9)?;
    } else {
        lantern.clear(page, 0x243340);
        let stamp = if event.right { art.alpha } else { art.opaque };
        lantern.blit(page, stamp, event.mouse_x, event.mouse_y, 7, 5)?;
    }
    return ok(some(art));
}

fn main() -> result<unit> {
    let stamp = lantern.frame(7, 5)?;
    lantern.clear(stamp, 0x56afff);
    lantern.rect(stamp, 2.0, 1.0, 3, 2, 0xf6525a)?;
    let opaque = lantern.sprite(lantern.snapshot(stamp)?);
    lantern.transparent(stamp);
    lantern.rect(stamp, 2.0, 1.0, 3, 2, 0xf6525a)?;
    let alpha = lantern.sprite(lantern.snapshot(stamp)?);
    return lantern.run(lantern.window("Raster", 17, 13), Art(opaque, alpha), paint);
}`;
const first = run({source, binary, args: [], stdin: ""});
assert.ok(first.game, first.error || first.stderr);
const sample = devices => {
    const result = run({type: "step", devices});
    assert.ok(result.frame, result.error || result.stderr);
    return result.frame.data;
};
const f = Math.fround;
const edge = (a, b, x, y) => f((b.x-a.x)*(y-a.y)) - f((b.y-a.y)*(x-a.x));
function check(points) {
    const contacts = points.map(([x, y], i) => ({id:i+1, x, y}));
    const data = sample({contacts});
    const [a,b,c] = contacts;
    const sign = Math.sign(edge(a, b, c.x, c.y));
    const inside = (x, y) => sign && edge(a,b,x,y)*sign >= 0 &&
        edge(b,c,x,y)*sign >= 0 && edge(c,a,x,y)*sign >= 0;
    for (let y = 0; y < 13; y++) for (let x = 0; x < 17; x++) {
        const count = inside(x+.25, y+.25) + inside(x+.75, y+.25) +
            inside(x+.25, y+.75) + inside(x+.75, y+.75);
        const alpha = (count*255) >> 2;
        const index = (y*17+x)*4;
        if (data[index+3] !== alpha || (alpha && data[index] !== 0xd8)) {
            assert.fail(JSON.stringify({points, x, y, alpha, actual:data[index+3]}));
        }
    }
}
let state = 5251;
const random = () => (state = (Math.imul(state, 1664525) + 1013904223) >>> 0);
for (let i = 0; i < 1600; i++) {
    const range = i % 5 === 0 ? 4096 : 64;
    check(Array.from({length:3}, () => [(random() >>> 8) % range - range / 2, (random() >>> 8) % range - range / 2]));
}
for (const span of [2047,2048,2049,4095,4096]) {
    check([[0,0],[span,0],[span,span]]);
    check([[1,1],[1,1],[2,2]]);
    check([[0,0],[0,span],[span,span]]);
}
for (const right of [false, true]) {
    for (let j = -6; j < 15; j++) for (let i = -8; i < 19; i++) {
        const data = sample({x:i, y:j, right});
        for (let y = 0; y < 13; y++) for (let x = 0; x < 17; x++) {
            const u = x-i, v = y-j;
            const red = u >= 2 && u < 5 && v >= 1 && v < 3 ? 0xf6 :
                !right && u >= 0 && u < 7 && v >= 0 && v < 5 ? 0x56 : 0x24;
            assert.equal(data[(y*17+x)*4], red);
        }
    }
}
console.log("Lantern coverage matched 1,615 triangles and 1,134 clipped blits");
