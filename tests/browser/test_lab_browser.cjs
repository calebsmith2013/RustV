// SPDX-License-Identifier: GPL-3.0-only
// Optional Playwright checks using the private fixtures in test_lab.py.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const {pathToFileURL} = require("node:url");
const {chromium} = require("playwright");

async function inspect(page, name) {
    await page.fill("#search-box", name);
    const item = page.locator(".inspector:visible .lookup:visible").filter({hasText: name}).first();
    assert.equal(await item.textContent(), name);
    await item.focus();
    await page.keyboard.press("Enter");
    await page.waitForSelector("#function-tests[open]");
    assert.equal(await page.textContent("#function-name"), name);
}

async function saveRun(page, format) {
    const [download] = await Promise.all([
        page.waitForEvent("download"),
        page.click("#downloads [data-format='" + format + "']")
    ]);
    assert.match(download.suggestedFilename(), /^rustv-stage-[012]-run-\d+-\d+\.(html|json)$/);
    assert.ok(download.suggestedFilename().endsWith("." + format));
    const name = "download." + format;
    await download.saveAs(name);
    return fs.readFileSync(name, "utf8");
}

async function reviewCatalog(page) {
    await page.goto(pathToFileURL("catalog.html").href);
    assert.equal(await page.textContent("#mode"), "Test catalog");
    assert.match(await page.textContent("#snapshot .summary"), /No recorded run/);
    assert.equal(await page.locator("#copy-run").count(), 0);
    await page.click('#lab-nav [data-pane="safety"]');
    await page.selectOption("#index-status", "pending");
    const rows = page.locator("#index-items .index-row");
    assert.equal(await rows.count(), 4);
    await page.selectOption("#index-plan", "fixed");
    assert.equal(await rows.count(), 1);
    assert.match(await rows.textContent(), /test_postgres_transactions/);
    assert.equal(await page.textContent("#index-suites"), "1 matching suite");
    assert.ok(await page.isEnabled("#copy-matches"));
    assert.equal(await page.isVisible("#select-matches"), false);
    await rows.click();
    assert.equal(await page.getAttribute("tr.current", "data-name"), "stdlib.postgres");
    assert.match(await page.textContent(".inspector:visible li:focus code"), /test_postgres_transactions/);
}

async function reviewInputPlans(page) {
    await page.goto(pathToFileURL("safety-plans.html").href);
    assert.equal(await page.textContent("#mode"), "Saved report");
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async text => { window.copied = text; }}
    }));
    assert.ok(await page.isHidden("#case-review"));
    const release = page.locator("#release-evidence");
    await release.locator("summary").click();
    await release.getByRole("button", {name: "Review fixed examples"}).click();
    assert.equal(await page.textContent(".inspector li:focus code"), "test_postgres_transactions");
    assert.equal(await page.inputValue("#status"), "examples");
    await page.selectOption("#status", "all");
    await page.selectOption("#status", "examples");
    assert.equal(await page.textContent("#case-review output"), "1 fixed example");
    assert.ok(await page.isDisabled("#case-prev"));
    await page.click("#case-next");
    assert.equal(await page.textContent(".inspector li:focus code"), "test_postgres_transactions");
    await page.click("#case-copy");
    assert.equal(await page.evaluate(() => window.copied), "stdlib.postgres/test_postgres_transactions");
    await page.selectOption("#status", "properties");
    assert.ok(await page.isHidden("#case-review"));
    await page.selectOption("#status", "all");
    await page.click('#lab-nav [data-pane="safety"]');
    const rows = page.locator("#index-items .index-row");
    await page.selectOption("#index-plan", "fixed");
    assert.equal(await rows.count(), 1);
    assert.match(await rows.textContent(), /test_postgres_transactions.*Fixed example/);
    await page.selectOption("#index-plan", "generated");
    assert.equal(await rows.count(), 3);
    await page.selectOption("#index-trial", "unknown");
    assert.equal(await rows.count(), 2);
    await page.selectOption("#index-status", "failed");
    assert.match(await rows.textContent(), /test_postgres_row_bounds.*Generated inputs/);
    assert.equal(await rows.locator(".inputs").textContent(), "—");
    await page.selectOption("#index-status", "pending");
    assert.match(await rows.textContent(), /test_postgres_authentication.*Generated inputs/);
    await page.selectOption("#index-plan", "fixed");
    assert.equal(await rows.count(), 0);
    await page.click("#index-clear");
    assert.equal(await rows.count(), 4);
    assert.equal(await page.inputValue("#index-plan"), "all");
    await page.click('#lab-nav [data-pane="functions"]');
    assert.equal(await page.isVisible("#index-plan"), false);
}

async function reviewSafetyTrials(page) {
    await page.goto(pathToFileURL("safety-trials.html").href);
    const tab = key => page.click('#lab-nav [data-pane="' + key + '"]');
    const rows = page.locator("#index-items .index-row");
    const progress = page.locator(".area-progress");
    assert.equal(await progress.locator("button").count(), 2);
    assert.match(await progress.textContent(), /Verified this run/);
    const library = progress.locator("[data-area-link=stdlib]");
    assert.equal(await library.locator("progress").getAttribute("max"), "6");
    assert.equal(await library.locator("progress").getAttribute("value"), "1");
    // The live inventory has four digits. Exercise the full width at
    // both sides of the layout changes using the small offline fixture.
    const total = progress.locator("[data-area-link=all] b");
    const original = await total.innerHTML();
    await total.evaluate(node => { node.innerHTML = "3753<small> / 3753 functions</small>"; });
    for (const width of [1280, 1081, 780, 761, 760, 421, 320]) {
        await page.setViewportSize({width, height: 800});
        assert.ok(await progress.evaluate(panel => [panel, ...panel.querySelectorAll("button, b")]
            .every(node => node.scrollWidth <= node.clientWidth + 1)), width);
    }
    await total.evaluate((node, content) => { node.innerHTML = content; }, original);
    await page.setViewportSize({width: 1280, height: 800});
    await progress.locator("[data-area-link=all]").click();
    assert.equal(await page.inputValue("#index-group"), "review:all");
    assert.equal(await rows.count(), 6);
    await tab("suites");
    const checks = page.locator(".inspector:visible .suite-checks.partial");
    assert.match(await checks.locator("summary").textContent(), /1 of [0-9]+ verified/);
    await checks.locator("summary").focus();
    await page.keyboard.press("Enter");
    assert.ok(await checks.locator(".review-item").first().isVisible());
    assert.match(await checks.textContent(), /missing trial hit for postgres\.execute/);
    await checks.locator("summary").click();
    await library.click();
    assert.equal(await page.inputValue("#index-group"), "review:stdlib");
    assert.equal(await page.inputValue("#index-safety"), "unverified");
    assert.equal(await rows.count(), 5);
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    const counters = page.locator("#index-strip .index-tile strong");
    assert.equal(await counters.first().textContent(), "6");
    assert.equal(await counters.last().textContent(), "1");
    // The selected topic only counts cases that reviewed this function.
    // A passing call elsewhere cannot supply a trial hit in that category.
    await page.selectOption("#index-topic", "Security");
    assert.deepEqual(await counters.allTextContents(), ["6", "2", "2", "1"]);
    assert.equal(await rows.count(), 1); // still restricted to unverified functions
    assert.match(await rows.textContent(), /postgres\.execute/);
    assert.match(await rows.locator(".topic-counts").textContent(), /1 generated · 0 hit · 0 verified/);
    await page.selectOption("#index-safety", "all");
    for (const [state, count, name] of [
        ["all", 2, "connect"], ["verified", 1, "connect"], ["hit", 1, "connect"],
        ["gaps", 1, "execute"], ["unverified", 1, "execute"], ["missing", 4, "query"],
        ["examples", 0, ""], ["generated", 2, "execute"]
    ]) {
        await page.selectOption("#index-topic-state", state);
        assert.equal(await rows.count(), count);
        if (name) assert.ok((await page.textContent("#index-items")).includes("postgres." + name));
        if (!count) assert.ok(await page.isDisabled("#copy-matches"));
    }
    await page.selectOption("#index-topic-state", "verified");
    assert.match(await rows.locator(".topic-counts").textContent(), /2 generated · 2 hit · 2 verified/);
    await page.selectOption("#index-topic", "Input");
    assert.equal(await page.inputValue("#index-topic-state"), "all");
    assert.equal(await rows.count(), 2);
    assert.deepEqual(await counters.allTextContents(), ["6", "2", "2", "0"]);
    await page.selectOption("#index-topic-state", "missing");
    await page.fill("#call-search", "postgres.execute");
    assert.equal(await rows.count(), 1);
    assert.equal(await rows.locator(".topic-counts").textContent(), "No review tagged Input");
    await page.click("#index-clear");
    assert.equal(await page.inputValue("#index-topic"), "all");
    assert.ok(await page.isHidden("#index-topic-state"));
    assert.ok(await page.isHidden("#topic-note"));
    await page.selectOption("#index-group", "review:stdlib");
    await page.selectOption("#index-safety", "verified");
    assert.equal(await rows.count(), 1);
    assert.match(await rows.textContent(), /postgres\.connect/);
    await page.selectOption("#index-safety", "unverified");
    assert.equal(await rows.count(), 5);
    assert.equal(await counters.first().textContent(), "6");
    assert.equal(await counters.last().textContent(), "1");
    await page.selectOption("#index-safety", "fixed");
    assert.equal(await rows.count(), 0);
    await page.selectOption("#index-safety", "generated");
    assert.match(await page.textContent("#index-items"), /postgres\.execute/);
    await page.click("#index-clear");
    assert.equal(await page.inputValue("#index-group"), "all");
    await page.selectOption("#index-safety", "complete");
    assert.equal(await rows.count(), 1);
    assert.match(await rows.textContent(), /postgres\.connect/);
    await page.selectOption("#index-safety", "review");
    assert.equal(await rows.count(), 5);
    assert.equal(await page.textContent("#index-suites"), "1 matching suite");
    assert.ok(await page.isHidden("#select-matches"));
    await page.click("#copy-matches");
    assert.match(await page.evaluate(() => window.copied), /^python3 tools\/contracts\.py stdlib\.postgres --stage 2 --seed 42 /);
    await page.fill("#call-search", "nonexistent-name");
    assert.ok(await page.isDisabled("#copy-matches"));
    await page.fill("#call-search", "");
    await page.selectOption("#index-safety", "hits");
    assert.equal(await rows.count(), 1);
    assert.match(await rows.textContent(), /postgres\.connect/);
    assert.equal(await rows.locator(".index-trials").textContent(), "Trial hits · 2/2");
    await page.selectOption("#index-safety", "gaps");
    assert.equal(await rows.count(), 5);
    await page.selectOption("#index-execution", "trial");
    assert.equal(await rows.count(), 1);
    assert.match(await rows.textContent(), /postgres\.execute/);
    assert.equal(await rows.locator(".index-trials").textContent(), "Trial hits · 0/1");
    await rows.click();
    assert.match(await page.textContent("#function-profile"), /Hit only outside input trials/);
    await page.keyboard.press("Escape");
    await tab("safety");
    assert.ok(await page.isHidden("#index-topic"));
    assert.ok(await page.isHidden("#index-topic-state"));
    for (const [mode, key, note] of [
        ["full", "authentication", "Trial hits · 1/1"], ["partial", "session", "Trial hits · 1/2"],
        ["none", "row_bounds", "Trial hits · 0/2"], ["unknown", "transactions", "No trial data"]
    ]) {
        await page.selectOption("#index-trial", mode);
        assert.equal(await rows.count(), 1);
        assert.ok((await rows.textContent()).includes("test_postgres_" + key));
        assert.equal(await rows.locator(".index-trials").textContent(), note);
    }
    await page.click("#index-clear");
    assert.equal(await rows.count(), 4);
    for (const width of [1280, 900, 390, 320]) {
        await page.setViewportSize({width, height: 800});
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), width);
        assert.ok(await rows.evaluateAll(items => items.every(row => row.scrollWidth <= row.clientWidth + 1)), width);
    }
    await page.setViewportSize({width: 1280, height: 800});
}

