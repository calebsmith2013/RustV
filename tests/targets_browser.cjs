// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const site = process.env.RUSTV_DOCS || path.join(__dirname, "../build/site");
const manual = pathToFileURL(path.resolve(site, "index.html")).href;
const helper = "logic/weather-and-clouds-for-the-current-scene.rv";

async function check(engine, width) {
    const browser = await engine.launch({headless: true});
    try {
        const page = await browser.newPage({offline: true, hasTouch: true, viewport: {width, height: 880}});
        const errors = [];
        page.on("pageerror", e => errors.push(e.message));
        page.on("request", r => { if (!/^(file:|blob:|data:)/.test(r.url())) errors.push(r.url()); });
        await page.addInitScript(() => Object.defineProperty(navigator, "clipboard", {
            value: {writeText: async value => { window.copied = value; }},
        }));
        const panel = page.locator("#project-targets");
        const expectText = text => page.waitForFunction(value =>
            document.querySelector(".target-body")?.textContent.includes(value), text);
        const layout = async label => {
            assert.ok(await panel.evaluate(box => document.body.scrollWidth <= innerWidth &&
                box.scrollWidth <= box.clientWidth && Array.from(box.querySelectorAll("section, li, pre"))
                    .every(item => item.scrollWidth <= item.clientWidth + 1)), label);
            if (process.env.RUSTV_SCREENSHOTS) {
                await panel.screenshot({path: path.join(process.env.RUSTV_SCREENSHOTS, "targets-" + label + "-" + width + ".png")});
            }
        };
        await page.goto(manual + "#play/hello");
        await page.waitForFunction(() => document.querySelector("#console")?.textContent.includes("Hello, RustV"));
        await panel.locator("summary").click();
        await expectText("rustv run");
        assert.ok(await panel.locator('a[href="#api/print"]').count());
        await page.click("#copy-targets");
        assert.equal(await page.evaluate(() => window.copied), "rustv check\nrustv run");
        await layout("hello");

        await page.click("#open-files");
        await page.fill("#source-name", helper);
        await page.click("#add-source button");
        await page.waitForFunction(file => document.querySelector("#source-label").textContent === file, helper);
        const code = 'use std http as remote;\n// "⛵" and <hr> are source text\nfn fetch() { remote.get("test"); }';
        await page.fill("#editor", code);
        await expectText("full SDK");
        assert.match(await panel.locator("summary").innerText(), /2 files · Native tools needed/);
        assert.ok(await panel.locator('a[href="#api/http.get"]').count());
        await page.click("#source-tabs button:first-child");
        await layout("native");
        assert.match(await panel.locator("li button").innerText(), /· 3$/);
        assert.ok(await panel.locator("li button").evaluate(button => button.scrollWidth <= button.clientWidth + 1));
        await panel.getByRole("button", {name: /Select http\.get/}).click();
        assert.equal(await page.textContent("#source-label"), helper);
        assert.equal(await page.locator("#editor").evaluate(input =>
            input.value.slice(input.selectionStart, input.selectionEnd)), "remote.get");
        await page.fill("#editor", "use sdk zip_writer as kit;\nfn pack() { kit.create([], 100); }");
        await expectText("SDK package");
        assert.match(await panel.innerText(), /zip_writer/);
        assert.doesNotMatch(await panel.innerText(), /http\.get/);
        await page.fill("#editor", 'fn greeting() -> text { "use native; http.get()" }');
        await expectText("standard SDK");
        assert.doesNotMatch(await panel.innerText(), /Native tools needed/);
        await page.click("#reset");
        await expectText("standard SDK");
        assert.match(await panel.locator("summary").innerText(), /1 file ·/);
        await page.click("#reset");
        await page.waitForFunction(() => document.querySelector(".target-summary")?.textContent.startsWith("2 files"));

        await page.goto(manual + "#play/glow");
        await page.waitForFunction(() => document.querySelector("#lesson")?.value === "glow");
        await panel.locator("summary").click();
        await expectText("rustv play");
        assert.match(await panel.innerText(), /Lantern SDK/);
        await page.evaluate(() => document.documentElement.dataset.theme = "dark");
        await layout("glow");
        await page.goto(manual + "#play/fares");
        await page.waitForSelector("#lesson-checks");
        await panel.locator("summary").click();
        await expectText("rustv test");
        await page.click("#copy-targets");
        assert.equal(await page.evaluate(() => window.copied), "rustv check\nrustv test\nrustv run");
        await layout("exercise");
        assert.deepEqual(errors, []);
        console.log(engine.name(), width, "offline target hints, links, source selection and commands passed");
    } finally {
        await browser.close();
    }
}

(async () => { await check(chromium, 1280); await check(firefox, 320); })().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
