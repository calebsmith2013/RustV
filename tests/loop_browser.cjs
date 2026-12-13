// SPDX-License-Identifier: GPL-3.0-only
// Run inside the manual and in the standalone offline player.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");

module.exports = async function cutLoop(page, reference) {
    await page.waitForFunction(() => {
        const frame = document.getElementById("picture");
        return frame?.width === 416 && frame.height === 256 && Number(frame.dataset.frame) > 0;
    });
    const canvas = page.locator("#picture");
    await canvas.scrollIntoViewIfNeeded();
    await canvas.focus();
    assert.ok(await page.isHidden("#save-file"));
    const advance = async () => {
        const at = await canvas.evaluate(f => Number(f.dataset.frame));
        await page.waitForFunction(n => Number(document.getElementById("picture").dataset.frame) >= n + 2, at);
    };
    await page.keyboard.press("n");
    await advance();
    const rect = await canvas.boundingBox();
    const scale = Math.min(rect.width / 416, rect.height / 256);
    const move = x => page.mouse.move(rect.x + rect.width / 2 + (x - 208) * scale, rect.y + rect.height / 2 + 36 * scale);
    await move(273);
    await page.mouse.down();
    await advance();
    await move(228);
    await page.mouse.up();
    await advance();
    await page.keyboard.press("s");
    await page.waitForSelector("#save-file:visible");
    const name = "loop-2-5-6.wav";
    assert.equal(await page.textContent("#save-file"), "Save " + name);
    const saving = page.waitForEvent("download");
    await page.click("#save-file");
    const artifact = await saving;
    assert.equal(artifact.suggestedFilename(), name);
    const bytes = fs.readFileSync(await artifact.path());
    assert.equal(bytes.length, 58844);
    assert.equal(bytes.toString("ascii", 0, 4), "RIFF");
    assert.ok(bytes.subarray(44).some(v => v !== 0));
    if (reference) assert.ok(bytes.equals(fs.readFileSync(reference)), "download differs from the replay");
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    await page.click("#game-restart");
    await page.waitForSelector("#save-file", {state: "hidden"});
    await page.waitForSelector("#game-restart:visible");
};
