// SPDX-License-Identifier: GPL-3.0-only
// A separate compiler worker renders the score while the user's game is paused.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const root = path.join(__dirname, "..");
const manual = pathToFileURL(path.resolve(process.argv[2] || path.join(root, "build/site/index.html"))).href;
const lesson = id => fs.readFileSync(path.join(root, "docs/tutorials/" + id + ".rv"), "utf8");

async function test(engine) {
    const browser = await engine.launch({headless: true});
    try {
        const page = await browser.newPage({offline: true, hasTouch: true, viewport: {width: 1180, height: 820}});
        const errors = [];
        page.on("pageerror", error => errors.push(error.message));
        page.on("request", request => { if (!/^(file:|blob:|data:)/.test(request.url())) errors.push(request.url()); });
        page.setDefaultTimeout(25000);
        const el = id => page.locator("#melody-" + id);
        const click = id => el(id).click();
        const choose = index => el("choose").selectOption(String(index));
        const score = () => el("score").inputValue();
        const cell = (beat, key) => el("roll").locator('[data-column="' + (beat - 1) + '"][data-key="' + key + '"]');
        const frame = () => page.textContent("#drawing-info");
        const source = () => page.inputValue("#editor");
        const fits = () => page.evaluate(() => document.documentElement.scrollWidth <= innerWidth &&
            ["#melody-panel", "#melody-roll"].every(query => {
                const elem = document.querySelector(query);
                return elem.scrollWidth <= elem.clientWidth + 1;
            }));
        async function load(id, file = id) {
            await page.goto(manual + "#play/" + id);
            await page.waitForFunction(text => document.querySelector("#editor")?.value === text &&
                document.querySelector("#status")?.textContent.startsWith("Playing"), lesson(file));
            await page.click("#open-melody");
        }
        async function download() {
            const saving = page.waitForEvent("download");
            await click("wav");
            const file = await saving;
            assert.ok(file.suggestedFilename().endsWith(".wav"));
            const wave = fs.readFileSync(await file.path());
            assert.equal(wave.toString("ascii", 0, 4), "RIFF");
            assert.equal(wave.toString("ascii", 8, 12), "WAVE");
            assert.equal(wave.readUInt16LE(22), 2);
            assert.equal(wave.readUInt32LE(24), 44100);
            assert.equal(wave.readUInt16LE(34), 16);
            assert.equal(wave.readUInt32LE(40), wave.length - 44);
            assert.ok(wave.subarray(44).some(n => n));
            return wave;
        }

        await load("loop", "loop_lab");
        assert.ok(await fits());
        assert.equal(await el("choose").locator("option").count(), 4);
        assert.equal(await cell(1, 62).getAttribute("aria-selected"), "true");
        assert.match(await cell(2, 69).getAttribute("aria-label"), /held/);
        const original = await score();
        await cell(1, 65).click();
        assert.ok((await score()).startsWith("D4+A4+F4 ~"));
        await page.keyboard.press("ArrowRight");
        await page.keyboard.press("ArrowUp");
        await page.keyboard.press("Space");
        assert.ok((await score()).startsWith("D4+A4+F4 F#4"));
        await click("rest");
        assert.ok((await score()).startsWith("D4+A4+F4 ."));
        await click("hold");
        assert.ok((await score()).startsWith("D4+A4+F4 ~"));
        await click("longer");
        assert.match(await el("position").textContent(), /Beat 9 \/ 9/);
        await click("prev");
        await click("next");
        await click("shorter");
        await click("up");
        const changed = await score();
        assert.ok(changed.startsWith("D#4+A#4+F#4 ~"));
        await choose(1);
        const other = await score();
        await click("undo");
        assert.equal(await el("choose").inputValue(), "0");
        assert.notEqual(await score(), changed);
        await click("redo");
        assert.equal(await score(), changed);
        await choose(1);
        assert.equal(await score(), other);
        await el("bpm").fill("1");
        assert.ok(await el("run").isDisabled());
        assert.equal(await el("bpm").getAttribute("aria-invalid"), "true");
        await click("undo");
        await el("score").fill("C4 ~ J4");
        assert.match(await el("feedback").textContent(), /beat 3/i);
        assert.ok(await el("apply").isDisabled());
        await click("undo");
        assert.equal(await score(), other);
        const paused = await frame();
        await el("loop").check();
        await click("play");
        await page.waitForFunction(() => document.querySelector('#melody-roll .sounding[data-column="1"]'));
        assert.equal(await frame(), paused);
        assert.match(await el("play").textContent(), /Stop/);
        await click("cancel");
        await page.waitForFunction(old => document.querySelector("#drawing-info").textContent !== old, paused);
        assert.equal(await source(), lesson("loop_lab"));
        await page.click("#open-melody");
        assert.equal(await score(), original);
        await page.keyboard.press("Escape");

        await load("garden");
        assert.match(await el("feedback").textContent(), /BASS_LINE and TEMPO/);
        const bass = await download();
        assert.equal(bass.length, 44 + 44100 * 4 * 2);
        await page.setViewportSize({width: 320, height: 640});
        assert.ok(await fits());
        await cell(1, 55).tap();
        assert.ok((await score()).startsWith("E3+G3 ~"));
        await el("bpm").fill("180");
        await el("voice").selectOption("bell");
        await el("run").tap();
        await page.waitForFunction(() => document.querySelector("#console").textContent.includes("180") &&
            document.querySelector("#status").textContent.startsWith("Playing"));
        assert.equal(await source(), lesson("garden").replace("E3 ~ B2", "E3+G3 ~ B2")
            .replace("TEMPO = 240", "TEMPO = 180").replace('"pluck", BASS_LINE', '"bell", BASS_LINE'));
        await page.tap("#reset");
        assert.equal(await source(), lesson("garden"));

        await page.setViewportSize({width: 1180, height: 820});
        await load("stars");
        assert.match(await el("feedback").textContent(), /theme\(\)/);
        await choose("new");
        assert.match(await el("feedback").textContent(), /theme_2\(\)/);
        await click("undo");
        assert.equal(await el("choose").locator("option").count(), 2);
        await click("redo");
        assert.match(await el("feedback").textContent(), /theme_2\(\)/);
        await click("undo");
        await click("run");
        await page.waitForFunction(() => document.querySelector("#status").textContent.startsWith("Playing"));
        assert.ok((await source()).includes("fn theme() -> result<art.Sound>"));
        assert.ok(!(await source()).includes("theme_2"));
        await page.click("#open-melody");
        assert.equal(await el("choose").locator("option").count(), 2);
        await click("cancel");

        // A saved score with escaped newlines should sound the same as one with spaces.
        const withBreak = lesson("garden").replace("E3 ~ B2", "E3\\n~ B2");
        await page.fill("#editor", withBreak);
        await page.click("#open-melody");
        assert.ok((await score()).startsWith("E3 ~ B2"));
        assert.deepEqual(await download(), bass);
        await el("voice").selectOption("sine");
        await click("apply");
        assert.equal(await source(), withBreak.replace('"pluck", BASS_LINE', '"sine", BASS_LINE'));
        await page.goto(manual + "#play/hello");
        await page.waitForFunction(() => document.querySelector("#editor")?.value.includes("greeting"));
        assert.ok(await page.isHidden("#open-melody"));
        assert.deepEqual(errors, []);
        console.log(engine.name(), "offline piano roll, playback, WAV, undo, templates and touch passed");
    } finally {
        await browser.close();
    }
}

(async () => { await test(chromium); await test(firefox); })().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