// These fixtures intentionally have no compiler API tables. The contract
// index and exact check links must keep working in that partial checkout.
async function reviewIndex(page) {
    const tab = key => page.click('#lab-nav [data-pane="' + key + '"]');
    await tab("functions");
    await page.keyboard.press("/");
    assert.equal(await page.evaluate(() => document.activeElement.id), "call-search");
    assert.match(await page.textContent("#index-notice"), /API tables are incomplete/);
    for (const width of [1280, 840, 390, 320]) {
        await page.setViewportSize({width, height: 800});
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1), width);
    }
    await page.setViewportSize({width: 1280, height: 800});
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    await page.click("#copy-matches");
    const all = await page.evaluate(() => window.copied);
    const suites = all.split(" --stage ")[0].split(" ").slice(2);
    assert.ok(suites.includes("compiler.abi") && suites.includes("stdlib.text"), all);
    assert.equal(suites.length, new Set(suites).size);
    await page.click("#index-next");
    assert.match(await page.textContent("#index-page"), /^41–80/);
    await page.evaluate(() => { window.copied = ""; });
    await page.click("#copy-matches");
    assert.equal(await page.evaluate(() => window.copied), all);
    await page.click("#index-prev");
    await page.selectOption("#index-safety", "listed");
    await page.fill("#call-search", "postgres.connect");
    await page.locator("#index-items .index-row").filter({hasText: "postgres.connect"}).first().click();
    assert.equal(await page.textContent("#function-name"), "postgres.connect");
    await page.locator("#function-profile .check-link").first().click();
    assert.equal(await page.getAttribute("tr.current", "data-name"), "stdlib.postgres");
    assert.match(await page.textContent(".inspector:visible li:focus code"), /test_postgres_/);
    await tab("safety");
    await page.fill("#call-search", "test_postgres_authentication");
    assert.equal(await page.textContent("#result-total"), "1 entry");
    await page.click("#copy-matches");
    assert.match(await page.evaluate(() => window.copied), /^python3 tools\/contracts\.py stdlib\.postgres --/);
    await page.selectOption("#index-status", "passed");
    assert.ok(await page.isDisabled("#copy-matches"));
    assert.equal(await page.textContent("#result-total"), "0 entries");
    await page.click("#index-clear");
    assert.ok(await page.isVisible("#index-items .index-row"));
    await tab("suites");
}

const sampleHelper = "core/example.rv/<tag>";

async function test(browser) {
    // The archives are immutable. Only testLive talks to the runner.
    const checks = [testArchive, testCoverage, testPaths, testLive];
    await Promise.all(checks.map(async check => {
        const page = await browser.newPage();
        const errors = [];
        page.on("pageerror", error => errors.push(error.message));
        try {
            await check(page, errors, browser);
            assert.deepEqual(errors, []);
            console.log(check.name + " passed");
        } finally {
            await page.close();
        }
    }));
}

