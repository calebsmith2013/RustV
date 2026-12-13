// After tools/build_lantern_gallery.py, open the actual archive offline.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {execFileSync} = require("node:child_process");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");

const root = path.resolve(__dirname, "..");
const playground = process.argv.includes("--playground");
const archive = playground ? "RustV-Lantern-starters.zip" : "RustV-Lantern-games.zip";
const games = JSON.parse(fs.readFileSync(path.join(root, "docs/tutorials/lessons.json")))
    .filter(lesson => lesson.gallery).sort((a, b) => a.gallery.rank - b.gallery.rank);

async function run(folder, engine, width) {
    const browser = await engine.launch({headless: true});
    try {
        const page = await browser.newPage({offline: true, viewport: {width, height: 800}});
        const errors = [];
        page.on("request", r => {
            if (!/^(file:|blob:|data:)/.test(r.url())) errors.push(r.url());
        });
        page.on("pageerror", e => errors.push(e.message));
        const index = pathToFileURL(path.join(folder, "index.html")).href;
        await page.goto(index);
        await require("./gallery_filters.cjs")(page);
        for (const lesson of games) {
            await page.goto(index);
            const name = lesson.id;
            const cards = page.locator(".gallery-card");
            assert.deepEqual(await cards.evaluateAll(links => links.map(a => a.dataset.game)), games.map(g => g.id));
            await page.locator('[data-game="' + name + '"] img').evaluate(img => img.decode());
            assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
            const original = path.join(root, lesson.path);
            assert.deepEqual(fs.readFileSync(path.join(folder, "source", name + ".rv")), fs.readFileSync(original));
            const generator = lesson.gallery.generator;
            if (generator) {
                assert.deepEqual(fs.readFileSync(path.join(folder, "source/generators", generator)),
                    fs.readFileSync(path.join(root, "examples/lantern", generator)));
            }
            for (const asset of lesson.assets || []) {
                assert.deepEqual(fs.readFileSync(path.join(folder, "source", asset)),
                    fs.readFileSync(path.join(path.dirname(original), asset)));
            }
            await page.click('[data-game="' + name + '"]');
            await page.waitForFunction(() => Number(document.querySelector("#picture")?.dataset.frame) >= 1);
            assert.equal(await page.textContent("#status"), "Playing");
            assert.equal(await page.isVisible("#source"), playground);
            if (playground) {
                const download = page.waitForEvent("download");
                await page.click("#source");
                const saved = await (await download).path();
                if (lesson.assets) {
                    const check = path.join(folder, "project-" + name);
                    execFileSync("python3", ["-m", "zipfile", "-e", saved, check]);
                    assert.deepEqual(fs.readFileSync(path.join(check, "main.rv")), fs.readFileSync(original));
                    for (const asset of lesson.assets) {
                        assert.deepEqual(fs.readFileSync(path.join(check, asset)),
                            fs.readFileSync(path.join(path.dirname(original), asset)));
                    }
                } else {
                    assert.deepEqual(fs.readFileSync(saved), fs.readFileSync(original));
                }
            }
            assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
            if (lesson.replay) {
                assert.deepEqual(fs.readFileSync(path.join(folder, "source", name + ".json")),
                    fs.readFileSync(path.join(root, lesson.replay)));
                await page.click("#open-replays");
                assert.ok(await page.isVisible("#replay-demo"));
            }
        }
        assert.deepEqual(errors, []);
        console.log(engine.name(), "opened all", games.length, "games from the archive offline at", width, "px");
    } finally { await browser.close(); }
}

(async () => {
    const folder = fs.mkdtempSync(path.join(os.tmpdir(), "Lantern gallery "));
    try {
        execFileSync("python3", ["-m", "zipfile", "-e", path.join(root, "build", archive), folder]);
        const notes = fs.readFileSync(path.join(folder, "README.txt"), "utf8");
        assert.equal(/^LanternEngine [a-f0-9]{40}$/m.test(notes), !playground);
        if (!playground) {
            assert.equal(notes.includes("SPDX-License-Identifier: GPL-3.0-only"),
                         !notes.includes("Local development build."));
        }
        await run(folder, chromium, 1280);
        await run(folder, firefox, 365);
    } finally { fs.rmSync(folder, {recursive: true, force: true}); }
})().catch(error => { console.error(error); process.exitCode = 1; });
