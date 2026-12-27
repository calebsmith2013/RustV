// SPDX-License-Identifier: GPL-3.0-only
// Serve local copies on a test origin so storage behavior is independent
// of each browser's policy for file URLs. No external requests are made.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {chromium, firefox} = require("playwright");
const root = process.argv[2];

async function check(browser, file) {
    const context = await browser.newContext({viewport: {width: 480, height: 640}});
    const page = await context.newPage();
    const errors = [];
    page.on("pageerror", e => errors.push(e.message));
    const html = fs.readFileSync(path.join(root, file));
    await context.route("**/*", route => {
        const url = new URL(route.request().url());
        if (url.hostname !== "rustv.test") return route.abort();
        return route.fulfill({contentType: "text/html", body: html});
    });
    await page.addInitScript(() => {
        if (location.search === "?quota") {
            Storage.prototype.setItem = () => { throw new DOMException("Full", "QuotaExceededError"); };
        }
        if (location.search === "?deny") {
            Object.defineProperty(window, "localStorage", {
                get() { throw new DOMException("Blocked", "SecurityError"); }
            });
        }
    });
    const url = "https://rustv.test/" + file;
    const key = "rustv.saves.v1./" + file;
    const get = () => page.evaluate(key => localStorage.getItem(key), key);
    const set = data => page.evaluate(([key, data]) => localStorage.setItem(key, data), [key, data]);
    const snapshot = n => JSON.stringify({demo: {visits: String(n)}});
    async function output(text) {
        await page.waitForFunction(text => document.querySelector("#output").textContent === text,
            text, {timeout: 15000});
    }
    async function open(expected, suffix = "") {
        await page.goto(url + suffix);
        await output(expected);
    }
    async function warning(message) {
        const note = page.locator("#save-warning");
        await note.waitFor({state: "visible"});
        assert.match(await note.innerText(), message);
    }
    try {
        await open("saved 1");
        assert.equal(await get(), snapshot(1));
        await open("saved 2");
        assert.equal(await get(), snapshot(2));
        await page.click("#open-replays");
        await page.click("#replay-record");
        await output("practice 1");
        assert.equal(await get(), snapshot(2), "recordings do not change scores");
        await open("practice 1", "?deny");
        await open("saved 3", "?quota");
        await warning(/browser could not store/);
        assert.equal(await get(), snapshot(2));
        await open("saved 3");
        assert.equal(await get(), snapshot(3));
        await set("{bad");
        await open("practice 1");
        await warning(/could not be read/);
        assert.equal(await get(), "{bad");
        await set(snapshot(5));
        await open("saved 6");
        await set(snapshot(99));
        await page.click("#picture");
        await page.keyboard.press("Space");
        await output("saved 6\nsaved 7");
        await warning(/Another window/);
        assert.equal(await get(), snapshot(99));
        await page.goto("https://rustv.test/another.html");
        await output("saved 1");
        assert.equal(await get(), snapshot(99));
        await open("saved 100");
        await page.click("#picture");
        await page.keyboard.press("Backspace");
        await page.waitForFunction(key => localStorage.getItem(key) === null, key);
        // Exercise the actual export. A second worker updates the same
        // score. The first worker must read it before the next key press.
        await open("saved 1");
        const peer = await context.newPage();
        peer.on("pageerror", e => errors.push(e.message));
        await page.evaluate(key => {
            window.addEventListener("storage", event => {
                if (event.key === key) window.receivedScore = event.newValue;
            });
        }, key);
        await peer.goto(url);
        await peer.waitForFunction(() => document.querySelector("#output").textContent === "saved 2");
        await page.bringToFront();
        await page.waitForFunction(score => window.receivedScore === score, snapshot(2));
        await page.click("#picture");
        await page.keyboard.press("Space");
        await output("saved 1\nsaved 3");
        assert.equal(await get(), snapshot(3));
        assert.equal(await page.locator("#save-warning").isVisible(), false);
        await peer.close();
        assert.deepEqual(errors, []);
    } catch (error) {
        console.error(file, errors, await page.locator("#output").textContent(),
            await page.locator("#status").textContent());
        throw error;
    } finally {
        await context.close();
    }
}

(async () => {
    for (const engine of [chromium, firefox]) {
        await require("./storage_tabs.cjs")(engine);
        const browser = await engine.launch({headless: true});
        try {
            for (const file of ["saves.html", "saves-playground.html"]) {
                if (!fs.existsSync(path.join(root, file))) continue;
                await check(browser, file);
                console.log(engine.name(), file, "restored, isolated and protected saves");
            }
        } finally {
            await browser.close();
        }
    }
})().catch(error => { console.error(error); process.exitCode = 1; });