async function testArchive(page, errors) {
    await page.goto(pathToFileURL("file-edits.html").href);
    const edits = page.locator("#file-edits");
    await edits.locator(":scope > summary").click();
    assert.equal(await edits.locator("li").count(), 5);
    assert.equal(await edits.locator("new").count(), 0);
    assert.equal(await edits.locator(".no-match").count(), 2);
    const changed = edits.locator("li").filter({hasText: "compiler/reader.rv"});
    await changed.locator("summary").click();
    assert.deepEqual(await changed.locator("[data-suite]").allTextContents(), ["compiler.direct", "compiler.indirect"]);
    for (const width of [1280, 660, 390, 320]) {
        await page.setViewportSize({width, height: 720});
        assert.ok(await edits.evaluate(panel => [panel, ...panel.querySelectorAll("ul,li,details,code,.review-actions")]
            .every(node => node.scrollWidth <= node.clientWidth + 1)), width);
    }
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    await inspect(page, "compiler.read_token");
    const firstSamples = page.locator("#function-suites .first-input");
    assert.equal(await firstSamples.count(), 3);
    assert.equal(await firstSamples.locator("button").count(), 2); // Archived case stays visible.
    assert.equal(await firstSamples.first().locator("code").textContent(), "First input 18446744073709551615");
    for (const width of [1280, 390, 320]) {
        await page.setViewportSize({width, height: 680});
        assert.ok(await firstSamples.evaluateAll(rows => rows.every(row => row.scrollWidth <= row.clientWidth + 1)));
    }
    // The selected test belongs to a different suite from the one in
    // the inspector. Do not accidentally replay the active suite's input.
    await firstSamples.nth(1).locator("button").click();
    assert.equal(await page.evaluate(() => window.copied),
        "python3 tools/contracts.py compiler.indirect --stage 2 --seed 9 --timeout 950 --replay 0");
    await inspect(page, "compiler.read_token");
    await firstSamples.first().locator("button").click();
    assert.equal(await page.evaluate(() => window.copied),
        "python3 tools/contracts.py compiler.direct --stage 2 --seed 9 --timeout 950 --replay 18446744073709551615");
    await page.fill("#search-box", "");
    await page.check('tr[data-name="stdlib.untouched"] input');
    await page.fill("#search-box", "stdlib.bytes");
    await changed.locator(".select-related").click();
    await changed.locator(".select-related").click();
    assert.equal(await page.textContent("#start span"), "Run selected (3)");
    assert.ok(!await page.isChecked('tr[data-name="stdlib.bytes"] input'));
    await changed.locator(".copy-related").click();
    const directSuites = "python3 tools/contracts.py compiler.direct compiler.indirect";
    const options = " --stage 2 --seed 9 --timeout 950 --from-draw 5 --cases 7";
    assert.equal(await page.evaluate(() => window.copied), directSuites + options);
    await edits.locator(":scope > .review-actions .select-related").click();
    assert.equal(await page.textContent("#start span"), "Run selected (4)");
    assert.ok(await page.isChecked('tr[data-name="stdlib.untouched"] input'));
    await edits.locator(":scope > .review-actions .copy-related").click();
    assert.equal(await page.evaluate(() => window.copied), directSuites + " stdlib.bytes" + options);
    assert.deepEqual(errors, []);
    await page.setViewportSize({width: 1280, height: 800});
    await page.goto(pathToFileURL("catalog-edits.html").href);
    await page.click("#catalog-edits > summary");
    assert.equal(await page.locator("#catalog-edits li").count(), 1);
    assert.equal(await page.locator("#catalog-edits old").count(), 0);
    assert.match(await page.textContent("#catalog-edits"), /test_<old>&"/);
    for (const width of [1280, 640, 390, 320]) {
        await page.setViewportSize({width, height: 720});
        assert.ok(await page.evaluate(() => Array.from(document.querySelectorAll(
            "#catalog-edits, #catalog-edits li, #catalog-edits div, #catalog-edits code"
        )).every(node => node.scrollWidth <= node.clientWidth + 1)), width);
    }
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    await page.check('tr[data-name="stdlib.color"] input');
    await page.fill("#search-box", "stdlib.math");
    await page.click("#select-edits");
    await page.click("#select-edits");
    assert.equal(await page.textContent("#start span"), "Run selected (2)");
    assert.ok(await page.isChecked('tr[data-name="stdlib.bytes"] input'));
    assert.ok(await page.isChecked('tr[data-name="stdlib.color"] input'));
    assert.ok(!await page.isChecked('tr[data-name="stdlib.math"] input'));
    await page.click("#copy-edits");
    assert.equal(await page.evaluate(() => window.copied), "python3 tools/contracts.py stdlib.bytes " +
        "--stage 2 --seed 42 --timeout 960 --cases 3");
    await page.setViewportSize({width: 1280, height: 800});
    await page.goto(pathToFileURL("comparison.html").href);
    // One active panel, even with hundreds of suites in the export.
    // Switching away to an empty filter must not lose case details.
    assert.equal(await page.locator(".inspector").count(), 1);
    assert.equal(await page.getAttribute("tr.current .name", "aria-controls"), "detail");
    const current = await page.getAttribute("tr.current", "data-name");
    await page.evaluate(() => { window.firstPanel = document.querySelector("#detail .inspector"); });
    await page.fill("#search-box", "nothing_can_match_this");
    assert.equal(await page.locator(".inspector, tr .name[aria-expanded=true]").count(), 0);
    await page.fill("#search-box", current);
    assert.equal(await page.locator("tr .name[aria-expanded=true]").count(), 1);
    assert.ok(await page.evaluate(() => window.firstPanel === document.querySelector("#detail .inspector")));
    await page.fill("#search-box", "");
    assert.ok(!await page.isVisible("#refresh"));
    assert.equal(await page.locator("#baseline, #downloads").count(), 0);
    await page.click(".comparison > summary");
    assert.equal(await page.locator(".comparison .visit-case").count(), 3);
    assert.equal(await page.locator("new").count(), 0);
    for (const width of [1440, 840, 390, 320]) {
        await page.setViewportSize({width, height: 640});
        assert.ok(await page.evaluate(() => Array.from(document.querySelectorAll(
            ".comparison, .comparison summary, .case-group, .visit-case"
        )).every(node => node.scrollWidth <= node.clientWidth + 1)), width);
    }
    for (const [style, area, index] of [["worse", "stdlib", 2], ["better", "stdlib", 1], ["unchanged", "compiler", 0]]) {
        await page.fill("#search-box", "nothing_can_match_this");
        await page.selectOption("#status", "passed");
        await page.focus(".comparison ." + style + " .visit-case");
        await page.keyboard.press("Enter");
        assert.equal(await page.getAttribute("tr.current", "data-name"), area + ".example");
        assert.equal(await page.locator(".inspector:visible li:focus").count(), 1);
        assert.ok(await page.locator(".inspector:visible li").nth(index).evaluate(node =>
            node === document.activeElement && node.getBoundingClientRect().top < innerHeight));
        assert.equal(await page.inputValue("#status"), "all");
        assert.equal(await page.inputValue("#search-box"), "");
    }
    await page.goto(pathToFileURL("location-changes.html").href);
    await page.click(".comparison > summary");
    const change = page.locator(".location-change");
    assert.equal(await change.count(), 1);
    assert.match(await change.locator("[data-phase=baseline]").textContent(), /if false <mark>/);
    assert.match(await change.locator("[data-phase=current]").textContent(), /if true/);
    assert.equal(await change.locator("mark").count(), 0);
    for (const width of [1440, 760, 320]) {
        await page.setViewportSize({width, height: 720});
        assert.ok(await page.evaluate(() => Array.from(document.querySelectorAll(
            ".location-changes, .location-change, .location-sides, .location-change .chips"
        )).every(node => node.scrollWidth <= node.clientWidth + 1)), width);
    }
    await change.locator(".lookup").click();
    assert.equal(await page.textContent("#function-name"), "compiler.choose");
    assert.match(await page.textContent("#function-suites"), /Compiler/);
    await page.keyboard.press("Escape");
    await page.goto(pathToFileURL("batch-times.html").href);
    await page.click("#batch-times > summary");
    const times = page.locator("#batch-times .batch-time");
    assert.deepEqual(await times.locator("strong").allTextContents(), ["1m 01.005s", "0.008s", "0.000s"]);
    await times.first().locator("summary").click();
    assert.equal(await times.first().locator(".batch-suite").count(), 2);
    await times.last().locator("summary").click();
    assert.ok(await times.last().locator(".review-actions").isHidden());
    for (const width of [1440, 760, 320]) {
        await page.setViewportSize({width, height: 720});
        assert.ok(await page.evaluate(() => Array.from(document.querySelectorAll(
            "#batch-times, .batch-time, .batch-time summary, .batch-label, .batch-names, .batch-time .review-actions"
        )).every(node => node.scrollWidth <= node.clientWidth + 1)), width);
    }
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    await times.first().locator(".copy-related").click();
    assert.equal(await page.evaluate(() => window.copied), "python3 tools/contracts.py stdlib.bytes stdlib.regex " +
        "--stage 2 --seed 18446744073709551615 --timeout 960 --from-draw 1 --cases 3");
    await times.first().locator(".select-related").click();
    assert.equal(await page.locator("tbody tr input:checked").count(), 2);
    await page.selectOption("#status", "failed");
    await times.first().locator(".batch-suite").last().click();
    assert.equal(await page.getAttribute("tr.current", "data-name"), "stdlib.regex");
    assert.equal(await page.locator("tr.current .name:focus").count(), 1);
    assert.equal(await page.inputValue("#status"), "all");
    await page.setViewportSize({width: 1280, height: 800});
    await page.goto(pathToFileURL("difference-review/stage-0.html").href);
    await page.click(".stage-calls > summary");
    const differences = page.locator(".stage-calls");
    const pairs = differences.locator("article");
    const searchPairs = differences.locator("input");
    const copyPairs = differences.locator(".copy-calls");
    assert.equal(await differences.locator("output").textContent(), "53 of 53 differences");
    assert.equal(await pairs.count(), 50);
    const firstSuite = await pairs.first().locator(".visit-case").getAttribute("data-suite");
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    await copyPairs.click();
    const both = await page.evaluate(() => window.copied);
    const replays = pairs.first().locator(".stage-replay");
    assert.equal(await replays.count(), 2);
    assert.equal(await pairs.nth(1).locator(".stage-replay").count(), 0);
    for (const [i, input] of ["18446744073709551615", "0"].entries()) {
        const stage = i + 1;
        assert.equal(await replays.nth(i).getAttribute("aria-label"), `Copy replay of input ${input} on stage ${stage}`);
        await replays.nth(i).click();
        const command = await page.evaluate(() => window.copied);
        assert.equal(command, `python3 tools/contracts.py ${firstSuite} --stage ${stage} --seed 42` +
            ` --timeout ${stage * 300} --replay ${input}`);
    }
    await searchPairs.fill("18446744073709551615");
    assert.equal(await pairs.count(), 1);
    await searchPairs.fill("");
    for (const width of [1440, 760, 320]) {
        await page.setViewportSize({width, height: 720});
        assert.ok(await differences.evaluate(node => [node, ...node.querySelectorAll(
            ".source-filter, .source-heading, .case-group, article, .visit-case, .trial-origin"
        )].every(el => el.scrollWidth <= el.clientWidth + 1)), width);
    }
    await differences.locator("[aria-label='Next page']").click();
    assert.equal(await pairs.count(), 3);
    assert.equal(await pairs.first().locator("div code").textContent(), "driver.<end>'&");
    const link = pairs.first().locator(".visit-case");
    const secondSuite = await link.getAttribute("data-suite");
    assert.equal(both.split(" --stage")[0], "python3 tools/contracts.py " + [firstSuite, secondSuite].sort().join(" "));
    assert.match(both, / --stage 0 --seed 42 .* --cases 3$/);
    await searchPairs.fill("missing.helper");
    assert.equal(await differences.locator("output").textContent(), "No matching differences");
    assert.equal(await pairs.count(), 0);
    assert.ok(await copyPairs.isHidden());
    await searchPairs.fill(" DRIVER. ");
    assert.equal(await differences.locator("output").textContent(), "3 of 53 differences");
    assert.ok(await differences.locator(".path-pages").isHidden());
    await copyPairs.click();
    assert.equal((await page.evaluate(() => window.copied)).split(" --stage")[0],
        "python3 tools/contracts.py " + secondSuite);
    const selectedTest = await link.locator("code").textContent();
    await searchPairs.fill(selectedTest);
    assert.equal(await pairs.count(), 3);
    await differences.locator(".source-filter button").click();
    assert.equal(await pairs.count(), 50);
    await searchPairs.fill(secondSuite);
    await link.click();
    assert.equal(await page.getAttribute("tr.current", "data-name"), secondSuite);
    assert.equal(await page.locator(".inspector:visible li:focus").count(), 1);
    await page.setViewportSize({width: 1280, height: 800});
    await page.goto(pathToFileURL("trial-changes.html").href);
    await page.click(".comparison > summary");
    assert.equal(await page.locator(".case-diff").count(), 4);
    assert.equal(await page.locator(".comparison mark").count(), 0);
    assert.equal(await page.textContent("#change-count"), "1 runnable suite changed");
    assert.ok(await page.isHidden("#select-changed"));
    for (const width of [1440, 760, 320]) {
        await page.setViewportSize({width, height: 720});
        assert.ok(await page.evaluate(() => Array.from(document.querySelectorAll(
            ".comparison, .case-group, .case-diff, .compare-actions, .case-diff .chips, .case-diff code"
        )).every(node => node.scrollWidth <= node.clientWidth + 1)), width);
    }
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    await page.click("#copy-changed");
    assert.equal(await page.evaluate(() => window.copied), "python3 tools/contracts.py stdlib.bytes " +
        "--stage 2 --seed 18446744073709551615 --timeout 960 --from-draw 1 --cases 3");
    await page.locator(".case-diff [data-phase=current] .lookup").first().click();
    assert.equal(await page.textContent("#function-name"), "bytes.new");
    assert.match(await page.textContent("#function-summary"), /1 during input trials/);
    await page.keyboard.press("Escape");
    await page.locator(".case-diff [data-phase=baseline] .lookup").first().click();
    assert.equal(await page.textContent("#function-name"), "bytes.old<mark>'&");
    assert.ok(await page.isDisabled("#copy-related"));
    await page.keyboard.press("Escape");
    await page.locator(".case-diff .visit-case").first().click();
    assert.equal(await page.getAttribute("tr.current", "data-name"), "stdlib.bytes");
    assert.equal(await page.locator(".inspector:visible li:focus").count(), 1);
    await page.setViewportSize({width: 1280, height: 800});
    await reviewSafetyTrials(page);
    await reviewInputPlans(page);
    await reviewCatalog(page);
    await page.goto(pathToFileURL("legacy.html").href);
    await reviewIndex(page);
    await page.reload();
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    await page.click("#input-preview > summary");
    const samples = (await page.getAttribute("#input-preview", "data-draws")).split(",");
    assert.equal(await page.textContent("#preview-value"), samples[0]);
    assert.ok(await page.isDisabled("#prev-draw"));
    await page.click("#more-draw");
    assert.equal(await page.textContent("#preview-value"), samples[1]);
    await page.fill("#preview-draw", String(samples.length));
    assert.ok(await page.isDisabled("#copy-value"));
    assert.ok(await page.isDisabled("#copy-preview"));
    await page.fill("#preview-draw", String(samples.length - 1));
    assert.equal(await page.textContent("#preview-value"), samples.at(-1));
    assert.ok(await page.isDisabled("#more-draw"));
    assert.equal(await page.locator("#preview-edge option").count(), 23);
    await page.selectOption("#preview-edge", "18446744073709551615");
    assert.equal(await page.textContent("#preview-note"), "0xffffffffffffffff");
    await page.click("#copy-value");
    assert.equal(await page.evaluate(() => window.copied), "18446744073709551615");
    await page.fill("#search-box", "stdlib.bytes");
    await page.click("#copy-preview");
    const reproduce = await page.evaluate(() => window.copied);
    assert.match(reproduce, /^python3 tools\/contracts.py stdlib\.bytes /);
    assert.ok(reproduce.endsWith("--replay 18446744073709551615"), reproduce);
    assert.ok(!reproduce.includes("--from-draw"), reproduce);
    assert.equal(await page.isVisible("#load-value"), false);
    for (const width of [1440, 780, 390, 320]) {
        await page.setViewportSize({width, height: 740});
        assert.ok(await page.evaluate(() => Array.from(document.querySelectorAll(
            "#input-preview, .preview-grid, #preview-result, .preview-actions"
        )).every(node => node.scrollWidth <= node.clientWidth + 1)), width);
    }
    await page.fill("#search-box", "suite-that-does-not-exist");
    assert.equal(await page.isVisible("#copy-preview"), false);
    await page.click("#input-preview > summary");
    await inspect(page, "bytes.len");
    assert.equal(await page.textContent("#function-suites .recorded"), "Failed · Phase unknown");
    assert.match(await page.textContent("#function-summary"), /1 with unknown phase/);
    assert.equal(await page.isVisible("#select-related"), false);
    await page.keyboard.press("Escape");
}

async function testCoverage(page) {
    await page.setViewportSize({width: 320, height: 740});
    await page.goto(pathToFileURL("sampled.html").href);
    await inspect(page, "bytes.len");
    const bytes = page.locator("#function-suites section").filter({has: page.locator(".visit", {hasText: "stdlib.bytes"})});
    const finite = page.locator("#function-suites section").filter({has: page.locator(".visit", {hasText: "stdlib.finite"})});
    assert.equal(await bytes.locator("li").count(), 1);
    assert.equal(await bytes.locator(".trial").textContent(), "Failed · Input trials");
    assert.equal(await finite.locator(".unmeasured").textContent(), "Source only");
    assert.match(await finite.locator("li").textContent(), /test_finite_exception_pairs/);
    await page.click("#function-tests form button");
    await inspect(page, sampleHelper);
    assert.equal(await page.textContent("#function-suites .outside"), "Failed · Outside trials");
    assert.equal(await page.locator("tag").count(), 0);
    for (const width of [1440, 840, 390, 320]) {
        await page.setViewportSize({width, height: 640});
        assert.ok(await page.evaluate(() => Array.from(document.querySelectorAll(
            "#function-tests, #function-suites, #function-suites li, #function-tests footer"
        )).every(node => node.scrollWidth <= node.clientWidth + 1)), width);
    }
    await page.click("#function-suites .visit");
    assert.equal(await page.getAttribute("tr.current", "data-name"), "stdlib.bytes");
    await page.setViewportSize({width: 1280, height: 800});

    await page.goto(pathToFileURL("targets.html").href);
    await page.click("#source-coverage > summary");
    const targets = page.locator("#source-coverage .source-targets");
    assert.equal(await targets.count(), 3);
    assert.equal(await targets.filter({hasText: "bytes.len"}).getAttribute("aria-label"), "core/bytes.rv/len");
    for (const width of [1280, 390, 320]) {
        await page.setViewportSize({width, height: 640});
        assert.ok(await targets.evaluateAll(items => items.every(node =>
            node.scrollWidth <= node.clientWidth + 1)), width);
    }
    for (const [key, phase] of [["bytes.len", "trial"], [sampleHelper, "outside"],
                                ["io.write", null], ["core/bytes.rv/len", null]]) {
        await targets.getByRole("button", {name: key, exact: true}).click();
        assert.equal(await page.textContent("#function-name"), key);
        if (phase) assert.equal(await page.locator("#function-suites ." + phase).count(), 1);
        else {
            // A current suite can still have a source reference to io.write.
            assert.match(await page.textContent("#function-summary"), /No recorded test hits/);
            assert.equal(await page.locator("#function-suites .trial, #function-suites .outside, " +
                "#function-suites .recorded, #function-suites .first-replay").count(), 0);
        }
        await page.keyboard.press("Escape");
    }
    await page.setViewportSize({width: 1280, height: 800});

    await page.goto(pathToFileURL("source-pages.html").href);
    await page.click("#entry-coverage > summary");
    await page.fill("#entry-search", "  BYTES.CONCAT ");
    const namedMisses = page.locator("#entry-coverage .source-group:visible");
    assert.equal(await namedMisses.count(), 1);
    assert.match(await namedMisses.locator("h3").textContent(), /named by selected suites/);
    await namedMisses.locator(".lookup").click();
    assert.equal(await page.textContent("#function-name"), "bytes.concat");
    await page.keyboard.press("Escape");
    await page.fill("#entry-search", "kernel.example");
    assert.match(await namedMisses.locator("h3").textContent(), /outside the selection/);
    assert.equal(await namedMisses.locator(".lookup").textContent(), "kernel.example");
    assert.equal(await page.textContent("#entry-coverage .source-filter output"), "1 matching entry");
    assert.equal(await page.textContent("#source-coverage .source-filter output"), "");
    await page.click("#entry-clear");
    assert.ok(await page.locator("#entry-search:focus").count());
    assert.equal(await namedMisses.count(), 2);
    await page.click("#entry-coverage > summary");
    await page.click("#source-coverage > summary");
    const missing = page.locator(".source-group").filter({hasText: "No test reached these functions"});
    const ranges = missing.locator("select");
    const entries = missing.locator(".chips > *");
    assert.deepEqual(await ranges.locator("option").allTextContents(), ["1–50", "51–100", "101–103"]);
    assert.equal(await entries.count(), 50);
    assert.ok(await missing.getByRole("button", {name: "Previous page"}).isDisabled());
    await missing.getByRole("button", {name: "Next page"}).click();
    assert.equal(await entries.first().textContent(), "core/demo.rv/entry050");
    await ranges.selectOption({index: 2});
    assert.equal(await entries.count(), 3);
    assert.ok(await missing.getByRole("button", {name: "Next page"}).isDisabled());
    assert.equal(await entries.last().locator(".lookup").textContent(), "io.write");
    for (const width of [1280, 390, 320]) {
        await page.setViewportSize({width, height: 640});
        assert.ok(await page.evaluate(() => Array.from(document.querySelectorAll(
            "#source-coverage, .source-filter, .source-heading, .sources .chips"
        )).every(node => node.scrollWidth <= node.clientWidth + 1)), width);
    }
    await page.fill("#source-search", "  DEMO.rv/entry0  ");
    assert.equal(await missing.locator("h3 span").textContent(), "100 of 103");
    assert.equal(await entries.first().textContent(), "core/demo.rv/entry000");
    await page.fill("#source-search", "streams.rv");
    assert.equal(await entries.count(), 1);
    assert.ok(await ranges.isHidden());
    await page.fill("#source-search", "bytes.len");
    assert.ok(await missing.isHidden());
    const pair = page.locator(".source-group:visible .source-targets");
    assert.deepEqual(await pair.locator(".lookup").allTextContents(), ["bytes.len", "core/bytes.rv/len"]);
    await pair.getByRole("button", {name: "bytes.len"}).click();
    assert.equal(await page.textContent("#function-name"), "bytes.len");
    await page.keyboard.press("Escape");
    await page.fill("#source-search", "<not present>");
    assert.equal(await page.textContent("#source-coverage .source-filter output"), "No matching entries");
    assert.equal(await page.textContent("#entry-coverage .source-filter output"), "");
    assert.equal(await page.locator(".source-group:visible").count(), 0);
    await page.click("#source-clear");
    assert.equal(await page.inputValue("#source-search"), "");
    assert.ok(await page.locator("#source-search:focus").count());
    assert.equal(await entries.count(), 50);
    assert.equal(await missing.locator("h3 span").textContent(), "103");
    await page.setViewportSize({width: 1280, height: 800});

    await page.goto(pathToFileURL("case-gaps.html").href);
    await page.selectOption("#status", "gaps");
    assert.equal(await page.textContent("#suite-count"), "0");
    await page.fill("#search-box", "no-results-here");
    const checks = page.locator("#release-evidence");
    await checks.locator("summary").click();
    assert.match(await checks.innerText(), /No trial hit for postgres.connect/);
    assert.equal(await checks.getByRole("button", {name: "Review fixed examples"}).count(), 0);
    await checks.getByRole("button", {name: "Review missed calls"}).click();
    assert.equal(await page.inputValue("#search-box"), "");
    assert.equal(await page.inputValue("#status"), "case-gaps");
    assert.equal(await page.textContent(".inspector li:focus code"), "test_postgres_authentication");
    await page.selectOption("#status", "all");
    await page.selectOption("#status", "case-gaps");
    assert.equal(await page.textContent("#suite-count"), "1");
    assert.equal(await page.textContent("#case-review output"), "2 cases with missed calls");
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async text => { window.copied = text; }}
    }));
    await page.click("#case-next");
    const focused = page.locator(".inspector li:focus code").first();
    assert.equal(await focused.textContent(), "test_postgres_authentication");
    await page.click("#case-prev");
    assert.equal(await focused.textContent(), "test_postgres_session");
    assert.equal(await page.textContent("#case-review output"), "2 of 2 cases with missed calls");
    await page.click("#case-next");
    assert.equal(await focused.textContent(), "test_postgres_authentication");
    await page.click("#case-copy");
    assert.equal(await page.evaluate(() => window.copied),
        "stdlib.postgres/test_postgres_authentication\tpostgres.connect\n" +
        "stdlib.postgres/test_postgres_session\tpostgres.execute");
    await page.fill("#search-box", "no-results-here");
    assert.ok(await page.isHidden("#case-review"));
    await page.fill("#search-box", "");
    assert.equal(await page.textContent("#case-review output"), "2 cases with missed calls");
    const missed = page.locator(".inspector:visible .entries[open] .chips[data-phase=missed]");
    assert.deepEqual(await missed.locator(".lookup").allTextContents(), ["postgres.connect", "postgres.execute"]);
    for (const [n, phase, location] of [[0, "unmeasured", "Source only"], [1, "outside", "Outside trials"]]) {
        await missed.nth(n).locator(".lookup").click();
        assert.equal(await page.textContent("#function-suites ." + phase), location);
        assert.equal(await page.locator("#function-suites .trial").count(), 1);
        assert.equal(await page.locator("#function-suites li").count(), 2);
        await page.keyboard.press("Escape");
    }
    for (const width of [1280, 390, 320]) {
        await page.setViewportSize({width, height: 640});
        assert.ok(await page.locator("#case-review").evaluate(el => {
            const box = el.getBoundingClientRect();
            return el.scrollWidth <= el.clientWidth + 1 &&
                box.top >= document.querySelector("#toolbar").getBoundingClientRect().bottom &&
                box.bottom <= document.querySelector(".review").getBoundingClientRect().top;
        }), width);
        assert.ok(await missed.evaluateAll(nodes => nodes.every(node => {
            const block = node.closest(".entries");
            return block.scrollWidth <= block.clientWidth + 1;
        })), width);
    }
    await page.setViewportSize({width: 1280, height: 800});
    await page.selectOption("#status", "all");
    assert.equal(await missed.count(), 0);
    assert.ok(await page.isHidden("#case-review"));
    await page.goto(pathToFileURL("linked.html").href);
    await inspect(page, "bytes.len");
    // The bytes fixture names two sites. Other source suites can register
    // references independently of the selected report.
    const references = await page.locator("#function-suites .site-location").count();
    assert.ok(references >= 3);
    assert.ok((await page.textContent("#function-summary")).includes(
        references + " tests reference it · 1 matched during trials"));
    assert.equal(await bytes.locator(".unmeasured").textContent(), "Source only");
    assert.equal(await bytes.locator(".trial").textContent(), "Failed · Input trials");
    assert.equal(await finite.locator(".unmeasured").textContent(), "Source only");
    assert.deepEqual(await bytes.locator(".site-location").allTextContents(),
                     ["tests/contracts/stdlib/bytes.rv:18", "tests/contracts/stdlib/bytes.rv:56 · via helper<'&>"]);
    for (const width of [1280, 390, 320]) {
        await page.setViewportSize({width, height: 640});
        assert.ok(await page.evaluate(() => Array.from(document.querySelectorAll(
            "#function-tests, #function-suites, #function-suites li, .site-location"
        )).every(node => node.scrollWidth <= node.clientWidth + 1)), width);
    }
    await page.keyboard.press("Escape");
    await page.setViewportSize({width: 1280, height: 800});

    await page.goto(pathToFileURL("consecutive.html").href);
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    const maximum = "18446744073709551615";
    const penultimate = "18446744073709551614";
    await page.click("#input-preview > summary");
    assert.equal(await page.locator("#preview-edge").count(), 0);
    assert.equal(await page.textContent("#preview-value"), penultimate);
    assert.ok(await page.isDisabled("#prev-draw"));
    await page.click("#more-draw");
    assert.equal(await page.textContent("#preview-value"), maximum);
    assert.ok(await page.isDisabled("#more-draw"));
    await page.fill("#search-box", "compiler.literals");
    await page.click("#copy-preview");
    const single = await page.evaluate(() => window.copied);
    assert.match(single, /^python3 tools\/contracts.py compiler\.literals /);
    assert.ok(single.endsWith("--replay " + maximum) && !single.includes("--from-input"), single);
    await page.click("#copy-check");
    const range = await page.evaluate(() => window.copied);
    assert.ok(range.endsWith("--from-input " + penultimate + " --cases 2"), range);
    await page.fill("#preview-draw", "18446744073709551616");
    assert.ok(await page.isDisabled("#copy-preview"));
    assert.match(await page.textContent("#preview-note"), /Enter an input from/);

    await page.goto(pathToFileURL("requirements.html").href);
    await page.click(".requirements > summary");
    for (const width of [1280, 320]) {
        await page.setViewportSize({width, height: 720});
        assert.ok(await page.evaluate(() => {
            const bar = document.querySelector(".review-actions");
            return bar.scrollWidth <= bar.clientWidth + 1;
        }));
        await page.click("#review-compiler");
        assert.equal(await page.inputValue("#path-status"), "trial-gaps");
        assert.equal(await page.inputValue("#path-order"), "outcomes");
        assert.equal(await page.inputValue("#path-search"), "");
        assert.ok(await page.isVisible("#path-coverage .path-info details[open]"));
        assert.ok(await page.locator("#path-coverage .path-info summary:focus").count());
        await page.fill("#path-search", "absent");
        await page.click("#review-sources");
        assert.ok(await page.locator("#source-coverage > summary:focus").count());
        assert.equal(await page.inputValue("#source-search"), "");
        await page.click("#source-coverage .lookup");
        assert.equal(await page.textContent("#function-name"), "lantern.example");
        await page.keyboard.press("Escape");
        await page.fill("#source-search", "absent");
    }
    await page.setViewportSize({width: 1280, height: 800});
    await page.goto(pathToFileURL("paths.html").href);
    await page.click(".by-function > summary");
    await page.fill("#path-search", "unused");
    assert.equal(await page.textContent("#path-count"), "0 of 1");
    await page.fill("#path-search", "EXAMPLE.RV");
    await page.selectOption("#path-status", "complete");
    assert.equal(await page.locator(".path-row:visible").count(), 0);
    await page.selectOption("#path-status", "partial");
    assert.equal(await page.textContent("#path-count"), "1 of 1");
    await page.click(".path-row .lookup");
    assert.equal(await page.textContent("#function-name"), "compiler.choose");
    assert.match(await page.textContent("#function-suites .path-info"), /compiler\/example.rv:8/);
    await page.click("#function-suites .path-info summary");
    assert.equal(await page.textContent("#function-suites .outcomes code"), "9:17 if false");
    assert.ok(await page.isDisabled("#copy-related"));
    for (const width of [1440, 840, 390, 320]) {
        await page.setViewportSize({width, height: 640});
        assert.ok(await page.evaluate(() => Array.from(document.querySelectorAll(
            ".path-info, .path-row, .outcomes, #function-tests"
        )).every(node => node.scrollWidth <= node.clientWidth + 1)), width);
    }
    await page.keyboard.press("Escape");
    await page.setViewportSize({width: 1280, height: 800});
}

