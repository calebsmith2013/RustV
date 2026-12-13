// SPDX-License-Identifier: GPL-3.0-only
// Text entry uses the shared controls in the manual and in downloaded HTML.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const manual = pathToFileURL(path.resolve(process.argv[2] || "build/site/index.html")).href;

async function test(engine) {
    const browser = await engine.launch({headless: true});
    const temp = fs.mkdtempSync(path.join(os.tmpdir(), "rustv typing "));
    try {
        const page = await browser.newPage({offline: true, hasTouch: true, viewport: {width: 1180, height: 830}});
        page.setDefaultTimeout(30000);
        const errors = [];
        page.on("pageerror", error => errors.push(error.message));
        page.on("request", r => { if (!/^(file:|blob:|data:)/.test(r.url())) errors.push(r.url()); });
        const playing = () => page.waitForFunction(() => document.querySelector("#status")?.textContent.startsWith("Playing"));
        const has = value => page.waitForFunction(text =>
            (document.querySelector("#console") || document.querySelector("#output")).textContent.includes(text), value);
        const text = page.locator("#game-text");
        const next = async () => {
            const frame = Number(await page.getAttribute("#picture", "data-frame"));
            await page.waitForFunction(n => Number(document.querySelector("#picture").dataset.frame) > n + 1, frame);
        };
        await page.goto(manual + "#play/api-lantern-edit-a-name");
        await playing();
        await text.waitFor();
        assert.match(await page.textContent("#play-hint"), /press Enter to send/);
        await page.focus("#picture");
        await page.keyboard.press("Backspace");
        await next();
        await text.fill("n🌙");
        await next();
        assert.doesNotMatch(await page.textContent("#console"), /Hello/);
        await text.press("Enter");
        await has("Hello, Fern🌙!");
        assert.equal(await text.inputValue(), "");
        await page.click("#game-erase");
        await next();
        await page.focus("#picture");
        await page.keyboard.press("Enter");
        await has("Hello, Fern!");
        await page.setViewportSize({width: 320, height: 700});
        await text.tap();
        await page.keyboard.insertText("雪");
        await page.tap("#game-typing button[type=submit]");
        await has("Hello, Fern雪!");
        assert.ok(await page.evaluate(() => {
            const box = document.querySelector("#game-typing");
            const panel = document.querySelector("#canvas");
            return panel.scrollHeight <= panel.clientHeight + 1 &&
                box.scrollWidth <= box.clientWidth + 1 && box.getBoundingClientRect().right <= innerWidth &&
                document.documentElement.scrollWidth <= innerWidth;
        }));
        if (process.env.RUSTV_ENTRY_SHOTS) await page.screenshot({path: "build/lantern-fun/typing-phone.png"});
        await page.setViewportSize({width: 1110, height: 850});
        await page.click("#open-replays");
        await page.click("#replay-record");
        await page.waitForFunction(() => document.querySelector("#status").textContent.startsWith("Recording"));
        await text.fill(" Å☀");
        await text.press("Enter");
        await has("Hello, Fern Å☀!");
        await page.click("#open-replays");
        const saved = page.waitForEvent("download");
        await page.click("#replay-save");
        const tape = JSON.parse(fs.readFileSync(await (await saved).path(), "utf8"));
        const committed = tape.frames.filter(frame => frame.text);
        assert.equal(committed.length, 1);
        assert.equal(committed[0].text, " Å☀");
        assert.ok(committed[0].pressed.includes("Return"));
        await page.click("#replay-watch");
        await text.waitFor({state: "hidden"});
        await page.waitForFunction(() => document.querySelector("#status").textContent.startsWith("Exit 0"));
        await has("Hello, Fern Å☀!");
        await page.click("#run");
        await playing();
        const savePage = async name => {
            const file = path.join(temp, name);
            const exported = page.waitForEvent("download");
            await page.click("#save-html");
            await (await exported).saveAs(file);
            const options = JSON.parse(/^const RUSTV_INPUT = (.+);$/m.exec(fs.readFileSync(file, "utf8"))[1]);
            return {url: pathToFileURL(file).href, options};
        };
        // Never include a captured name by default, even after explicitly
        // sharing it once or closing the dialog without saving.
        await page.click("#export-game");
        assert.ok(await page.isChecked("#without-replay"));
        assert.match(await page.textContent("#recording-note"), /typed text/);
        assert.ok((await page.textContent("#recording-label")).includes(String(tape.frames.length)));
        await page.check("#with-recording");
        await page.click("#close-export");
        await page.click("#export-game");
        assert.ok(await page.isChecked("#without-replay"));
        await page.check("#with-recording");
        const shared = await savePage("with-name.html");
        assert.deepEqual(JSON.parse(Buffer.from(shared.options.replay, "base64").toString()), tape);
        await page.click("#export-game");
        assert.ok(await page.isChecked("#without-replay"));
        const clean = await savePage("name.html");
        assert.ok(!("replay" in clean.options));
        const source = await page.inputValue("#editor");
        await page.fill("#editor", source.replace("240, 84", "250, 84"));
        await page.click("#run");
        await playing();
        await page.click("#export-game");
        assert.ok(await page.isHidden("#include-recording"));
        assert.match(await page.textContent("#recording-note"), /240 × 84/);
        await page.click("#close-export");
        await page.goto(shared.url);
        await playing();
        await page.click("#open-replays");
        await page.click("#replay-demo");
        await page.waitForFunction(() => document.querySelector("#status").textContent === "Finished");
        await has("Hello, Fern Å☀!");
        await page.goto(clean.url);
        await playing();
        await text.fill("雪");
        await text.press("Enter");
        await has("Hello, Fern雪!");
        await page.goto(manual + "#play/api-lantern-capture-typed-characters");
        await playing();
        await text.fill("Café");
        await text.press("Enter");
        await has("Café");
        await text.waitFor({state: "hidden"});
        assert.ok(await page.locator("#picture").evaluate(canvas => canvas === document.activeElement));
        await page.tap("#picture");
        await text.waitFor();
        assert.equal(await text.inputValue(), "");
        await text.fill("unsent");
        await page.focus("#picture");
        await page.keyboard.press("Enter");
        await text.waitFor({state: "hidden"});
        await page.tap("#picture");
        await text.waitFor();
        assert.equal(await text.inputValue(), "");
        assert.doesNotMatch(await page.textContent("#console"), /unsent/);
        assert.deepEqual(errors, []);
        console.log(engine.name() + " canvas typing, touch entry, replay and offline text controls passed");
    } finally {
        await browser.close();
        fs.rmSync(temp, {force: true, recursive: true});
    }
}
(async () => { for (const engine of [chromium, firefox]) await test(engine); })()
    .catch(error => { console.error(error); process.exitCode = 1; });
