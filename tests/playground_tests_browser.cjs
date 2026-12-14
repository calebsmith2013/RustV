// SPDX-License-Identifier: GPL-3.0-only
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const site = process.env.RUSTV_DOCS || path.join(__dirname, "../build/site");
const manual = pathToFileURL(path.resolve(site, "index.html")).href;
const helper = "tests/railway-station-signs-in-the-terminal.rv";
const source = `module station;
use std test;
fn test_long_route_to_the_station_in_cherry_town() { check(); }
fn check() {
    print("🚆"); test.expect(false, "<button>Wrong sign</button>");
}`;

async function check(engine, width) {
    const browser = await engine.launch({headless: true});
    try {
        const page = await browser.newPage({offline: true, hasTouch: true, viewport: {width, height: 860}});
        const errors = [];
        page.on("pageerror", e => errors.push(e.message));
        page.on("request", r => { if (!/^(file:|blob:|data:)/.test(r.url())) errors.push(r.url()); });
        const panel = page.locator("#project-tests");
        const results = page.locator("#test-results");
        const status = summary => page.waitForFunction(text =>
            document.querySelector("#test-summary")?.textContent === text, summary);
        async function layout(label) {
            assert.ok(await panel.evaluate(el => document.body.scrollWidth <= innerWidth &&
                [el, ...el.querySelectorAll("li, pre, button")].every(box => box.scrollWidth <= box.clientWidth + 1)), label);
            if (process.env.RUSTV_SCREENSHOTS) {
                await panel.screenshot({path: path.join(process.env.RUSTV_SCREENSHOTS, "tests-" + label + "-" + width + ".png")});
            }
        }
        await page.goto(manual + "#play/test-a-sign");
        await page.waitForFunction(() => document.querySelector("#console")?.textContent === "HELLO\n");
        await status("2 tests");
        await page.tap("#run-tests");
        await status("1 passed, 1 failed");
        await layout("one");
        assert.match(await results.innerText(), /expected "HELLO!", received "HELLO"/);
        assert.equal(await results.locator("li").count(), 2);
        await results.locator(".test-line").first().tap();
        const caret = () => page.locator("#editor").evaluate(el => el.value.slice(el.selectionStart, el.selectionStart + 4));
        assert.equal(await caret(), "test");
        await page.getByRole("button", {name: "Trace test_greeting"}).tap();
        await page.waitForSelector("#trace-state:visible");
        assert.match(await page.textContent("#trace-stack"), /test_greeting/);
        assert.doesNotMatch(await page.textContent("#console"), /test_source_size/);
        assert.equal(await results.locator("li").count(), 2);
        await page.tap("#trace-start");
        await page.waitForSelector("#trace-state:visible");
        assert.match(await page.textContent("#trace-stack"), /test_greeting/);
        const sign = await page.inputValue("#editor");
        await page.fill("#editor", sign.replace("text.upper(word)", 'text.upper(word) + "!"'));
        assert.equal(await results.locator("li").count(), 0);
        await page.tap("#run-tests");
        await status("2 passed, 0 failed");
        assert.doesNotMatch(await page.textContent("#lesson option:checked"), /✓/);
        await page.tap("#run");
        await page.waitForFunction(() => document.querySelector("#feedback")?.textContent.includes("complete"));

        await page.tap("#open-files");
        await page.fill("#source-name", helper);
        await page.tap("#add-source button");
        await page.waitForFunction(file => document.querySelector("#source-label").textContent === file, helper);
        await page.fill("#editor", source);
        await status("3 tests");
        await page.tap("#source-tabs button:first-child");
        await page.tap("#run-tests");
        await status("2 passed, 1 failed");
        await page.evaluate(() => document.documentElement.dataset.theme = "dark");
        await layout("helper");
        assert.equal(await results.locator("pre button").count(), 0);
        assert.match(await results.textContent(), /🚆\n<button>Wrong sign<\/button>/);
        await results.locator('[data-pass="false"] .test-line').tap();
        assert.equal(await page.textContent("#source-label"), helper);
        assert.equal(await caret(), "test", "columns count Unicode scalar values");
        await page.fill("#editor", "fn test_invalid(int x) {}");
        await page.tap("#run-tests");
        await status("Check the console");
        assert.match(await page.textContent("#console"), /without parameters/);
        assert.equal(await results.locator("li").count(), 0);

        await page.goto(manual + "#play/hello");
        await page.waitForFunction(() => document.querySelector("#console")?.textContent.includes("Hello, RustV"));
        assert.ok(await panel.isHidden());
        await page.fill("#editor", 'fn word() -> text { "fn test_fake() {}" }\n// fn test_comment() {}');
        await page.click("#project-targets summary");
        await page.waitForFunction(() => document.querySelector(".target-body").textContent.includes("rustv check --lib"));
        assert.ok(await panel.isHidden());
        await page.fill("#editor", 'fn test_library() -> bool { true }');
        await status("1 test");
        await page.click(".input-drawer summary");
        await page.fill("#args", '"');
        await page.tap("#run-tests");
        await status("1 passed, 0 failed");
        assert.match(await page.innerText(".target-body"), /rustv check --lib\nrustv test/);
        await page.tap("#reset");
        assert.ok(await panel.isHidden());
        assert.deepEqual(errors, []);
        console.log(engine.name(), width, "offline tests, trace, multi-file navigation, diagnostics and layout passed");
    } finally {
        await browser.close();
    }
}
(async () => { await check(chromium, 1280); await check(firefox, 320); })().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