async function testPaths(page) {
    await page.setViewportSize({width: 1280, height: 800});
    await page.goto(pathToFileURL("ranking.html").href);
    await page.click(".by-function > summary");
    const visibleNames = () => page.locator(".path-row:visible").evaluateAll(rows => rows.map(r => r.dataset.key));
    const names = ["compiler.branch", "compiler.setup", "compiler.all"];
    assert.deepEqual(await visibleNames(), names);
    await page.click(".path-row[data-key='compiler.setup'] summary");
    await page.selectOption("#path-order", "lines");
    assert.deepEqual(await visibleNames(), [names[1], names[0], names[2]]);
    assert.equal(await page.locator(".path-row:first-child details[open]").count(), 1);
    await page.fill("#path-search", "compiler.all");
    await page.click("#path-coverage .review-trial-gaps");
    assert.equal(await page.inputValue("#path-search"), "");
    assert.equal(await page.inputValue("#path-order"), "outcomes");
    assert.equal(await page.inputValue("#path-status"), "trial-gaps");
    assert.equal(await page.locator(".path-row:first-child details[open]").count(), 1);
    assert.deepEqual(await visibleNames(), names.slice(0, 2));
    assert.equal(await page.textContent("#path-count"), "2 of 3");
    await page.selectOption("#path-order", "outcomes");
    assert.deepEqual(await visibleNames(), names.slice(0, 2));
    await page.fill("#path-search", "setup");
    assert.deepEqual(await visibleNames(), [names[1]]);
    await page.selectOption("#path-status", "trial-full");
    assert.equal(await page.textContent("#path-count"), "0 of 3");
    await page.fill("#path-search", "");
    assert.deepEqual(await visibleNames(), [names[2]]);
    await page.selectOption("#path-status", "all");
    await page.selectOption("#path-order", "name");
    assert.deepEqual(await visibleNames(), names.slice().sort());
    await page.selectOption("#path-order", "status");
    assert.deepEqual(await visibleNames(), names);
    for (const width of [320, 390, 1280]) {
      await page.setViewportSize({width, height: 720});
      assert.ok(await page.evaluate(() => {
        const bar = document.querySelector(".path-filters");
        return bar.scrollWidth <= bar.clientWidth + 1;
      }), width);
    }

    // Every page participates in searches. Reordering resets the range
    // but must leave expanded details intact when returning to a row.
    await page.goto(pathToFileURL("pages.html").href);
    await page.click(".by-function > summary");
    const previous = page.getByRole("button", {name: "Previous compiler page"});
    const next = page.getByRole("button", {name: "Next compiler page"});
    assert.equal(await page.textContent("#path-count"), "101 of 101");
    assert.equal((await visibleNames()).length, 50);
    assert.ok(await previous.isDisabled());
    await page.click(".path-row:first-child summary");
    await next.click();
    assert.equal((await visibleNames())[0], "compiler.fn049");
    await page.selectOption("#path-page", {index: 2});
    assert.deepEqual(await visibleNames(), ["compiler.fn099"]);
    assert.ok(await next.isDisabled());
    await previous.click();
    await page.selectOption("#path-order", "lines");
    assert.equal(await page.locator(".path-row:first-child details[open]").count(), 1);
    await page.fill("#path-search", "FN099");
    assert.deepEqual(await visibleNames(), ["compiler.fn099"]);
    assert.ok(await page.locator("#path-page").isHidden());
    await page.click(".path-row .lookup");
    assert.equal(await page.textContent("#function-name"), "compiler.fn099");
    await page.keyboard.press("Escape");
    await page.fill("#path-search", "");
    await page.selectOption("#path-status", "trial-full");
    assert.equal(await page.textContent("#path-count"), "100 of 101");
    assert.equal(await page.locator("#path-page option").count(), 2);
    assert.ok(await previous.isDisabled());
    // The only related hit in all 100 matches is on the second page.
    assert.ok(!((await visibleNames()).includes("compiler.fn099")));
    assert.equal(await page.textContent(".file-links"), "1 related suite for filtered functions");
    assert.ok(await page.isHidden(".clear-file"));
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    await page.click("#path-file-copy");
    assert.match(await page.evaluate(() => window.copied), /^python3 tools\/contracts\.py stdlib\.bytes --/);
    await page.click("#path-file-add");
    assert.equal(await page.textContent("#start span"), "Run selected (1)");
    await page.click("#deselect");
    await page.fill("#path-search", "fn001");
    assert.equal(await page.textContent(".file-links"), "No related suites available for filtered functions");
    assert.ok(await page.isHidden("#path-file-add"));
    assert.ok(await page.isHidden("#path-file-copy"));
    await page.fill("#path-search", "absent");
    assert.ok(await page.isHidden(".file-scope"));
    await page.fill("#path-search", "");
    assert.ok(await page.isVisible("#path-file-add"));
    await page.selectOption("#path-status", "trial-gaps");
    assert.deepEqual(await visibleNames(), ["compiler.branch"]);

    // A file selection is an exact path, independent of the previous
    // function filters. The nested path shares the same suffix.
    await page.click("#path-coverage .file-list > summary");
    assert.deepEqual(await page.locator(".visit-file code").allTextContents(),
                     ["compiler/example.rv", "compiler/<nested>/compiler/example.rv"]);
    await page.fill("#path-file-search", "absent");
    assert.ok(await page.isVisible(".file-empty"));
    assert.equal(await page.locator(".visit-file:visible").count(), 0);
    await page.fill("#path-file-search", "  EXAMPLE.RV ");
    assert.ok(await page.isHidden(".file-empty"));
    for (const width of [320, 1280]) {
      await page.setViewportSize({width, height: 720});
      assert.ok(await page.locator(".file-list").evaluate(el => el.scrollWidth <= el.clientWidth + 1));
    }
    await page.locator(".visit-file").first().click();
    assert.equal(await page.inputValue("#path-status"), "all");
    assert.equal(await page.textContent("#path-count"), "100 of 101");
    assert.equal(await page.textContent(".file-scope code"), "compiler/example.rv");
    assert.equal(await page.locator("#path-page option").count(), 2);
    assert.ok(await page.isHidden(".file-scope .review-actions"));
    const firstPage = await visibleNames();
    await next.click();
    const selectedFile = [...firstPage, ...await visibleNames()];
    assert.equal(new Set(selectedFile).size, 100);
    assert.ok(!selectedFile.includes("compiler.fn099"));
    await page.click(".clear-file");
    assert.equal(await page.textContent("#path-count"), "101 of 101");
    assert.ok(await previous.isDisabled());
    assert.ok(await page.isHidden(".file-scope"));

    await page.goto(pathToFileURL("winhttp-host.html").href);
    await page.click("#winhttp-coverage summary");
    const system = page.locator("#winhttp-coverage li").filter({ hasText: "winhttp.rv/" });
    assert.ok(await system.count() > 0);
    assert.equal(await system.locator("button").count(), 0);
    assert.match(await system.first().textContent(), /Win64 only/);
    await page.goto(pathToFileURL("trials.html").href);
    const release = page.locator("#release-evidence");
    assert.equal(await release.locator("li").count(), 7);
    assert.match(await release.locator("summary").textContent(), /Stage [012] · 2 of 7 passed/);
    await release.locator("summary").focus();
    await page.keyboard.press("Enter");
    assert.equal(await release.locator("li .badge.passed").count(), 2);
    assert.equal(await release.locator("li .badge.pending").count(), 5);
    assert.match(await release.innerText(), /Inputs per test/);
    assert.match(await release.innerText(), /--sdk-coverage/);
    const priorSize = page.viewportSize();
    for (const width of [390, 1366]) {
        await page.setViewportSize({width, height: 850});
        assert.ok(await release.evaluate(el => el.scrollWidth <= el.clientWidth + 1));
    }
    await page.setViewportSize(priorSize);
    await release.locator("summary").click();
    const kit = page.locator("#winhttp-coverage");
    assert.match(await kit.textContent(), /Win64 source kit · 2 inputs passed/);
    await kit.locator("summary").click();
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    await kit.locator(".win-command button").click();
    assert.equal(await page.evaluate(() => window.copied),
                 "python3 tools/contract_winhttp.py --stage 1 --mode win64 --seed 18446744073709551615 --cases 2 --from-input 18446744073709551614");
    await kit.locator("li button").first().click();
    assert.equal(await page.evaluate(() => window.copied),
                 "python3 tools/contract_winhttp.py --stage 1 --mode win64 --replay 18446744073709551615");
    await kit.locator("summary").click();
    const android = page.locator("#android-http-coverage");
    assert.match(await android.textContent(), /Android JNI source kit · 2 inputs passed · Linux host JVM/);
    await android.locator("summary").click();
    await android.locator(".win-command button").click();
    assert.equal(await page.evaluate(() => window.copied),
                 "python3 tools/contract_winhttp.py --stage 1 --mode jvm --seed 18446744073709551615 --cases 2 --from-input 18446744073709551614");
    await android.locator("li button").first().click();
    assert.equal(await page.evaluate(() => window.copied),
                 "python3 tools/contract_winhttp.py --stage 1 --mode jvm --replay 18446744073709551615");
    await android.locator("summary").click();
    await page.click("#source-coverage > summary");
    assert.ok(await page.isVisible(".trial-summary"));
    assert.match(await page.textContent(".trial-summary"), /exclude 1 native function/);
    assert.deepEqual(await page.locator(".trial-summary progress").evaluateAll(
        meters => meters.map(meter => [meter.value, meter.max])), [[1, 3], [0, 2], [0, 1]]);
    await page.click("#source-coverage > summary");
    await page.click(".by-function > summary");
    await page.selectOption("#path-status", "outside");
    assert.equal(await page.textContent("#path-count"), "1 of 1");
    await page.click(".path-row .lookup");
    await page.click("#function-suites .path-info summary");
    assert.deepEqual(await page.locator("#function-suites .outcomes code").allTextContents(),
                     ["9:17 if false", "9:17 if true"]);
    assert.match(await page.textContent("#function-suites .path-info"), /Lines reached only outside input trials 10/);
    await page.keyboard.press("Escape");

    await page.goto(pathToFileURL("sdk.html").href);
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    for (const section of await page.locator(".by-function > summary").all()) await section.click();
    await page.fill("#path-search", "absent");
    await page.fill("#sdk-path-search", "BYTES.RV");
    await page.selectOption("#sdk-path-status", "outside");
    assert.equal(await page.textContent("#path-count"), "0 of 1");
    assert.equal(await page.textContent("#sdk-path-count"), "1 of 1");
    await page.click(".path-row:visible .lookup");
    assert.equal(await page.textContent("#function-name"), "bytes.len");
    assert.match(await page.textContent("#function-suites .path-info"), /core\/bytes\.rv:8/);
    // The SDK fixture measures one function. Cross-check the file actions
    // against its suite list, including callers outside the bytes suite.
    const byteSuites = (await page.locator("#function-suites .visit").allTextContents()).sort();
    assert.ok(byteSuites.includes("stdlib.bytes") && byteSuites.includes("stdlib.finite"));
    await page.keyboard.press("Escape");
    await page.click(".copy:visible");
    assert.match(await page.evaluate(() => window.copied), / --sdk-coverage /);

    await page.click("#sdk-path-coverage .file-list > summary");
    await page.click("#sdk-path-coverage .visit-file");
    assert.equal(await page.textContent("#path-count"), "0 of 1");
    assert.equal(await page.inputValue("#sdk-path-search"), "");
    assert.equal(await page.textContent("#sdk-path-coverage .file-links"), byteSuites.length + " related suites");
    await page.fill("#sdk-path-search", "missing");
    assert.ok(await page.isHidden("#sdk-path-file-copy"));
    assert.ok(await page.isVisible("#sdk-path-coverage .clear-file"));
    assert.ok(await page.isHidden("#path-file-copy"));
    await page.fill("#sdk-path-search", "bytes.len");
    assert.equal(await page.textContent("#sdk-path-coverage .file-links"),
                 byteSuites.length + " related suites for filtered functions");
    await page.evaluate(() => { window.copied = ""; });
    await page.click("#sdk-path-file-copy");
    const fileCommand = await page.evaluate(() => window.copied);
    const selected = fileCommand.match(/^python3 tools\/contracts\.py (.+?) --/);
    assert.deepEqual(selected[1].split(" ").sort(), byteSuites);
    assert.match(fileCommand, / --sdk-coverage /);
    assert.ok(await page.isHidden("#deselect"));
    await page.click("#sdk-path-file-add");
    assert.equal(await page.textContent("#start span"), "Run selected (" + byteSuites.length + ")");
    assert.deepEqual(await page.locator("tr[data-name] input:checked").evaluateAll(boxes =>
        boxes.map(box => box.closest("tr").dataset.name).sort()), byteSuites);
    await page.click("#deselect");

    await page.goto(pathToFileURL("direct.html").href);
    for (const section of await page.locator(".by-function > summary").all()) await section.click();
    await page.fill("#direct-path-search", "length");
    await page.fill("#sdk-path-search", "missing");
    await page.selectOption("#direct-path-status", "outside");
    assert.equal(await page.textContent("#direct-path-count"), "1 of 1");
    assert.equal(await page.textContent("#sdk-path-count"), "0 of 1");
    await page.click(".by-function[data-area='Direct source'] .path-row .lookup");
    const totals = page.locator("#function-suites .path-counts");
    assert.equal(await totals.count(), 2);
    assert.match(await totals.nth(0).textContent(), /SDK.*2 lines and 0 outcomes in input trials/);
    assert.match(await totals.nth(1).textContent(), /Direct source.*1 line and 0 outcomes in input trials/);
    await page.keyboard.press("Escape");

    await page.goto(pathToFileURL("kernel.html").href);
    await page.click(".by-function[data-area='Kernel'] > summary");
    await page.click("#kernel-path-coverage .review-trial-gaps");
    assert.equal(await page.inputValue("#kernel-path-status"), "trial-gaps");
    assert.equal(await page.inputValue("#sdk-path-status"), "all");
    await page.fill("#kernel-path-search", "SDL/SRC");
    await page.selectOption("#kernel-path-status", "partial");
    assert.equal(await page.textContent("#kernel-path-count"), "1 of 2");
    assert.equal(await page.textContent("#sdk-path-count"), "1 of 1");
    await page.click(".by-function[data-area='Kernel'] .path-row:visible .lookup");
    assert.equal(await page.textContent("#function-name"), "kernel.mix");
    assert.match(await page.textContent("#function-suites .path-counts"), /Kernel.*2 lines and 1 outcome in input trials/);
    await page.keyboard.press("Escape");
    await page.fill("#kernel-path-search", "kernel.native.");
    assert.equal(await page.textContent("#kernel-path-count"), "1 of 2");
    await page.selectOption("#kernel-path-status", "outside");
    assert.equal(await page.textContent("#kernel-path-count"), "0 of 2");
}

