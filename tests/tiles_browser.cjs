// SPDX-License-Identifier: GPL-3.0-only
// Exercise the shipped editor with the network off, including real pointer capture.
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const manual = pathToFileURL(path.resolve(process.argv[2] || path.join(__dirname, "../build/site/index.html"))).href;

async function test(engine, width) {
    const browser = await engine.launch({headless: true});
    try {
        const page = await browser.newPage({offline: true, hasTouch: true, viewport: {width, height: 820}});
        const errors = [];
        page.on("pageerror", error => errors.push(String(error)));
        page.on("request", req => { if (!/^(file:|blob:|data:)/.test(req.url())) errors.push(req.url()); });
        await page.goto(manual + "#gallery");
        await page.tap('.gallery-tools [href$="?tool=tiles"]');
        await page.waitForSelector("#tile-panel[open]");
        assert.match(await page.textContent("#tile-choose option:checked"), /^cove · 12 × 6/);
        assert.equal(await page.locator("#tile-palette button").count(), 4);
        const source = await page.inputValue("#editor");
        const canvas = page.locator("#tile-grid");
        const button = n => page.locator("#tile-palette button").nth(n - 1);
        const value = () => page.textContent("#tile-cell");
        const point = async (x, y) => {
            const box = await canvas.boundingBox();
            return {x: Math.floor(box.width * (x + .5) / 12), y: Math.floor(box.height * (y + .5) / 6)};
        };
        assert.ok(await page.evaluate(() => {
            const dialog = document.querySelector("#tile-panel");
            return dialog.scrollWidth === dialog.clientWidth && document.body.scrollWidth <= innerWidth;
        }));
        await button(4).tap();
        await canvas.tap({position: await point(0, 0)});
        assert.match(await value(), /0, 0 · 4 chest/);
        await canvas.press("Control+z");
        assert.match(await value(), /· empty/);
        await canvas.press("Control+Shift+z");
        assert.match(await value(), /4 chest/);
        await canvas.press("Delete");
        await canvas.press("3");
        await canvas.press("Space");
        assert.match(await value(), /3 palm/);
        await canvas.press("ArrowRight");
        assert.match(await value(), /1 wave/);
        await page.tap('[data-tile-mode="fill"]');
        await canvas.tap({position: await point(2, 0)});
        await canvas.press("ArrowRight");
        assert.match(await value(), /3 palm/);
        await page.tap("#tile-undo");
        assert.match(await value(), /· empty/);
        await page.tap('[data-tile-mode="pen"]');
        const box = await canvas.boundingBox(), start = await point(0, 1), end = await point(11, 1);
        await page.mouse.move(box.x + start.x, box.y + start.y);
        await page.mouse.down();
        await page.mouse.move(box.x + end.x, box.y + end.y, {steps: 2});
        await page.mouse.up();
        await page.mouse.move(box.x + box.width * .55, box.y + start.y);
        assert.match(await value(), /3 palm/);
        await page.click("#tile-undo");

        const pending = page.waitForEvent("download");
        await page.tap("#tile-png");
        const image = await pending;
        assert.equal(image.suggestedFilename(), "cove.png");
        const pixels = await page.evaluate(async base64 => {
            const art = new Image();
            art.src = "data:image/png;base64," + base64;
            await art.decode();
            const c = document.createElement("canvas"), ctx = c.getContext("2d");
            c.width = art.width; c.height = art.height;
            ctx.drawImage(art, 0, 0);
            return [c.width, c.height, ...ctx.getImageData(0, 0, 1, 1).data,
                ...ctx.getImageData(32, 0, 1, 1).data, ...ctx.getImageData(32, 16, 1, 1).data];
        }, fs.readFileSync(await image.path()).toString("base64"));
        assert.deepEqual(pixels, [192, 96, 255, 219, 137, 255, 0, 0, 0, 0, 255, 219, 137, 255]);
        await page.tap("#tile-run");
        const edited = source.replace("[0, 1, 0, 0, 0, 1,", "[3, 1, 0, 0, 0, 1,");
        assert.notEqual(edited, source);
        assert.equal(await page.inputValue("#editor"), edited);
        await page.waitForFunction(() => {
            const picture = document.querySelector("#picture");
            return Number(picture?.dataset.frame) > 1 && picture.getContext("2d").getImageData(0, 0, 1, 1).data[0] === 255;
        });

        await page.tap("#open-tiles");
        await page.selectOption("#tile-choose", "8 × 8");
        assert.match(await page.textContent("#tile-info"), /landscape\(\)/);
        await canvas.press("4");
        await canvas.press("Enter");
        await page.selectOption("#tile-choose", "0");
        assert.ok(await page.isDisabled("#tile-undo"));
        await page.selectOption("#tile-choose", "1");
        assert.match(await value(), /4 pine/);
        await page.tap("#tile-cancel");
        assert.equal(await page.inputValue("#editor"), edited);
        await page.tap("#open-tiles");
        await page.selectOption("#tile-choose", "8 × 8");
        await page.tap("#tile-apply");
        const helper = await page.inputValue("#editor");
        assert.ok(helper.startsWith(edited) && helper.includes("fn landscape() -> result<art.TileMap>"));
        await page.tap("#open-tiles");
        assert.match(await page.textContent("#tile-choose option:checked"), /^landscape · 8 × 8/);
        await page.tap("#tile-cancel");
        await page.tap("#reset");
        assert.equal(await page.inputValue("#editor"), edited);
        await page.goto(manual + "#play/hello?tool=tiles");
        await page.waitForSelector("#open-tiles[hidden]", {state: "attached"});
        assert.equal(await page.locator("#tile-panel[open]").count(), 0);
        assert.deepEqual(errors, []);
        console.log(engine.name(), width, "offline map painting, fill, PNG, keyboard, touch, undo, helper and execution passed");
    } finally {
        await browser.close();
    }
}

(async () => { await test(chromium, 1280); await test(firefox, 365); })().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
