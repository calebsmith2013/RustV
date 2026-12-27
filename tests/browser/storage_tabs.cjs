// SPDX-License-Identifier: GPL-3.0-only
// Feed two independent page hosts through the same browser storage and lock
// APIs as an export. No worker timing assumptions or external requests.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {chromium, firefox} = require("playwright");
const player = fs.readFileSync(path.join(__dirname, "../../web/player.js"), "utf8");
const source = player.slice(player.indexOf("function programSaves()"), player.indexOf("function playLantern()"));
assert.ok(source.includes("function programSaves()"));

async function checkTabs(engine) {
    const browser = await engine.launch({headless: true});
    const errors = [];
    try {
        const context = await browser.newContext({viewport: {width: 340, height: 600}});
        const url = "https://rustv.test/tabs.html";
        const key = "rustv.saves.v1./tabs.html";
        const snapshot = n => ({demo: {visits: String(n)}});
        const json = n => JSON.stringify(snapshot(n));
        const html = '<p id="save-warning" hidden></p><section id="save-drafts" hidden></section>' +
            '<script>const $=q=>document.querySelector(q), download=(name,data)=>window.saved=data;\n' +
            source + '\nconst app=programSaves();</script>';
        await context.route("**/*", route => route.request().url() === url ?
            route.fulfill({contentType: "text/html", body: html}) : route.abort());
        const first = await context.newPage(), next = await context.newPage();
        for (const page of [first, next]) {
            page.on("pageerror", e => errors.push(e.message));
            await page.goto(url);
            assert.equal(await page.evaluate(() => app.readSaves({})), "{}");
        }
        const read = page => page.evaluate(() => app.readSaves({}));
        const get = () => first.evaluate(k => localStorage.getItem(k), key);
        const write = (page, n) => page.evaluate(saves => app.writeSaves({saves}), snapshot(n));
        const changed = async (page, value) => {
            const update = await page.waitForFunction(() => app.changes(), null, {timeout: 10000});
            assert.equal(await update.jsonValue(), value);
            assert.equal(await page.evaluate(() => app.changes()), undefined);
        };
        await write(first, 1);
        await changed(next, json(1));
        await write(next, 2);
        await changed(first, json(2));
        await first.evaluate(() => app.writeSaves({saves: {}}));
        await changed(next, "{}");
        assert.equal(await get(), null);
        // Both tabs have the same base. Exactly one publication wins.
        await Promise.all([write(first, 31), write(next, 47)]);
        const saved = await get();
        assert.ok([json(31), json(47)].includes(saved));
        const losing = saved === json(31) ? next : first;
        const draft = saved === json(31) ? json(47) : json(31);
        const note = losing.locator("#save-warning");
        assert.match(await note.textContent(), /Another window.*separate draft/);
        // A tab close must not erase a pending decision. Downloading and
        // discarding a draft must leave the winner untouched.
        await losing.reload();
        assert.equal(await read(losing), saved);
        await losing.getByRole("button", {name: "Download Draft 1"}).click();
        assert.equal(await losing.evaluate(() => window.saved), draft);
        losing.once("dialog", dialog => dialog.dismiss());
        await losing.getByRole("button", {name: "Discard Draft 1"}).click();
        assert.equal(await read(losing), saved);
        losing.once("dialog", dialog => dialog.accept());
        await losing.getByRole("button", {name: "Discard Draft 1"}).click();
        await losing.locator("#save-drafts").waitFor({state: "hidden"});
        assert.equal(await get(), saved);
        assert.equal(await read(first), saved);
        // A restarted worker cannot publish a result already waiting on a lock.
        await first.evaluate(async ([key, saves]) => {
            let start, finish;
            const running = new Promise(resolve => start = resolve);
            const wait = new Promise(resolve => finish = resolve);
            const held = navigator.locks.request(key, () => { start(); return wait; });
            await running;
            const publishing = app.writeSaves({saves});
            app.readSaves({record: true});
            finish();
            await Promise.all([held, publishing]);
        }, [key, snapshot(91)]);
        assert.equal(await get(), saved);
        assert.equal(await first.evaluate(() => app.changes()), undefined);
        assert.equal(await read(first), saved);
        // Suppress event delivery to model a suspended tab. Visibility
        // refresh reads the newest value rather than applying event payloads.
        await first.evaluate(k => {
            localStorage.setItem(k, JSON.stringify({demo:{visits:"99"}}));
            document.dispatchEvent(new Event("visibilitychange"));
        }, key);
        await changed(first, json(99));
        await first.evaluate(() => {
            Storage.prototype.setItem = () => { throw new DOMException("Full", "QuotaExceededError"); };
        });
        await write(first, 100);
        assert.equal(await get(), json(99));
        await first.getByRole("button", {name: "Download Current session"}).click();
        assert.equal(await first.evaluate(() => window.saved), json(100));
        assert.deepEqual(errors, []);
        console.log(engine.name(), "coordinated writes, recovery, restart, resume and quota passed");
    } finally {
        await browser.close();
    }
}

module.exports = checkTabs;
if (require.main === module) (async () => {
    for (const engine of [chromium, firefox]) await checkTabs(engine);
})().catch(error => { console.error(error); process.exitCode = 1; });
