// SPDX-License-Identifier: GPL-3.0-only
// Check the shortcuts on disk, including a real edit followed by touch input.
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const saveFrame = require("./frame_png.cjs");
const manual = pathToFileURL(path.resolve(process.argv[2] || path.join(__dirname, "../build/site/index.html"))).href;

async function test(engine) {
    const browser = await engine.launch();
    try {
        const page = await browser.newPage({offline: true, hasTouch: true, viewport: {width: 1240, height: 720}});
        const errors = [];
        page.on("pageerror", error => errors.push(error.message));
        page.on("request", req => { if (!/^(file:|blob:|data:)/.test(req.url())) errors.push(req.url()); });
        page.setDefaultTimeout(25000);
        const open = tool => page.tap('.gallery-tools [href$="?tool=' + tool + '"]');
        const playing = () => page.waitForFunction(() => Number(document.querySelector("#picture")?.dataset.frame) > 1);
        const canvas = page.locator("#picture");
        const tap = async (x, y) => {
            const {width, height} = await canvas.boundingBox();
            const scale = Math.min(width / 256, height / 160);
            await canvas.tap({position: {x: width / 2 + (x - 128) * scale, y: height / 2 + (y - 80) * scale}});
        };
        const pixel = (x, y, rgb) => page.waitForFunction(([x, y, rgb]) => {
            const [r, g, b] = document.querySelector("#picture").getContext("2d").getImageData(x, y, 1, 1).data;
            return ((r << 16) | (g << 8) | b) === rgb;
        }, [x, y, rgb]);

        await page.goto(manual + "#gallery?show=art");
        await page.waitForSelector("#show-art:checked");
        assert.ok(await page.evaluate(() => {
            const bounds = query => document.querySelector(query).getBoundingClientRect();
            return bounds(".game-gallery h1").left === bounds(".game-gallery>p").left &&
                bounds(".gallery-tools").right <= innerWidth;
        }));
        await open("melody");
        await page.waitForSelector("#melody-panel[open]");
        assert.match(await page.inputValue("#melody-score"), /^C4\+G4 ~ E4/);
        await page.keyboard.press("Escape");
        await playing();
        assert.equal(await page.evaluate(() => document.activeElement.id), "open-melody");
        await page.goBack();
        await page.waitForSelector("#show-art:checked");
        await open("tune");
        await page.waitForSelector("#tune-panel[open]");
        assert.equal(await page.inputValue('[aria-label="TIPS"]'), "5");
        await page.goBack();
        await page.waitForSelector("#show-art:checked");
        await page.setViewportSize({width: 320, height: 640});
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));

        await open("sprites");
        await page.waitForSelector("#sprite-panel[open]");
        assert.match(await page.textContent("#sprite-choose option:checked"), /^koi · 15 × 9/);
        await page.fill("#sprite-hex", "#8028ff");
        await page.press("#sprite-hex", "Enter");
        await page.tap("#sprite-run");
        await playing();
        await pixel(78, 42, 0x8028ff);
        await pixel(162, 86, 0x8028ff);
        const edited = await page.inputValue("#editor");
        assert.match(edited, /0x8028ff/i);
        // The buttons below the pond change color when undo or redo is available.
        await canvas.evaluate(el => {
            const paper = document.createElement("canvas");
            paper.width = el.width;
            paper.height = 128;
            window.pond = () => {
                paper.getContext("2d").drawImage(el, 0, 0);
                return paper.toDataURL();
            };
        });
        const opening = await page.evaluate(() => window.pond());
        const waitForPrint = (print, same) => page.waitForFunction(([print, same]) =>
            (window.pond() === print) === same, [print, same]);
        await tap(10, 10);
        await waitForPrint(opening, false);
        const corner = await page.evaluate(() => window.pond());
        await tap(128, 144);
        await waitForPrint(opening, true);
        await tap(176, 144);
        await waitForPrint(corner, true);
        await tap(224, 144);
        await waitForPrint(corner, false);
        await canvas.press("z");
        await waitForPrint(corner, true);
        await page.tap("#game-pause");
        await page.waitForSelector("#game-step:enabled");
        await saveFrame(page, "guide-koi");

        // Going back to the tool keeps a local edit, without running a draft.
        await page.goBack();
        await page.waitForSelector("#show-art:checked");
        await open("sprites");
        await page.waitForSelector("#sprite-panel[open]");
        assert.equal(await page.inputValue("#editor"), edited);
        assert.match(await page.textContent("#console"), /Press Run/);
        await page.tap("#sprite-cancel");
        const shared = Buffer.from(JSON.stringify({source: edited, args: "", stdin: ""})).toString("base64url");
        await page.goto(manual + "#play/guide-koi/" + shared + "?tool=sprites");
        await page.waitForSelector("#editor");
        assert.equal(await page.inputValue("#editor"), edited);
        assert.match(await page.textContent("#console"), /Press Run/);
        assert.equal(await page.locator("dialog[open]").count(), 0);
        await page.goto(manual + "#play/hello?tool=sprites");
        await page.waitForSelector("#open-sprites[hidden]", {state: "attached"});
        assert.equal(await page.locator("dialog[open]").count(), 0);
        assert.deepEqual(errors, []);
        console.log(engine.name(), "gallery tools, mirrored koi, touch, undo, PNG and draft handling passed");
    } finally {
        await browser.close();
    }
}

(async () => { await test(chromium); await test(firefox); })().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
