// Exercise the shipped editor with real pointer capture, focus and downloads.
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const fs = require("node:fs");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const root = path.join(__dirname, "..");
const manual = pathToFileURL(path.resolve(process.argv[2] || path.join(root, "build/site/index.html"))).href;
const original = fs.readFileSync(path.join(root, "examples/lantern/stack.rv"), "utf8");

async function test(engine) {
    const browser = await engine.launch({headless: true});
    try {
        const page = await browser.newPage({offline: true, hasTouch: true, viewport: {width: 1180, height: 820}});
        const errors = [];
        page.on("pageerror", err => errors.push(err.message));
        page.on("request", req => { if (!/^(file:|blob:|data:)/.test(req.url())) errors.push(req.url()); });
        page.setDefaultTimeout(25000);
        const value = () => page.inputValue("#editor");
        const playing = () => page.waitForFunction(() => document.querySelector("#status")?.textContent.startsWith("Playing"));
        const grid = page.locator("#sprite-grid");
        async function open() {
            await page.click("#open-sprites");
            await page.waitForFunction(() => document.querySelector("#sprite-grid").width > 64);
            await grid.scrollIntoViewIfNeeded();
        }
        const pixel = (x, y) => page.locator("#sprite-preview").evaluate((canvas, [x, y]) =>
            Array.from(canvas.getContext("2d").getImageData(x, y, 1, 1).data), [x, y]);
        const clear = [0, 0, 0, 0], outline = [85, 51, 66, 255];
        await page.goto(manual + "#play/stack");
        await playing();
        assert.equal(await value(), original);
        await open();
        assert.match(await page.textContent("#sprite-choose option:checked"), /kitten/);
        assert.deepEqual(await pixel(0, 0), clear);
        await grid.focus();
        await grid.press("Space");
        assert.deepEqual(await pixel(0, 0), outline);
        await grid.press("Control+z");
        assert.deepEqual(await pixel(0, 0), clear);
        await grid.press("Control+Shift+z");
        assert.deepEqual(await pixel(0, 0), outline);
        await grid.press("ArrowRight");
        await grid.press("3");
        await grid.press("Enter");
        assert.deepEqual(await pixel(1, 0), [249, 117, 112, 255]);
        await grid.press("Delete");
        assert.deepEqual(await pixel(1, 0), clear);
        await page.keyboard.press("Escape");
        assert.equal(await value(), original);
        await playing();

        await open();
        const bounds = await grid.boundingBox();
        const pen = (x, y) => page.mouse.move(bounds.x + (x + 0.5) * bounds.width / 20,
            bounds.y + (y + 0.5) * bounds.height / 19);
        await pen(0, 0);
        await page.mouse.down();
        await pen(0, 18);
        await page.mouse.up();
        for (let y = 0; y < 19; y++) assert.deepEqual(await pixel(0, y), outline);
        await page.click("#sprite-undo");
        assert.deepEqual(await pixel(0, 18), clear);
        await page.click('[data-paint="fill"]');
        await page.click("#sprite-add");
        await page.fill("#sprite-hex", "4daabb");
        await page.press("#sprite-hex", "Enter");
        await page.click('[data-paint="fill"]');
        await pen(0, 0);
        await page.mouse.down();
        await page.mouse.up();
        assert.deepEqual(await pixel(1, 0), [77, 170, 187, 255]);
        await page.click("#sprite-flip");
        await page.click("#sprite-turn");
        await page.click("#sprite-undo");
        await page.click("#sprite-undo");
        await page.selectOption("#sprite-choose", "1");
        assert.match(await page.textContent("#sprite-choose option:checked"), /coffee/);
        const pending = page.waitForEvent("download");
        await page.click("#sprite-save");
        const saved = await pending;
        const png = fs.readFileSync(await saved.path());
        assert.equal(saved.suggestedFilename(), "coffee.png");
        assert.equal(png.readUInt32BE(16), 16);
        assert.equal(png.readUInt32BE(20), 10);
        await page.click("#sprite-run");
        await playing();
        assert.match(await value(), /"55500/);
        assert.match(await value(), /0x4ea49c, 0x4daabb/);
        assert.equal(await page.textContent("#reset span"), "Undo");
        await page.click("#reset");
        assert.equal(await value(), original);

        await page.selectOption("#lesson", "flutter");
        await playing();
        await open();
        const wings = [44, 34, 72, 255];
        assert.match(await page.textContent("#sprite-choose option:checked"), /2 poses of 13 × 9/);
        assert.deepEqual(await pixel(0, 0), wings);
        await page.selectOption("#sprite-rate", "2");
        await page.click("#sprite-play");
        await page.waitForSelector('#sprite-preview[data-pose="1"]');
        assert.equal(await page.inputValue("#sprite-pose"), "0", "playback leaves the edit pose in place");
        await page.click("#sprite-play");
        assert.deepEqual(await pixel(0, 0), wings);
        await page.click("#sprite-duplicate");
        assert.equal(await page.inputValue("#sprite-pose"), "1");
        assert.deepEqual(await pixel(0, 0), wings);
        await page.click("#sprite-undo");
        assert.equal(await page.inputValue("#sprite-pose"), "0");
        await page.selectOption("#sprite-pose", "1");
        assert.deepEqual(await pixel(0, 0), clear);
        await grid.press("2");
        await grid.press("Space");
        assert.deepEqual(await pixel(0, 0), [255, 206, 101, 255]);
        const download = page.waitForEvent("download");
        await page.click("#sprite-save");
        const image = fs.readFileSync(await (await download).path());
        assert.deepEqual([image.readUInt32BE(16), image.readUInt32BE(20)], [26, 9], "export the whole strip");
        await page.click("#sprite-run");
        await playing();
        assert.ok((await value()).includes('"011.......1102............"'));

        await page.setViewportSize({width: 320, height: 640});
        await page.selectOption("#lesson", "stars");
        await playing();
        await open();
        await page.selectOption("#sprite-choose", "new-16");
        await page.waitForFunction(() => document.querySelector("#sprite-grid").width > 64);
        const sizes = await page.locator("#sprite-panel").evaluate(panel =>
            [panel.scrollWidth, panel.clientWidth, document.documentElement.scrollWidth, innerWidth]);
        assert.ok(sizes[0] <= sizes[1] && sizes[2] <= sizes[3], sizes.join(","));
        await grid.tap({position: {x: 4, y: 4}});
        assert.deepEqual(await pixel(0, 0), [55, 41, 71, 255]);
        await page.click("#sprite-apply");
        assert.match(await value(), /fn tile\(\) -> result<art\.Sprite>/);
        assert.match(await value(), /"0\.{15}"/);
        assert.equal((await value()).match(/\.pixel_art\(/g).length, 1);
        assert.match(await page.textContent("#status"), /Edited/);
        await page.click("#run");
        await playing();
        await open();
        await page.selectOption("#sprite-choose", "new-8-2");
        await page.waitForFunction(() => document.querySelector("#sprite-grid").width > 64);
        await grid.tap({position: {x: 4, y: 4}});
        await page.click("#sprite-duplicate");
        await page.click("#sprite-flip");
        assert.deepEqual(await pixel(7, 0), [55, 41, 71, 255]);
        await page.selectOption("#sprite-pose", "0");
        assert.deepEqual(await pixel(7, 0), clear);
        assert.ok(await page.locator("#sprite-panel").evaluate(p => p.scrollWidth <= p.clientWidth));
        await page.click("#sprite-apply");
        assert.match(await value(), /fn tile_2\(\) -> result<list<art\.Sprite>>/);
        assert.ok((await value()).includes('"0..............0"'));
        const show = (await value()).replace('art.sketch("Star spiral", 256, 144, draw)',
            'let poses = tile_2()?; art.sketch("Animate", 256, 144, |page, e| { ' +
            'draw(page, e)?; art.stamp(page, art.animate(poses, e.elapsed, 6.0)?, 0.0, 0.0, 4) })');
        await page.fill("#editor", show);
        await page.click("#run");
        await playing();
        await open();
        await page.selectOption("#sprite-choose", "1");
        assert.equal(await page.locator("#sprite-pose option").count(), 2);
        await page.click("#sprite-play");
        await page.click("#sprite-cancel");
        assert.equal(await value(), show);
        await page.selectOption("#lesson", "hello");
        await page.waitForSelector("#open-sprites", {state: "hidden"});

        await page.goto(manual + "#play/guide-claws");
        await playing();
        await open();
        assert.match(await page.textContent("#sprite-choose option:checked"), /2 poses of 22 × 14/);
        assert.equal(await page.inputValue("#sprite-rate"), "6");
        assert.ok(await page.locator("#sprite-panel").evaluate(p => p.scrollWidth <= p.clientWidth));
        await grid.press("ArrowRight");
        await grid.press("ArrowDown");
        await grid.press("3");
        await grid.press("Space");
        assert.deepEqual(await pixel(1, 1), [255, 246, 206, 255]);
        await page.selectOption("#sprite-pose", "1");
        assert.deepEqual(await pixel(1, 1), clear);
        await page.click("#sprite-run");
        await playing();
        assert.ok((await value()).includes('"032010.000..000.010220.......000..000......."'));
        assert.deepEqual(errors, []);
        console.log(engine.name(), "offline sprite editing, animation, undo, fill, PNG, touch and generated code passed");
    } finally {
        await browser.close();
    }
}
(async () => { await test(chromium); await test(firefox); })().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
