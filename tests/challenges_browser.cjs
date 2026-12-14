// SPDX-License-Identifier: GPL-3.0-only
// Solve a lesson offline, trace a missed call and run the downloadable tests.
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const os = require("node:os");
const fs = require("node:fs");
const {execFileSync} = require("node:child_process");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const root = path.resolve(__dirname, "..");
const compiler = path.resolve(process.argv[2] || path.join(root, "build"), process.platform === "win32" ? "rustv1.exe" : "rustv1");
const manual = pathToFileURL(path.resolve(process.env.RUSTV_DOCS || path.join(root, "build/site"), "index.html")).href;
const solution = fs.readFileSync(path.join(__dirname, "lesson_solutions.rv"), "utf8").match(/^fn fare\([^]*?^}/m)[0];

async function test(engine, width) {
    const browser = await engine.launch({headless: true});
    const work = fs.mkdtempSync(path.join(os.tmpdir(), "RustV fare "));
    try {
        const page = await browser.newPage({offline: true, hasTouch: true, viewport: {width, height: 850}});
        const errors = [];
        page.on("pageerror", error => errors.push(String(error)));
        page.on("request", req => { if (!/^(file:|blob:|data:)/.test(req.url())) errors.push(req.url()); });
        const grade = count => page.waitForFunction(n =>
            document.querySelector("#feedback")?.textContent.startsWith(n + " of 7 calls passed"), count);
        const layout = async () => {
            assert.ok(await page.evaluate(() => {
                const checks = document.querySelector("#lesson-checks");
                return document.body.scrollWidth <= innerWidth && checks.scrollWidth <= checks.clientWidth &&
                    [...checks.querySelectorAll("li")].every(el => el.scrollWidth <= el.clientWidth);
            }));
        };
        const screenshot = async label => {
            if (process.env.RUSTV_SCREENSHOTS) {
                await page.locator(".exercise").screenshot({path: path.join(process.env.RUSTV_SCREENSHOTS,
                    "lesson-" + label + "-" + width + ".png")});
            }
        };
        await page.goto(manual + "#play/fares");
        await grade(4);
        await layout();
        await screenshot("fare");
        const start = await page.inputValue("#editor");
        const answer = start.replace(/^fn fare\([^]*?^}/m, solution);
        assert.equal(await page.locator("[data-pass=false]").count(), 3);
        await page.tap("#lesson-checks summary");
        assert.match(await page.textContent("#lesson-checks details p"), /youngest/);
        await page.getByRole("button", {name: "Trace fare(65)"}).tap();
        await page.waitForSelector("#trace-state:visible");
        assert.match(await page.textContent("#trace-values"), /age[^]*65/);
        assert.equal(await page.textContent("#console"), "3\n");
        await page.fill("#editor", 'fn main() { print("0"); }');
        assert.equal(await page.locator("[data-pass]").count(), 0);
        await page.tap("#check-all");
        await grade(0);
        assert.match(await page.textContent(".case-result"), /Define a function named fare/);
        await page.fill("#editor", answer);
        await page.click("#run");
        await grade(7);
        assert.match(await page.textContent("#feedback"), /complete/);
        assert.match(await page.textContent("#lesson option:checked"), /✓/);
        const pending = page.waitForEvent("download");
        await page.tap("#check-download");
        const file = await pending;
        assert.equal(file.suggestedFilename(), "fares.zip");
        const archive = path.join(work, "fares.zip");
        await file.saveAs(archive);
        execFileSync("python3", ["-c", "import zipfile,sys; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])", archive, work]);
        assert.equal(fs.readFileSync(path.join(work, "main.rv"), "utf8"), answer);
        assert.equal(fs.readFileSync(path.join(work, "RustV.toml"), "utf8"), "[package]\nsources = []\n");
        assert.match(fs.readFileSync(path.join(work, "tests/fare.rv"), "utf8"), /test\.equal\(fare\(65\), 3\)/);
        assert.match(execFileSync(compiler, ["test", work], {encoding: "utf8", timeout: 120000}), /7 passed, 0 failed/);
        assert.equal(execFileSync(compiler, ["run", work], {encoding: "utf8", timeout: 120000}), "0\n");
        await page.click("#open-files");
        await page.setInputFiles("#project-zip", archive);
        await page.waitForFunction(() => document.querySelector("#source-tabs").textContent.includes("tests/fare.rv"));
        await page.tap("#run-tests");
        await page.waitForFunction(() => document.querySelector("#test-summary")?.textContent === "7 passed, 0 failed");
        assert.equal(await page.locator("#test-results li").count(), 7);
        await page.tap("#check-all");
        await grade(7);
        await page.locator("#source-tabs button", {hasText: "tests/fare.rv"}).tap();
        const edited = await page.inputValue("#editor") + "\nfn test_extra() -> bool { false }\n";
        await page.fill("#editor", edited);
        await page.tap("#run-tests");
        await page.waitForFunction(() => document.querySelector("#test-summary")?.textContent === "7 passed, 1 failed");
        await page.tap("#check-all");
        await grade(7);
        const again = page.waitForEvent("download");
        await page.tap("#check-download");
        await (await again).saveAs(archive);
        const contents = execFileSync("python3", ["-c",
            'import sys,zipfile; sys.stdout.buffer.write(zipfile.ZipFile(sys.argv[1]).read("tests/fare.rv"))',
            archive], {encoding: "utf8"});
        assert.equal(contents, edited);
        await page.tap("#open-files");
        await page.setInputFiles("#project-zip", archive);
        await page.waitForFunction(() => document.querySelector("#status").textContent === "Project opened");
        await page.tap("#run-tests");
        await page.waitForFunction(() => document.querySelector("#test-summary")?.textContent === "7 passed, 1 failed");
        assert.match(await page.textContent("#test-results"), /test_extra/);
        await page.selectOption("#lesson", "stamp-book");
        await page.waitForSelector("#lesson-checks [data-pass=false]");
        await layout();
        await screenshot("stamps");
        await page.reload();
        await page.waitForSelector("#lesson");
        assert.match(await page.textContent('#lesson option[value="fares"]'), /✓/);
        assert.deepEqual(errors, []);
        console.log(engine.name(), width, "offline grading, case trace, progress, test ZIP and native run passed");
    } finally {
        await browser.close();
        fs.rmSync(work, {recursive: true, force: true});
    }
}

(async () => { await test(chromium, 1280); await test(firefox, 365); })().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
