// Run via tests/web_target.py --browser. No server or third-party CDN.
"use strict";
const assert = require("node:assert/strict");
const {chromium, firefox} = require("playwright");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const fs = require("node:fs");
const saveFrame = require("./frame_png.cjs");
const root = process.argv[2];
async function check(engine, name) {
    const browser = await engine.launch({headless: true});
    try {
        const page = await browser.newPage({
            viewport: {width: 1280, height: 820}, reducedMotion: "reduce", offline: true,
        });
        const errors = [];
        page.on("pageerror", err => errors.push(err.message));
        page.on("request", req => {
            if (!/^(file:|blob:|data:)/.test(req.url())) errors.push(req.url());
        });
        await page.addInitScript(() => {
            // Observe the real sample buffers about to be scheduled.
            const start = AudioBufferSourceNode.prototype.start;
            window.audioPlayed = 0;
            window.schedule = [];
            AudioBufferSourceNode.prototype.start = function(...args) {
                if (this.buffer?.sampleRate === 44100 && this.buffer.numberOfChannels === 2 &&
                    this.buffer.getChannelData(0).some(value => Math.abs(value) > 0.01)) {
                    window.audioPlayed += this.buffer.length;
                    window.schedule.push([args[0], this.buffer.duration]);
                }
                return start.apply(this, args);
            };
        });
        page.setDefaultTimeout(12000);
        const status = (text, timeout = 12000) =>
            page.waitForFunction(value => document.getElementById("status")?.textContent === value,
                text, {timeout});
        const open = async (key, state) => {
            await page.goto(pathToFileURL(path.join(root, key + ".html")).href);
            await status(state);
            assert.ok(await page.isHidden("#source"));
            assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
            assert.ok(!await page.evaluate(() => window.outside));
        };
        const frame = async value =>
            page.waitForFunction(n => Number(document.getElementById("picture")?.dataset.frame) >= n, value);
        const pixels = () => page.locator("#picture").evaluate(canvas => canvas.toDataURL());
        await require("./drawing_player.cjs").compiled(page, root);
        await open("custom", "Paused");
        assert.equal(await page.title(), "Sky </script> 雨 · RustV");
        assert.match(await page.textContent("#play-hint"), /<script>/);
        await page.click("#console-toggle");
        assert.match(await page.textContent("#output"), /<script>/);
        assert.ok(await page.isVisible("#output"));
        await page.click("#game-step");
        await frame(1);
        await page.click("#game-expand");
        await page.waitForSelector("#enlarged[open] #picture");
        await saveFrame(page, "lantern");
        await page.keyboard.press("Escape");
        await page.waitForSelector("#stage #picture");
        await page.click("#game-pause");
        await status("Playing");
        await page.keyboard.press("e");
        await status("Could not play the game");
        assert.equal(await page.textContent("#output"), "callback error");
        await page.click("#again");
        await status("Paused");
        await page.click("#game-pause");
        await page.keyboard.press("Escape");
        await status("Finished");
        await page.emulateMedia({reducedMotion: "no-preference", colorScheme: "dark"});
        await page.setViewportSize({width: 360, height: 740});
        await open("tea", "Playing");
        await require("./tea_browser.cjs")(page);
        await open("loop", "Playing");
        await require("./loop_browser.cjs")(page, path.join(root, "expected.wav"));
        await open("entry", "Playing");
        const field = page.locator("#game-text");
        await field.fill("雪🌷");
        await field.press("Enter");
        await page.waitForFunction(() => document.querySelector("#output").textContent.includes("ab雪🌷@4"));
        assert.equal(await field.inputValue(), "");
        await page.click("#game-erase");
        await page.waitForFunction(() => document.querySelector("#output").textContent.includes("ab雪@3"));
        await open("lens", "Playing");
        await require("./lens_browser.cjs")(page);
        await open("kingfisher", "Playing");
        const palette = index => page.waitForFunction(i => {
            const data = document.getElementById("picture").getContext("2d").getImageData(103 + 9 * i, 116, 1, 1).data;
            return data[0] === 255 && data[1] === 229 && data[2] === 172;
        }, index);
        await palette(0);
        await page.keyboard.press("Space");
        await palette(1);
        await page.click("#picture");
        await palette(2);
        await page.evaluate(() => Object.defineProperty(navigator, "getGamepads", {
            configurable: true,
            value: () => [{mapping: "standard", connected: true, axes: [], buttons: [{pressed: true}]}],
        }));
        await palette(0);
        await page.evaluate(() => delete navigator.getGamepads);
        await page.click("#open-replays");
        await page.click("#replay-record");
        await status("Recording");
        await page.keyboard.press("Space");
        await palette(1);
        await page.click("#game-pause");
        await page.waitForSelector("#game-step:enabled");
        const image = await pixels();
        await page.click("#open-replays");
        const download = page.waitForEvent("download");
        await page.click("#replay-save");
        const file = await download;
        const tape = JSON.parse(fs.readFileSync(await file.path(), "utf8"));
        assert.ok(tape.frames.some(frame => frame.pressed?.includes("Space")));
        await page.click("#replay-watch");
        await status("Finished");
        assert.equal(await pixels(), image);
        await page.setViewportSize({width: 1220, height: 840});
        await open("bells", "Playing");
        assert.equal(await page.getAttribute("#game-sound", "aria-pressed"), "false");
        await page.click("#game-sound");
        assert.equal(await page.getAttribute("#game-sound", "aria-pressed"), "true");
        await page.keyboard.press("a");
        await page.waitForFunction(() => window.audioPlayed > 1000);
        await page.click("#game-sound");
        await open("rose", "Playing");
        await frame(1);
        const rim = await pixels();
        await page.click("#picture");
        // Frame four can already be on screen before the keys arrive.
        // Wait for each control's visible effect, then check the full reset.
        const petals = await page.locator("#picture").evaluate(canvas =>
            Array.from(canvas.getContext("2d").getImageData(219, 112, 79, 20).data));
        await page.keyboard.press("p");
        await page.waitForFunction(before => document.querySelector("#picture").getContext("2d")
            .getImageData(219, 112, 79, 20).data.some((channel, i) => channel !== before[i]), petals);
        await page.keyboard.press("c");
        await page.waitForFunction(() => {
            const [r, g, b] = document.querySelector("#picture").getContext("2d").getImageData(247, 94, 1, 1).data;
            return r === 38 && g === 35 && b === 65;
        });
        assert.notEqual(rim, await pixels());
        await page.keyboard.press("r");
        await page.waitForFunction(data => document.querySelector("#picture").toDataURL() === data, rim);
        await open("garden", "Playing");
        await page.click("#game-sound");
        // A gap on a busy machine may cause a clock reset. Require several
        // adjacent buffers scheduled end to end, independent of frame rate.
        await page.waitForFunction(() => window.schedule.filter(([start], i, items) => i > 0 &&
            Math.abs(items[i-1][0] + items[i-1][1] - start) < 1e-7).length >= 4);
        await page.click("#game-pause");
        await status("Paused");
        const paused = await page.evaluate(() => window.schedule.length);
        await page.click("#game-pause");
        await status("Playing");
        await page.waitForFunction(n => window.schedule.length > n, paused);
        await open("cove", "Playing");
        await page.click("#open-replays");
        await page.click("#replay-demo");
        await status("Replaying");
        // A busy software browser can take more than 35 s for 268 frames.
        // Fail promptly on a stalled replay or a player error. The outer
        // process deadline still bounds a replay that never reaches its end.
        let previous = -1;
        while (true) {
            const progress = await page.waitForFunction(last => {
                const state = document.querySelector("#status").textContent;
                if (state !== "Replaying") return {state};
                const frame = Number(document.querySelector("#picture").dataset.frame);
                return frame >= last + 8 && {state, frame};
            }, previous, {polling: 200});
            const {state, frame} = await progress.jsonValue();
            await progress.dispose();
            if (state !== "Replaying") {
                assert.equal(state, "Finished", await page.textContent("#output"));
                break;
            }
            previous = frame;
        }
        assert.equal(await page.textContent("#output"), "The cove is lit!");
        const bytes = await page.locator("#picture").evaluate(canvas => {
            const data = canvas.getContext("2d").getImageData(0, 0, 320, 180).data;
            let value = "";
            for (let i = 0; i < data.length; i += 4096) value += String.fromCharCode(...data.subarray(i, i + 4096));
            return btoa(value);
        });
        const final = JSON.parse(fs.readFileSync(path.join(root, "checks.json"), "utf8")).cove.at(-1);
        assert.ok(fs.readFileSync(path.join(root, final.file)).equals(Buffer.from(bytes, "base64")));
        assert.deepEqual(errors, []);
        console.log(name, "passed standalone offline game controls, stereo playback, recordings and final pixels");
    } finally { await browser.close(); }
}

(async () => {
    await check(chromium, "Chromium");
    await check(firefox, "Firefox");
})().catch(error => { console.error(error); process.exitCode = 1; });
