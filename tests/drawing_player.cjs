// Exercise both one-file players from disk, including the actual download.
"use strict";
const assert = require("node:assert/strict");
const {execFileSync} = require("node:child_process");
const fs = require("node:fs");
const path = require("node:path");
const {pathToFileURL} = require("node:url");

async function download(page, selector, name) {
    const started = page.waitForEvent("download");
    await page.click(selector);
    const artifact = await started;
    assert.equal(artifact.suggestedFilename(), name);
    return artifact;
}

async function pixels(page, name, width, height) {
    const artifact = await download(page, "#save-frame", name + ".png");
    const file = await artifact.path();
    return execFileSync("python3", ["-c", [
        "from lantern_pixels import rgba",
        "import sys",
        "sys.stdout.buffer.write(rgba(sys.stdin.buffer.read(), int(sys.argv[1]), int(sys.argv[2])))",
    ].join("\n"), String(width), String(height)], {
        cwd: __dirname, input: fs.readFileSync(file),
    });
}

async function picture(page, name, width, height, expected) {
    await page.waitForSelector("#save-frame:visible");
    const contrast = await page.locator("#save-frame").evaluate(button => {
        const luminance = rgb => rgb.match(/\d+/g).slice(0, 3).reduce((sum, byte, i) => {
            const x = byte / 255;
            const y = x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
            return sum + y * [0.2126, 0.7152, 0.0722][i];
        }, 0);
        const style = getComputedStyle(button);
        const a = luminance(style.color), b = luminance(style.backgroundColor);
        return (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05);
    });
    assert.ok(contrast >= 4.5, "Save PNG contrast " + contrast);
    assert.equal(await page.textContent("#status"), "Drawing complete");
    assert.equal(await page.textContent("#drawing-info"), width + " × " + height + " pixels");
    for (const selector of ["#again", "#open-replays", ".game-tools"]) {
        assert.ok(await page.isHidden(selector), selector);
    }
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    assert.deepEqual(await pixels(page, name, width, height), expected);
}

exports.compiled = async (page, root) => {
    const size = page.viewportSize();
    try {
        await page.setViewportSize({width: 320, height: 680});
        for (const [name, width, height] of [["postcard", 3, 2], ["reef", 472, 224]]) {
            await page.goto(pathToFileURL(path.join(root, name + ".html")).href);
            const expected = fs.readFileSync(path.join(root, name + "-0-0.rgba"));
            await picture(page, name, width, height, expected);
            if (name === "postcard") {
                const saved = await download(page, "#save-file", "out.bin");
                assert.deepEqual(fs.readFileSync(await saved.path()), Buffer.from([0, 255, 128, 127]));
            } else {
                assert.ok(await page.isHidden("#save-file"));
            }
            assert.ok(await page.isHidden("#source"));
            assert.match(await page.textContent("#caption"), /<script>/);
            assert.ok(!await page.evaluate(() => window.outside));
            await page.click("#console-toggle");
            assert.equal(await page.textContent("#output"), name === "reef" ? "SWAPPED" : "postcard");
        }
    } finally {
        await page.setViewportSize(size);
    }
};

exports.playground = async page => {
    const root = fs.mkdtempSync(path.join(require("node:os").tmpdir(), "rustv drawing "));
    const player = await page.context().browser().newPage({offline: true, viewport: {width: 360, height: 740}});
    try {
        const problems = [];
        player.on("pageerror", error => problems.push(error.message));
        player.on("request", r => {
            if (!/^(file:|blob:|data:)/.test(r.url())) problems.push(r.url());
        });
        const source = await page.inputValue("#editor");
        assert.ok(await page.isHidden("#open-replays"));
        const expected = await pixels(page, "draw", 256, 144);
        assert.deepEqual([...expected.subarray((32 * 256 + 160) * 4, (32 * 256 + 161) * 4)], [255, 177, 102, 255]);
        await page.click("#export-game");
        await page.waitForSelector("#web-save[open]");
        assert.equal(await page.textContent("#web-heading"), "Save a drawing");
        assert.ok(await page.isHidden("#include-demo"));
        assert.ok(await page.isHidden("#game-hint"));
        const html = await download(page, "#save-html", "draw.html");
        const file = path.join(root, "draw.html");
        await html.saveAs(file);
        await player.goto(pathToFileURL(file).href);
        await picture(player, "draw", 256, 144, expected);
        const original = await download(player, "#source", "main.rv");
        assert.equal(fs.readFileSync(await original.path(), "utf8"), source);
        assert.deepEqual(problems, []);
        // Firefox keeps the new offline player in front until asked to switch.
        await page.bringToFront();
        await page.locator("#editor").press("End");
        await page.keyboard.type(" ");
        assert.equal((await page.inputValue("#editor")).length, source.length + 1);
        assert.ok(await page.isHidden("#export-game"));
        assert.ok(await page.isHidden("#save-frame"));
    } finally {
        await player.close();
        fs.rmSync(root, {recursive: true});
    }
};