async function testLive(page, errors, browser) {
    // The live runner has since renamed the suite. An old report may
    // still show its hits, but cannot select it or launch an empty plan.
    await page.goto(fs.readFileSync(0, "utf8"));
    await page.waitForSelector("#history");
    assert.equal(await page.inputValue("#baseline"), "1");
    assert.deepEqual(await page.locator("#baseline option").evaluateAll(items =>
        items.map(item => item.value)), ["", "1", "2"]);
    await page.click('#lab-nav [data-pane="functions"]');
    assert.match(await page.textContent("#index-notice"), /another source revision/);
    await page.selectOption("#index-execution", "trial");
    assert.equal(await page.textContent("#result-total"), "0 entries");
    await page.click('#lab-nav [data-pane="suites"]');
    for (const width of [1280, 840, 390, 320]) {
        await page.setViewportSize({width, height: 760});
        assert.ok(await page.evaluate(() => Array.from(document.querySelectorAll(".history, #downloads"))
            .every(label => label.scrollWidth <= label.clientWidth + 1)), width);
    }
    await page.setViewportSize({width: 1280, height: 800});

    // Complete the first response last. Switching off comparison must
    // also supersede an outstanding request without losing the report.
    let resume, reached;
    const blocked = new Promise(resolve => resume = resolve);
    const started = new Promise(resolve => reached = resolve);
    await page.route(/\/compare\?/, async route => {
        const response = await route.fetch();
        reached();
        await blocked;
        await route.fulfill({response});
    }, {times: 1});
    await page.selectOption("#baseline", "2");
    await started;
    assert.equal(await page.getAttribute("#baseline", "aria-busy"), "true");
    await page.selectOption("#baseline", "");
    const returned = page.waitForResponse(/\/compare\?/);
    resume();
    await (await returned).finished();
    await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
    assert.equal(await page.locator("#changes .comparison").count(), 0);
    assert.equal(await page.getAttribute("#baseline", "aria-busy"), null);
    await page.selectOption("#baseline", "2");
    await page.waitForSelector("#changes .comparison[open]");
    assert.match(await page.textContent("#changes"), /1 now passing/);
    assert.ok(await page.isHidden("#changes .compare-actions"));
    assert.equal(await page.inputValue("#history"), "0");
    const html = await saveRun(page, "html");
    assert.match(html, /1 now passing/);
    assert.doesNotMatch(html, /id='(history|baseline|downloads)'/);
    const savedPage = await browser.newPage();
    await savedPage.goto(pathToFileURL("download.html").href);
    await savedPage.click(".comparison > summary");
    assert.match(await savedPage.textContent("#changes"), /1 now passing/);
    assert.equal(await savedPage.locator("#downloads").count(), 0);
    await savedPage.close();

    // A new generation invalidates the old indexes. Keep the last
    // comparison visible and roll back the selector on rejection.
    await page.route(/\/compare\?/, route => route.fulfill({
        status: 409, contentType: "text/plain", body: "Run history changed."
    }), {times: 1});
    await page.selectOption("#baseline", "1");
    await page.locator('#baseline option[value="2"]:checked').waitFor({state: "attached"});
    assert.match(await page.textContent("#alert"), /Run history changed/);
    assert.match(await page.textContent("#changes"), /1 now passing/);
    // The last valid draw must survive a browser round trip as text.
    const last = "18446744073709551615";
    await page.evaluate(() => Object.defineProperty(navigator, "clipboard", {
        value: {writeText: async command => { window.copied = command; }}
    }));
    assert.equal(await page.locator("#next-draws").count(), 0);
    await page.click("#input-preview > summary");
    assert.equal(await page.locator("#preview-edge").count(), 0);
    assert.equal(await page.inputValue("#preview-draw"), last);
    assert.ok(await page.isDisabled("#prev-draw") && await page.isDisabled("#more-draw"));
    const exact = await page.textContent("#preview-value");
    await page.fill("#preview-draw", "18446744073709551614");
    assert.ok(await page.isDisabled("#load-value"));
    await page.fill("#preview-draw", last);
    assert.equal(await page.inputValue("#timeout"), "420");
    await page.click("#load-value");
    assert.equal(await page.inputValue("#input"), exact);
    assert.equal(await page.inputValue("#from-draw"), "");
    assert.equal(await page.inputValue("#trials"), "1");
    assert.equal(await page.inputValue("#timeout"), "3600");
    await page.fill("#input", "");
    await page.click("#configure");
    await page.click("#input-preview > summary");
    await page.click("#copy-check");
    const command = await page.evaluate(() => window.copied);
    assert.ok(command.includes("--from-draw " + last + " --cases 1"), command);
    assert.ok(!command.includes("--replay"), command);
    assert.ok(command.includes("--timeout 3600"), command);
    // This full report contains the old name. Only suites still in the
    // refreshed catalog belong in the command and the selection.
    await page.click("#catalog-edits > summary");
    await page.click("#copy-edits");
    const additions = await page.evaluate(() => window.copied);
    assert.ok(additions.includes(" stdlib.replacement "));
    assert.ok(!additions.includes(" stdlib.bytes ") && !additions.includes("--require-all"));
    await page.click('#lab-nav [data-pane="functions"]');
    await page.fill("#call-search", "bytes.len");
    await page.click("#copy-matches");
    const currentCalls = await page.evaluate(() => window.copied);
    assert.ok(currentCalls.includes(" stdlib.replacement ") && !currentCalls.includes(" stdlib.bytes "));
    assert.ok(currentCalls.includes("--from-draw " + last + " --cases 1"));
    await page.click("#select-matches");
    await page.click('#lab-nav [data-pane="suites"]');
    assert.ok(await page.isChecked('tr[data-name="stdlib.replacement"] input'));
    await page.click("#deselect");
    await page.click("#select-edits");
    assert.ok(await page.isChecked('tr[data-name="stdlib.replacement"] input'));
    // Loading a full check keeps the manual selection and does not submit it.
    await page.click("#load-run");
    assert.equal(await page.inputValue("#from-draw"), last);
    assert.equal(await page.inputValue("#trials"), "1");
    assert.equal(await page.inputValue("#input"), "");
    assert.ok(await page.isChecked('tr[data-name="stdlib.replacement"] input'));
    await page.click("#configure");
    assert.equal(await page.locator('tr[data-name="stdlib.bytes"] input').count(), 0);
    await page.click("#deselect");
    await page.click("#catalog-edits > summary");
    await page.click("#configure");
    assert.equal(await page.inputValue("#timeout"), "3600");
    for (const value of ["0", "3601", "1.25", ""]) {
        await page.fill("#timeout", value);
        await page.click("#verify");
        assert.match(await page.textContent("#alert"), /seconds per batch/);
    }
    await page.fill("#timeout", "1200");
    await page.fill("#from-draw", last);
    await page.fill("#trials", "2");
    await page.click("#verify");
    assert.match(await page.textContent("#alert"), /First and last draw/);
    await page.fill("#trials", "1");
    await page.fill("#input", "0");
    await page.click("#verify");
    assert.match(await page.textContent("#alert"), /Clear either/);
    await page.fill("#from-input", last);
    await page.fill("#input", "");
    await page.click("#verify");
    assert.match(await page.textContent("#alert"), /Use only one/);
    await page.fill("#from-draw", "");
    await page.fill("#trials", "2");
    await page.click("#verify");
    assert.match(await page.textContent("#alert"), /First and last input/);
    await page.uncheck("#measure");
    await page.check("#sdk-coverage");
    assert.equal(await page.isChecked("#measure"), true);
    await page.uncheck("#measure");
    assert.equal(await page.isChecked("#sdk-coverage"), false);
    await page.check("#measure");
    await page.click("#configure");
    await page.selectOption("#history", "2");
    await page.waitForSelector("#snapshot[data-version='old-version']", {state: "attached"});
    assert.equal(await page.inputValue("#baseline"), "");
    const data = JSON.parse(await saveRun(page, "json"));
    assert.equal(data.version, "old-version");
    // The archived selection can be copied but must never become Run all.
    assert.equal(await page.locator("#load-run").count(), 0);
    await page.click("#copy-run");
    assert.equal(await page.evaluate(() => window.copied),
        "python3 tools/contracts.py stdlib.bytes --stage 1 --seed 42 --timeout 180 --cases 64");
    assert.equal(Object.values(data.suites[0].results).find(item => !item.passed).trial, last);
    await page.selectOption("#baseline", "1");
    await page.waitForSelector("#changes .comparison[open]");
    assert.match(await page.textContent("#changes"), /1 now failing/);
    assert.ok((await page.textContent("#changes")).includes("Replay " + last));
    await page.click("#next-draws");
    assert.equal(await page.inputValue("#from-draw"), "64");
    assert.equal(await page.inputValue("#from-input"), "");
    assert.equal(await page.inputValue("#trials"), "64");
    assert.equal(await page.inputValue("#timeout"), "180");
    assert.equal(await page.inputValue("#seed"), "42");
    assert.equal(await page.inputValue("#input"), "");
    // The archived fixture predates library measurement.
    assert.equal(await page.isChecked("#measure"), false);
    await page.click("#configure");
    await inspect(page, sampleHelper);
    assert.ok(await page.isDisabled("#select-related"));
    assert.ok(await page.isDisabled("#copy-related"));
    assert.match(await page.textContent("#function-suites"), /Archived/);
    await page.keyboard.press("Escape");
    await inspect(page, "bytes.len");
    const related = await page.locator("#function-suites .visit").evaluateAll(buttons => {
        const live = new Set(Array.from(document.querySelectorAll("tr[data-name] input"),
            box => box.closest("tr").dataset.name));
        return buttons.map(button => button.textContent).filter(name => live.has(name)).sort();
    });
    assert.ok(related.includes("stdlib.replacement") && related.includes("stdlib.finite"));
    assert.equal(await page.textContent("#function-count"), related.length + " runnable suites");
    await page.click("#select-related");
    assert.equal(await page.textContent("#start span"), "Run selected (" + related.length + ")");
    assert.deepEqual(await page.locator("tr[data-name] input:checked").evaluateAll(boxes =>
        boxes.map(box => box.closest("tr").dataset.name).sort()), related);
    // Pin the selection used by the refresh test independently of the
    // number of other suites that use bytes.len in the current tree.
    await page.click("#deselect");
    await page.fill("#search-box", "stdlib.replacement");
    await page.check('tr[data-name="stdlib.replacement"] input');

    // Change discovery while an archived run and a non-default comparison
    // are open. Only one of the two selected suites remains available.
    assert.ok(await page.isVisible("#refresh"));
    await page.fill("#search-box", "stdlib.color");
    await page.check('tr[data-name="stdlib.color"] input');
    assert.equal(await page.textContent("#start span"), "Run selected (2)");
    const source = fs.readFileSync("catalog.json");
    const edited = JSON.parse(source);
    edited.suites.find(s => s.name === "stdlib.color").name = "stdlib.color_new";
    fs.writeFileSync("catalog.json", JSON.stringify(edited));
    fs.writeFileSync("hold-inventory", "");
    try {
        await page.click("#refresh");
        await page.waitForSelector('#refresh[aria-busy="true"]');
        assert.ok(await page.isDisabled("#start") && await page.isDisabled("#refresh"));
        assert.ok(!await page.isVisible("#progress"));
    } finally {
        fs.unlinkSync("hold-inventory");
    }
    await page.waitForSelector('tr[data-name="stdlib.color_new"]');
    await page.waitForSelector("#refresh:enabled");
    assert.equal(await page.inputValue("#history"), "2");
    assert.equal(await page.inputValue("#baseline"), "1");
    assert.ok((await page.textContent("#changes")).includes("Replay " + last));
    assert.equal(await page.inputValue("#search-box"), "stdlib.color");
    assert.ok(await page.isChecked('tr[data-name="stdlib.replacement"] input'));
    assert.ok(!await page.isChecked('tr[data-name="stdlib.color_new"] input'));
    assert.equal(await page.textContent("#start span"), "Run selected (1)");
    assert.match(await page.textContent("#alert"), /1 unavailable suite/);
    fs.writeFileSync("catalog.json", source);
    await page.click("#refresh");
    await page.waitForSelector('tr[data-name="stdlib.color"]');
    await page.waitForSelector("#refresh:enabled");
    assert.ok(!await page.isVisible("#alert"));
    assert.ok(!await page.isChecked('tr[data-name="stdlib.color"] input'));
    assert.equal(await page.inputValue("#history"), "2");
    assert.equal(await page.inputValue("#baseline"), "1");

    // Restore the archived suite and load its selection while it is
    // filtered out of the table. Editing controls never starts a run.
    const restored = JSON.parse(source);
    restored.suites.find(s => s.name === "stdlib.replacement").name = "stdlib.bytes";
    fs.writeFileSync("catalog.json", JSON.stringify(restored));
    try {
        await page.click("#refresh");
        await page.waitForSelector("#load-run:enabled");
        await page.check('tr[data-name="stdlib.color"] input');
        await page.click("#load-run");
        assert.equal(await page.inputValue("#stage"), "1");
        assert.equal(await page.inputValue("#from-draw"), "");
        assert.equal(await page.inputValue("#timeout"), "180");
        assert.equal(await page.inputValue("#trials"), "64");
        assert.equal(await page.inputValue("#seed"), "42");
        assert.equal(await page.isChecked("#measure"), false);
        assert.ok(await page.isChecked('tr[data-name="stdlib.bytes"] input'));
        assert.ok(!await page.isChecked('tr[data-name="stdlib.color"] input'));
        assert.equal(await page.textContent("#start span"), "Run selected (1)");
        await page.click("#configure");
        await page.click("#deselect");
    } finally {
        fs.writeFileSync("catalog.json", source);
    }
    await page.click("#refresh");
    await page.waitForSelector('tr[data-name="stdlib.replacement"] input', {state: "attached"});
    await page.waitForSelector("#refresh:enabled");
    await page.check('tr[data-name="stdlib.color"] input');
    await page.click("#configure");
    await page.selectOption("#stage", "all");
    await page.fill("#from-draw", "64");
    assert.ok(await page.isVisible("#stage-guide"));
    assert.equal(await page.textContent("#start span"), "Run 1 suite · 3 stages");
    // Record the plan without starting the full suite from the browser.
    await page.route("**/run", route => route.fulfill({status: 202, body: "Started"}));
    const submitted = page.waitForRequest(request => request.url().endsWith("/run"));
    await page.click("#verify");
    const across = (await submitted).postDataJSON();
    assert.deepEqual(across.suites, []);
    assert.equal(across.all_stages, true);
    assert.equal(across.stage, 0);
    assert.equal(across.require_all, true);
    assert.equal(across.from_draw, "64");
    assert.equal(across.trials, 64);
    assert.equal(across.seed, "42");
    await page.waitForSelector("#settings-panel", {state: "hidden"});
    await page.unroute("**/run");

    // Real single-suite progress is checked by test_lab.py. Exercise
    // the longer batch states without starting the entire catalog.
    const batch = ["stdlib.bytes", "stdlib.raster_tiff", "stdlib.very_long_name_for_a_mobile_view"];
    let progress = {running: true, batch, total: 10, completed: 6, failed: 1,
        elapsed: 1887, batch_seconds: 366, timeout: 1200};
    await page.route("**/state", async route => {
        const response = await route.fetch();
        await route.fulfill({response, json: {...await response.json(), ...progress}});
    });
    await page.waitForSelector("#batch-toggle");
    assert.equal(await page.textContent("#running"), "6 of 10 suites complete");
    assert.equal(await page.textContent("#elapsed"), "31m 27s elapsed");
    assert.equal(await page.textContent("#run-failed"), "1 failed");
    assert.equal(await page.textContent("#batch-time"), "6m 06s in batch · 1200s limit");
    assert.equal(await page.getAttribute("#completion", "value"), "6");
    await page.click("#batch-toggle");
    assert.deepEqual(await page.locator("#batch-list li").allTextContents(), batch);
    assert.equal(await page.getAttribute("#batch-toggle", "aria-expanded"), "true");
    const results = [
        {stage: 0, total: 24, passed: 24, gaps: false, failed: false},
        {stage: 1, total: 24, passed: 24, gaps: true, failed: false}
    ];
    progress = {...progress, active_stage: 2, stages: results};
    await page.waitForSelector("#stage-reviews");
    assert.equal(await page.textContent("#running"), "Stage 2 · 6 of 10 suites complete");
    assert.equal(await page.locator("#stage-reviews button:disabled").count(), 3);
    assert.deepEqual(await page.locator("#stage-reviews span").allTextContents(),
        ["24/24 passed", "24/24 · Coverage gaps", "Running"]);
    for (const width of [320, 760, 1440]) {
        await page.setViewportSize({width, height: 850});
        assert.ok(await page.locator("#stage-reviews").evaluate(el => el.scrollWidth <= el.clientWidth));
        assert.ok(await page.locator("#start").evaluate(el => el.scrollWidth <= el.clientWidth));
        assert.ok(await page.locator("#progress").evaluate(el => el.scrollWidth <= el.clientWidth));
    }
    progress = {...progress, completed: 9, batch: ["stdlib.plot"]};
    await page.waitForSelector("#batch-toggle", {state: "hidden"});
    assert.ok(await page.isHidden("#batch-list"));
    assert.match(await page.textContent("#batch-time"), /stdlib\.plot/);
    progress = {...progress, completed: 10, batch: []};
    // Use a locator so this wait also works with the dashboard's CSP.
    await page.locator("#batch-time").filter({hasText: /^Reviewing results$/}).waitFor();
    progress = {...progress, running: false, active_stage: null,
        stages: [...results, {stage: 2, total: 24, passed: 23, failed: true, gaps: false}]};
    await page.waitForSelector('#stage-reviews button[data-outcome="failed"]:enabled');
    assert.equal(await page.textContent('#stage-reviews [data-index="0"] span'), "23/24 · Failed");
    await page.click('#stage-reviews [data-index="1"]');
    await page.waitForSelector('#stage-reviews [data-index="1"][aria-pressed="true"]');
    assert.equal(await page.inputValue("#history"), "1");
    await page.click('#stage-reviews [data-index="2"]');
    await page.waitForSelector("#snapshot[data-version='old-version']", {state: "attached"});
    assert.equal(await page.inputValue("#history"), "2");
    if (page.unrouteAll) await page.unrouteAll({behavior: "wait"});
    else await page.unroute("**/state");
    assert.deepEqual(errors, []);
}

// Let Playwright close its own browser on timeout. Killing Node first
// can leave a detached Chromium process and its temporary profile alive.
async function runBrowser(browser, check, milliseconds) {
    let timer;
    try {
        const expired = new Promise((_, reject) => {
            timer = setTimeout(() => reject(new Error("Test Lab browser deadline exceeded")), milliseconds);
        });
        await Promise.race([check(browser), expired]);
    } finally {
        clearTimeout(timer);
        await browser.close();
    }
}

(async () => {
    const options = {executablePath: process.env.CHROMIUM_EXECUTABLE_PATH};
    const stalled = await chromium.launch(options);
    await assert.rejects(runBrowser(stalled, () => new Promise(() => {}), 1),
                         /Test Lab browser deadline exceeded/);
    assert.equal(stalled.isConnected(), false);
    const browser = await chromium.launch(options);
    await runBrowser(browser, test, 420_000);
    console.log("Live, archived and offline function coverage passed");
})().catch(error => {
    console.error(error);
    process.exitCode = 1;
});
