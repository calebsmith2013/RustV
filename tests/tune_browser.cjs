// SPDX-License-Identifier: GPL-3.0-only
// Exercise the actual offline editor, downloads and a narrow touch screen.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const saveFrame = require("./frame_png.cjs");
const root = path.join(__dirname, "..");
const manual = pathToFileURL(path.resolve(process.argv[2] || path.join(root, "build/site/index.html"))).href;
const original = fs.readFileSync(path.join(root, "docs/tutorials/stars.rv"), "utf8");

async function test(engine) {
    const browser = await engine.launch({headless: true});
    try {
        const page = await browser.newPage({offline: true, hasTouch: true, viewport: {width: 1180, height: 820}});
        const errors = [];
        page.on("pageerror", error => errors.push(error.message));
        page.on("request", request => { if (!/^(file:|blob:|data:)/.test(request.url())) errors.push(request.url()); });
        page.setDefaultTimeout(25000);
        const value = () => page.inputValue("#editor");
        const setting = name => page.locator('#tune-list input[aria-label="' + name + '"]');
        const fits = () => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth &&
            ["#tune-panel", "#tune-list"].every(query => {
                const elem = document.querySelector(query);
                return elem.scrollWidth <= elem.clientWidth + 1;
            }));
        await page.goto(manual + "#play/stars");
        await page.waitForFunction(() => document.getElementById("status")?.textContent.startsWith("Playing"));
        assert.equal(await value(), original);
        await page.click("#open-tune");
        assert.equal(await page.locator(".tune-row").count(), 4);
        assert.ok(await fits());
        await page.click('[aria-label="Increase TIPS"]');
        await page.click('[aria-label="Increase TIPS"]');
        assert.equal(await setting("TIPS").inputValue(), "7");
        await setting("SKY_TOP").fill("green");
        assert.ok(await page.isDisabled("#tune-run"));
        assert.match(await page.textContent("#tune-status"), /SKY_TOP/);
        await setting("SKY_TOP").fill("#2468ac");
        assert.equal(await setting("Choose SKY_TOP").inputValue(), "#2468ac");
        await setting("Choose SKY_BOTTOM").evaluate(elem => {
            elem.value = "#ad4422";
            elem.dispatchEvent(new Event("input", {bubbles: true}));
        });
        await setting("SPEED").fill("-1");
        assert.equal(await page.textContent("#tune-status"), "4 changes");
        assert.equal(await value(), original);
        if (process.env.RUSTV_TUNE_SHOTS) await page.screenshot({path: "build/lantern-fun/tune-wide.png"});
        await page.click("#tune-run");
        await page.waitForFunction(() => document.getElementById("status")?.textContent.startsWith("Playing") &&
            document.getElementById("console")?.textContent.includes("7 tips"));
        const edited = original.replace("TIPS = 5", "TIPS = 7").replace("SPEED = 1.0", "SPEED = -1.0")
            .replace("0x181137", "0x2468ac").replace("0x704784", "0xad4422");
        assert.equal(await value(), edited);
        const saving = page.waitForEvent("download");
        await page.click("#download");
        assert.equal(fs.readFileSync(await (await saving).path(), "utf8"), edited);
        await page.click("#open-tune");
        await setting("TIPS").fill("10");
        await page.click("#tune-cancel");
        assert.equal(await value(), edited);
        assert.equal(await page.textContent("#reset span"), "Undo");
        await page.click("#reset");
        assert.equal(await value(), original);
        await page.goto(manual + "#play/hello");
        await page.waitForFunction(() => document.getElementById("editor")?.value.includes("greeting"));
        assert.ok(await page.isHidden("#open-tune"));
        const sample = 'const READY = true;\nconst TITLE = "🛶"; // Draw <img> here\n' +
            'const SCORE = 18446744073709551615;\nconst TOTAL = SCORE - 1;\n' +
            'fn main() { print(f"{TITLE} {READY} {TOTAL}"); }\n';
        await page.fill("#editor", sample);
        await page.setViewportSize({width: 320, height: 610});
        await page.tap("#open-tune");
        assert.ok(await fits());
        assert.equal(await page.locator(".tune-row").count(), 3);
        assert.equal(await page.locator(".tune-row img").count(), 0);
        await setting("READY").tap();
        await setting("TITLE").fill('"Snow" ❄');
        assert.ok(await page.isDisabled('[aria-label="Increase SCORE"]'));
        await page.tap('[aria-label="Decrease SCORE"]');
        assert.ok(await setting("SCORE").evaluate(input => input.scrollWidth <= input.clientWidth + 1));
        if (process.env.RUSTV_TUNE_SHOTS) await page.screenshot({path: "build/lantern-fun/tune-phone.png"});
        await page.tap("#tune-apply");
        assert.ok((await value()).includes("const TOTAL = SCORE - 1;"));
        assert.equal(await page.evaluate(() => {
            const box = document.getElementById("editor");
            return box.value.slice(box.selectionStart, box.selectionEnd);
        }), "false");
        await page.click("#run");
        await page.waitForFunction(() => document.getElementById("status")?.textContent.startsWith("Exit 0"));
        assert.equal((await page.textContent("#console")).trim(), '"Snow" ❄ false 18446744073709551613');

        // Make a postcard using touch, put the code back into the program
        // and check that the rebuilt game restores the same light.
        await page.goto(manual + "#play/parade");
        const playing = () => page.waitForFunction(() =>
            document.getElementById("status")?.textContent.startsWith("Playing") &&
            Number(document.querySelector("#picture")?.dataset.frame) >= 2);
        await playing();
        const canvas = page.locator("#picture");
        const tap = async (x, y) => {
            const box = await canvas.boundingBox();
            const scale = Math.min(box.width / 256, box.height / 176);
            await canvas.tap({position: {x: box.width / 2 + (x - 128) * scale,
                y: box.height / 2 + (y - 88) * scale}});
            const frame = Number(await canvas.getAttribute("data-frame"));
            await page.waitForFunction(n => Number(document.querySelector("#picture").dataset.frame) > n + 2, frame);
        };
        await tap(214, 164);
        await tap(62, 164);
        await tap(122, 59);
        await tap(158, 164);
        await tap(242, 164);
        assert.equal((await page.textContent("#console")).trim(), "No text output.");
        await tap(186, 164);
        await tap(242, 164);
        const code = (await page.textContent("#console")).trim();
        assert.match(code, /^[0-9A-F]{4}$/);
        assert.equal(parseInt(code, 16) & 7, 3);
        await page.tap("#open-tune");
        assert.ok(await fits());
        await setting("POSTCARD").fill(code);
        await page.tap("#tune-run");
        await playing();
        assert.ok((await value()).includes('const POSTCARD = "' + code + '"'));
        await tap(236, 164);
        assert.equal((await page.textContent("#console")).trim(), code);
        await tap(128, 140);
        await page.tap("#game-pause");
        await page.waitForSelector("#game-step:enabled");
        await saveFrame(page, "parade");
        assert.deepEqual(errors, []);
        console.log(engine.name(), "constant controls, cancel, undo, 320px touch and postcard round trip passed");
    } finally { await browser.close(); }
}

(async () => {
    for (const engine of [chromium, firefox]) await test(engine);
})().catch(error => { console.error(error); process.exitCode = 1; });
