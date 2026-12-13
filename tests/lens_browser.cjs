// SPDX-License-Identifier: GPL-3.0-only
// Exercise the same controls in the teaching interpreter and a compiled page.
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");

async function album(page) {
    const canvas = page.locator("#picture");
    await canvas.scrollIntoViewIfNeeded();
    assert.ok(await page.isHidden("#game-typing"));
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    const next = async () => {
        const frame = Number(await canvas.getAttribute("data-frame"));
        await page.waitForFunction(n => Number(document.querySelector("#picture").dataset.frame) > n + 1, frame);
    };
    const touch = async (type, ...points) => {
        await canvas.evaluate((p, {type, points}) => {
            const box = p.getBoundingClientRect();
            const scale = Math.min(box.width / p.width, box.height / p.height);
            points.forEach(([x, y], i) => {
                const up = type === "pointerup";
                p.dispatchEvent(new PointerEvent(type, {
                    pointerType: "touch", pointerId: 801 + i, isPrimary: !i,
                    button: 0, buttons: up ? 0 : 1, pressure: up ? 0 : 0.7,
                    clientX: box.left + box.width / 2 + scale * (x - p.width / 2),
                    clientY: box.top + box.height / 2 + scale * (y - p.height / 2),
                }));
            });
        }, {type, points});
        await next();
    };
    const photo = name => page.waitForFunction(value =>
        (document.querySelector("#console") || document.querySelector("#output"))
            .textContent.includes("Photo of " + value), name);
    // Wait for the gold zoom button to reappear after the shutter animation.
    const ready = () => page.waitForFunction(() => {
        const data = document.querySelector("#picture").getContext("2d").getImageData(254, 177, 1, 1).data;
        return data[0] === 255 && data[1] === 220 && data[2] === 131;
    });
    await ready();
    // The midpoint follows Amber from (72,68) to the crosshair as both
    // fingers rotate clockwise a quarter turn and double their separation.
    await touch("pointerdown", [56, 68], [88, 68]);
    await touch("pointermove", [160, 64], [160, 128]);
    await touch("pointerup", [160, 64], [160, 128]);
    await photo("AMBER");
    await ready();
    await touch("pointerdown", [244, 70]);
    await touch("pointermove", [160, 96]);
    await touch("pointerup", [160, 96]);
    await touch("pointerdown", [281, 178]);
    await touch("pointerup", [281, 178]);
    await photo("TIDE");
    await ready();
    await touch("pointerdown", [202, 138]);
    await touch("pointermove", [160, 96]);
    await touch("pointerup", [160, 96]);
    await canvas.press("Space");
    await photo("PLUM");
    await canvas.press("r");
    await ready();
}
module.exports = album;

if (require.main === module) (async () => {
    const manual = pathToFileURL(path.resolve(process.argv[2] || "build/site/index.html")).href;
    for (const engine of [chromium, firefox]) {
        const browser = await engine.launch({headless: true});
        try {
            const page = await browser.newPage({offline: true, hasTouch: true, viewport: {width: 320, height: 700}});
            const errors = [];
            page.on("pageerror", error => errors.push(error.message));
            await page.goto(manual + "#play/lens");
            const playing = () => page.waitForFunction(() => document.querySelector("#status")?.textContent.startsWith("Playing"));
            const visible = selector => page.locator(selector).evaluate(element => {
                const rect = element.getBoundingClientRect();
                return rect.height > 0 && rect.top >= document.querySelector(".mast").getBoundingClientRect().bottom &&
                    rect.bottom <= innerHeight + 1;
            });
            await playing();
            assert.match(await page.textContent("#lesson option:checked"), /· Moon Lens$/);
            assert.ok(await visible("#picture"), "the game should be in view on first load");
            assert.ok(await page.locator("#canvas").evaluate(p => p.scrollHeight <= p.clientHeight + 1));
            await album(page);
            await page.tap("#edit-game");
            assert.ok(await page.locator("#editor").evaluate(e => document.activeElement === e));
            const program = await page.inputValue("#editor");
            await page.fill("#editor", "fn main() { print(broken); }");
            await page.tap("#run");
            await page.waitForFunction(() => document.querySelector("#status").textContent === "Could not run");
            assert.ok(await visible("#console"));
            await page.tap("#edit-game");
            await page.fill("#editor", program.replace("MAGNIFY = 2.0", "MAGNIFY = 3.0"));
            await page.tap("#run");
            await playing();
            assert.ok(await visible("#picture"), "Run should bring the new game back into view");
            assert.deepEqual(errors, []);
            console.log(engine.name(), "took three photos with pinch, turn, drag, tap and keyboard");
        } finally { await browser.close(); }
    }
})().catch(error => { console.error(error); process.exitCode = 1; });
