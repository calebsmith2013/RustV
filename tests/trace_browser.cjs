// SPDX-License-Identifier: GPL-3.0-only
// Check the offline UI and worker together, including the live game loop.
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const manual = process.env.RUSTV_DOCS || path.join(__dirname, "../build/site");
const root = pathToFileURL(path.join(manual, "index.html")).href;
const main = `fn main() {
    let mut apples = 4;
    apples += 1;
    let score = twice(apples);
    print(int_text(score));
}
`;
const helper = `fn twice(int n) -> int {
    let points = n + n;
    return points;
}
`;
const game = `use lantern;
fn main() -> result<unit> {
    let mut count = 0;
    return lantern.sketch("Counter", 160, 96, |page, input| {
        count += 1;
        lantern.clear(page, 0x2e6864);
        print(int_text(count));
        return ok(());
    });
}
`;
async function check(engine, width) {
    const browser = await engine.launch();
    const errors = [];
    const page = await browser.newPage({offline: true, viewport: {width, height: 850}});
    page.setDefaultTimeout(16000);
    page.on("pageerror", err => errors.push(err.message));
    const get = key => page.textContent("#trace-" + key);
    const select = key => page.click('[data-view="' + key + '"]');
    const press = key => page.click("#trace-" + key);
    const frame = () => page.locator("#picture").evaluate(c => Number(c.dataset.frame));
    const step = n => page.waitForFunction(n =>
        document.querySelector("#trace-count").textContent.startsWith("Step " + n + " of "), n);
    async function verifyLayout() {
        assert.ok(await page.evaluate(() => [document.documentElement, document.querySelector(".tabs"),
            document.querySelector("#trace")].every(e => e.scrollWidth <= e.clientWidth + 1)));
        if (process.env.RUSTV_SCREENSHOTS) {
            const name = "trace-" + engine.name() + "-" + width + ".png";
            const target = width < 700 ? ".result-panel" : ".workbench";
            await page.locator(target).screenshot({path: path.join(process.env.RUSTV_SCREENSHOTS, name)});
        }
    }
    try {
        await page.goto(root + "#play/hello");
        await page.waitForFunction(() => document.querySelector("#console")?.textContent.includes("Hello, RustV"));
        await page.fill("#editor", main);
        await page.click("#open-files");
        await page.fill("#source-name", "rules/score.rv");
        await page.click("#add-source button");
        await page.waitForFunction(() => document.querySelector("#source-label").textContent === "rules/score.rv");
        await page.fill("#editor", helper);
        await select("trace");
        await step(1);
        assert.equal(await get("line"), "main.rv · line 2");
        assert.equal(await page.isDisabled("#trace-out"), true);
        assert.equal(await get("code"), "let mut apples = 4;");
        await press("next");
        assert.match(await get("values"), /mut applesint4/);
        await press("next");
        await press("over");
        assert.equal(await get("line"), "main.rv · line 5");
        assert.match(await get("values"), /scoreint10/);
        await press("back");
        assert.equal(await get("line"), "rules/score.rv · line 1");
        assert.match(await get("values"), /returnint10/);
        assert.equal(await get("stack"), "main → twice");
        await press("back");
        await press("out");
        assert.equal(await get("line"), "main.rv · line 5");
        await press("back");
        await press("back");
        assert.equal(await page.inputValue("#editor"), helper);
        assert.match(await page.textContent("#position"), /Ln 3,/);
        assert.match(await get("values"), /pointsint10/);
        assert.ok(await page.locator(".editor-stack").evaluate(e => e.classList.contains("tracing")));
        await verifyLayout();
        await page.click("#source-tabs button:first-child");
        await page.locator("#editor").evaluate(editor => {
            const position = editor.value.indexOf("print");
            editor.setSelectionRange(position, position);
        });
        await press("cursor");
        assert.equal(await get("line"), "main.rv · line 5");
        await press("line");
        assert.equal(await page.evaluate(() => document.activeElement.id), "editor");
        await press("next");
        assert.equal(await page.textContent("#trace-log pre"), "10\n");
        await page.locator("#trace-range").press("Home");
        await step(1);
        await page.click("#trace-profile summary");
        assert.match(await page.textContent("#trace-budget"), /Program used/);
        await page.click("#trace-hits li:nth-child(4) button");
        await step(4);
        assert.equal(await page.textContent("#source-label"), "rules/score.rv");
        await select("console");
        assert.equal(await page.textContent("#console"), "10\n");
        assert.ok(await page.locator(".editor-stack").evaluate(e => !e.classList.contains("tracing")));
        await select("trace");
        await page.click("#source-tabs button:first-child");
        await page.fill("#editor", `fn main() {
    let mut sum = 0;
    for i in 0..2000 {
        sum += i;
    }
    print(int_text(sum));
}`);
        await press("start");
        await step(1);
        assert.match(await get("notice"), /Trace limit/);
        await page.focus("#editor");
        await page.locator("#editor").evaluate(editor => {
            const pos = editor.value.indexOf("sum +=");
            editor.setSelectionRange(pos, pos);
        });
        await page.click("#trace-capture summary");
        await page.waitForFunction(() => document.querySelector("#trace-target").textContent.includes("line 4"));
        await page.fill("#trace-visit", "2001");
        await press("record");
        await page.waitForFunction(() => document.querySelector("#trace-notice").textContent.includes("2000 visits"));
        assert.equal(await page.isVisible("#trace-state"), false);
        await page.fill("#trace-visit", "1999");
        await page.locator("#trace-visit").press("Enter");
        await step(1);
        assert.equal(await get("count"), "Step 1 of 4");
        assert.match(await get("notice"), /visit 1999 of 2000/);
        assert.match(await get("values"), /iint1998/);
        await press("next");
        assert.match(await get("values"), /iint1999/);
        assert.equal(await page.textContent("#console"), "1999000\n");
        assert.equal(await page.isVisible("#trace-visit"), false);
        await verifyLayout();
        await page.fill("#editor", 'fn main(){ let xs = [2]; print(int_text(xs[3])); }');
        assert.equal(await page.isVisible("#trace-state"), false);
        await press("start");
        await page.waitForFunction(() => document.querySelector("#trace-notice").textContent.includes("stopped"));
        assert.match(await get("values"), /xslist\[2\]/);
        await page.fill("#editor", "fn main( {");
        await press("start");
        await page.waitForSelector("#console .jump");
        assert.equal(await page.isVisible("#trace"), false);
        await page.fill("#editor", game);
        await page.click("#run");
        await page.waitForFunction(() => Number(document.querySelector("#picture")?.dataset.frame) >= 1);
        await select("trace");
        await step(1);
        const paused = await frame();
        assert.ok(paused >= 2);
        assert.equal(await get("notice"), "Paused at frame " + paused + ".");
        assert.equal(await page.isVisible("#trace-capture"), false);
        assert.match(await get("stack"), /callback/);
        await press("frame");
        await page.waitForFunction(n => Number(document.querySelector("#picture").dataset.frame) === n, paused + 1);
        assert.match(await get("values"), new RegExp("mut countint" + (paused + 1)));
        await select("canvas");
        assert.equal(await page.getAttribute("#game-pause", "aria-label"), "Resume");
        assert.ok(await page.locator(".tabs").evaluate(e => e.scrollWidth <= e.clientWidth + 1));
        await page.click("#game-step");
        await page.waitForFunction(n => Number(document.querySelector("#picture").dataset.frame) === n, paused + 2);
        await select("trace");
        await step(1);
        assert.equal(await frame(), paused + 3);
        await press("start");
        await page.waitForFunction(() => document.querySelector("#trace-notice").textContent === "Paused at frame 0.");
        assert.equal(await frame(), 0);
        await page.click("#run");
        assert.equal(await page.isVisible("#trace-frame"), false);
        assert.deepEqual(errors, []);
        console.log(engine.name(), width, "step out, late trace, line navigation, errors, reset and live frame steps passed");
    } catch (error) {
        console.error(errors, await page.evaluate(() => ["status","trace-count","trace-notice","trace-line",
            "trace-values","console"].map(id => document.getElementById(id)?.textContent.slice(0, 250))));
        throw error;
    } finally {
        await browser.close();
    }
}

(async () => { await check(chromium, 1280); await check(firefox, 365); })()
    .catch(error => { console.error(error); process.exitCode = 1; });
