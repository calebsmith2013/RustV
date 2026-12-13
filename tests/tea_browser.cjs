// SPDX-License-Identifier: GPL-3.0-only
// The host must keep updating even while the tea clock is paused.
const assert = require("node:assert/strict");
module.exports = async function checkTea(page) {
    const picture = page.locator("#picture");
    const color = (x, y, rgb) => page.waitForFunction(([x, y, rgb]) => {
        const pixel = document.querySelector("#picture").getContext("2d").getImageData(x, y, 1, 1).data;
        return pixel[0] * 65536 + pixel[1] * 256 + pixel[2] === rgb;
    }, [x, y, rgb]);
    const brewing = () => color(262, 105, 0x503036); // The cat wakes up.
    const paused = () => color(135, 64, 0x153638); // The pause sign appears.
    const pixels = () => picture.evaluate(canvas => canvas.toDataURL());
    const advance = async () => {
        const tick = Number(await picture.getAttribute("data-frame"));
        await page.waitForFunction(n => Number(document.querySelector("#picture").dataset.frame) >= n + 3, tick);
    };
    await picture.focus();
    await page.keyboard.press("Space");
    await brewing();
    await page.focus("#game-pause");
    await paused();
    const frozen = await pixels();
    await advance();
    assert.equal(await pixels(), frozen);
    await picture.focus();
    await advance();
    assert.equal(await pixels(), frozen);
    await page.keyboard.press("Space");
    await brewing();
    await page.evaluate(() => {
        document.querySelector("#game-pause").focus();
        document.querySelector("#picture").focus();
    });
    await paused();
    await picture.click();
    await brewing();
};
