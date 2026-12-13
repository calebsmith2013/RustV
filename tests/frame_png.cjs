// SPDX-License-Identifier: GPL-3.0-only
// Given a still or a paused game, compare the downloaded image with
// the canvas bitmap, independent of CSS size and PNG compression.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");

module.exports = async function saveFrame(page, name) {
    const number = await page.locator("#picture").getAttribute("data-frame");
    const saving = page.waitForEvent("download");
    await page.getByRole("button", {name: "Save PNG", exact: true}).click();
    const file = await saving;
    assert.equal(file.suggestedFilename(), name + (number === null ? "" : "-frame-" + number) + ".png");
    const png = fs.readFileSync(await file.path());
    assert.equal(png.subarray(0, 8).toString("hex"), "89504e470d0a1a0a");
    const matches = await page.locator("#picture").evaluate(async (canvas, encoded) => {
        const bytes = Uint8Array.from(atob(encoded), ch => ch.charCodeAt(0));
        const image = await createImageBitmap(new Blob([bytes], {type: "image/png"}));
        const {width, height} = canvas;
        if (image.width !== width || image.height !== height) return false;
        const copy = Object.assign(document.createElement("canvas"), {width, height});
        copy.getContext("2d").drawImage(image, 0, 0);
        image.close();
        const pixels = c => c.getContext("2d").getImageData(0, 0, width, height).data;
        const expected = pixels(canvas);
        return pixels(copy).every((value, i) => value === expected[i]);
    }, png.toString("base64"));
    assert.ok(matches, file.suggestedFilename());
    assert.equal(await page.locator("#picture").getAttribute("data-frame"), number);
};
