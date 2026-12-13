// Exercise an exported game completely offline, with no system clipboard access.
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const goal = require("../docs/tutorials/lessons.json").find(x => x.id === "pocket").goal.trim();
const player = pathToFileURL(path.join(process.argv[2], "pocket.html")).href;

async function exercise(engine, width) {
    const browser = await engine.launch({headless: true});
    try {
        const page = await browser.newPage({offline: true, viewport: {width, height: 820}});
        page.setDefaultTimeout(30000);
        const errors = [];
        page.on("pageerror", e => errors.push(e.message));
        page.on("request", r => {
            if (!/^(file:|blob:|data:)/.test(r.url())) errors.push(r.url());
        });
        await page.addInitScript(() => {
            Object.defineProperty(navigator, "clipboard", {value: {
                async writeText(text) {
                    if (window.testDeny) throw Error("unavailable");
                    window.testText = text;
                },
            }});
        });
        await page.goto(player);
        const canvas = page.locator("#picture");
        const pixel = rgba => page.waitForFunction(ink =>
            document.querySelector("#picture").getContext("2d").getImageData(100, 110, 1, 1)
                .data.every((channel, i) => channel === ink[i]), rgba);
        const hit = async (x, y) => {
            const b = await canvas.boundingBox();
            const scale = Math.min(b.width / 400, b.height / 240);
            await page.mouse.click(b.x + b.width / 2 + (x - 200) * scale, b.y + b.height / 2 + (y - 120) * scale);
        };
        await page.waitForFunction(() => Number(document.querySelector("#picture")?.dataset.frame) >= 1);
        await pixel([255,118,75,255]);
        await page.waitForFunction(small =>
            (getComputedStyle(document.getElementById("picture")).imageRendering === "auto") === small, width < 400);
        await hit(345, 135);
        await hit(100, 110);
        await pixel([255,239,189,255]);
        await hit(238, 170);
        await pixel([255,118,75,255]);
        await hit(297, 75);
        await pixel([38,203,186,255]);
        await hit(312, 196);
        await page.waitForFunction(() => document.querySelector("#output").textContent.includes("indexed_sprite"));
        assert.ok(await page.isHidden("#console-actions"));
        await page.click("#console-toggle");
        assert.equal(await page.textContent("#output"), goal);
        assert.ok(await page.isHidden("#copy-last"));
        await page.click("#copy-log");
        await page.waitForFunction(expected => window.testText === expected, goal);
        await page.click("#console-toggle");
        assert.ok(await page.isHidden("#console-actions"));
        await canvas.focus();
        await page.keyboard.press("p");
        await pixel([189,121,245,255]);
        await page.keyboard.press("e");
        // Leaving the canvas clears pending input. Wait for the frame that
        // consumes E before focusing the console, even at a low frame rate.
        await page.waitForFunction(() => document.querySelector("#output").textContent.includes("\n"));
        await page.click("#console-toggle");
        await page.waitForSelector("#copy-last:visible");
        const text = await page.textContent("#output");
        const last = text.split("\n").at(-1);
        assert.notEqual(last, goal);
        await page.click("#copy-log");
        await page.waitForFunction(expected => window.testText === expected, text);
        await page.click("#copy-last");
        await page.waitForFunction(expected => window.testText === expected, last);
        await page.evaluate(() => { window.testDeny = true; window.testText = ""; });
        await page.click("#copy-last");
        await page.waitForFunction(expected => getSelection().toString() === expected, last);
        assert.equal(await page.evaluate(() => window.testText), "");
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
        if (process.env.RUSTV_PLAYER_CAPTURE) {
            await page.evaluate(() => getSelection().removeAllRanges());
            await page.screenshot({path: path.join(process.env.RUSTV_PLAYER_CAPTURE, "compact-" + width + ".png"), fullPage: true});
        }
        assert.deepEqual(errors, []);
        console.log(engine.name(), width, "passed drawing, undo, palette, export, copy and manual selection offline");
    } finally {
        await browser.close();
    }
}

(async () => {
    await exercise(chromium, 1192);
    await exercise(firefox, 365);
})().catch(error => { console.error(error); process.exitCode = 1; });
