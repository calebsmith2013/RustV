// Optional checks for reading, printing and deep links in a built manual.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs/promises");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const root = pathToFileURL(path.resolve(__dirname, "../build/site") + path.sep).href;

async function fits(page) {
    // With scripts disabled, timers and document.fonts.ready callbacks in the
    // page can stall despite the fonts loading. Poll from the test process.
    await page.waitForLoadState("load");
    const deadline = Date.now() + 30000;
    while (!await page.evaluate(() => document.fonts.status === "loaded")) {
        assert.ok(Date.now() < deadline, "Fonts did not load on " + page.url());
        await page.waitForTimeout(50);
    }
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), page.url());
}

async function read(browser) {
    const page = await browser.newPage({javaScriptEnabled: false, viewport: {width: 340, height: 730}});
    const requests = [];
    page.on("request", r => requests.push(r.url()));
    await page.goto(root + "index.html");
    await page.click("#fallback a");
    await page.waitForURL("**/read/index.html");
    await fits(page);
    await page.click('a[href="gallery.html"]');
    await fits(page);
    await require("./gallery_filters.cjs")(page);
    await page.click('.read-gallery a[href="lessons/sunskip.html"]');
    await fits(page);
    assert.ok(await page.locator(".read-scene").evaluate(img => img.naturalWidth > 0));
    const [replay] = await Promise.all([
        page.waitForEvent("download"), page.click('a[download="sunskip.json"]')
    ]);
    assert.equal(replay.suggestedFilename(), "sunskip.json");
    assert.deepEqual(await fs.readFile(await replay.path()),
        await fs.readFile(path.resolve(__dirname, "../examples/lantern/sunskip.json")));
    await page.click('header a[href="../index.html"] >> nth=0');
    await page.click('a[href="collections.html"]');
    await fits(page);
    assert.equal(await page.locator('.read-run a[download]').count(), 3);
    await page.click(".chapter-menu summary");
    await page.click('a[href="#count-valid-reports"]');
    assert.ok(await page.locator("#count-valid-reports").evaluate(n => {
        const top = n.getBoundingClientRect().top;
        return top >= 0 && top < innerHeight;
    }));
    await page.click('a[href="lessons/station-report.html"] >> nth=0');
    assert.match(await page.textContent("main"), /lake 1\npine 2\nhill missing/);
    await fits(page);
    await page.goto(root + "read/sequences.html");
    await fits(page);
    assert.ok(await page.locator(".table-scroll").first().evaluate(table =>
        table.scrollWidth <= table.clientWidth + 1));
    await page.click('header a[href$="reference.html"]');
    await page.waitForURL("**/read/reference.html");
    await fits(page);
    assert.match(await page.locator('[id="seq.fold"]').textContent(), /fn\(A, T\) -> A/);
    assert.equal(await page.locator('[id="archive.create"] a[href="api-types.html#archivewriter"]').count(), 1);
    await page.click('[id="archive.create"] a[href^="module-archive.html"]');
    await page.waitForURL("**/module-archive.html#archive.create");
    assert.equal(await page.locator('a[href="api.html#verify-a-compressed-archive"]').count(), 1);
    await fits(page);
    await page.click('pre .code-ref[href="module-archive.html#archive.file"]');
    await page.waitForURL("**/module-archive.html#archive.file");
    assert.equal(await page.getAttribute('.read-run a[href^="api.html"] >> nth=0', 'href'),
        "api.html#build-a-native-program");
    await page.click('[id="archive.create"] a[href="api-types.html#archivewriter"]');
    await page.waitForURL("**/api-types.html#archivewriter");
    await fits(page);
    assert.match(await page.textContent("#archivewriter + p"), /archive.finish/);
    await page.click("#uses-archivewriter summary");
    assert.equal(await page.locator("#uses-archivewriter a").count(), 5);
    assert.equal(await page.locator("#uses-archivewriter dt:first-child + dd a").count(), 2);
    await page.click('#uses-archivewriter a[href="module-archive.html#archive.finish"]');
    await page.waitForURL("**/module-archive.html#archive.finish");
    await page.click('header a[href$="reference.html"]');
    await page.click('[id="seq.fold"] a[href^="module-seq.html"]');
    await page.waitForURL("**/module-seq.html#seq.fold");
    await fits(page);
    await page.click('[id="seq.fold"] + dd a[href^="#topic-"]');
    assert.match(await page.locator(":target").textContent(), /total/);
    assert.match(await page.locator(":target ~ pre").first().textContent(), /seq\.fold\(/);
    await page.click(".chapter-menu summary");
    await page.click('.chapter-menu a[href="#topic-separate-a-header-from-the-data"]');
    assert.match(await page.locator(":target").textContent(), /header/);
    await page.goto(root + "read/embedded.html#share-an-ordered-map-with-rust");
    await fits(page);
    const hosts = page.locator('pre[aria-label="Rust"]');
    assert.equal(await hosts.filter({hasText: "rv_with_price("}).count(), 1);
    assert.equal(await hosts.locator(".code-ref").count(), 0);
    assert.equal(await page.locator('pre[aria-label="RustV"]').filter({hasText: "fn with_price("}).count(), 1);
    assert.ok(requests.every(url => url.startsWith(root) && !url.endsWith(".js")), requests);
    await page.goto(root + "read/standard.html");
    assert.ok(await page.locator('pre code[tabindex="0"] .tok-keyword').count() > 0);
    for (const program of ["bearing", "players", "sequence-fold"])
        assert.equal(await page.locator('.read-run a[download][href="programs/guide-' + program + '.rv"]').count(), 1);
    for (const module of ["archive", "hash", "option", "result"])
        assert.equal(await page.locator('td:first-child a[href="module-' + module + '.html"]').count(), 1);
    await page.emulateMedia({media: "print"});
    assert.equal(await page.locator(".mast").isVisible(), false);
    assert.ok(await page.locator("pre code,.table-scroll").evaluateAll(nodes =>
        nodes.length > 0 && nodes.every(node => getComputedStyle(node).maxHeight === "none" &&
            node.scrollHeight <= node.clientHeight + 1 && node.scrollWidth <= node.clientWidth + 1)));
    await page.close();
}

async function discover(browser) {
    const page = await browser.newPage({viewport: {width: 320, height: 780}});
    const url = root + "index.html";
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    const runtimes = () => page.evaluate(() => Array.from(document.scripts, script =>
        script.src.split("/").at(-1)).filter(name => /^(compiler|worker|player)\.js$/.test(name)).sort());
    await page.goto(url + "#api");
    await fits(page);
    await page.click("#search-open");
    await page.fill("#query", "geo.Bounds()");
    assert.equal(await page.getAttribute("#results .selected", "href"), "#api/geo.Bounds");
    await page.fill("#query", "archive.Writer finish");
    assert.equal(await page.getAttribute("#results .selected", "href"), "#api/archive.finish");
    await page.fill("#query", "returns:arch");
    await page.keyboard.press("Enter");
    assert.equal(await page.inputValue("#query"), "returns:archive.Writer");
    assert.equal(await page.locator("#results a").count(), 2);
    await page.fill("#query", "archive.cretae");
    assert.equal(await page.textContent("#no-results button"), "archive.create");
    assert.equal(await page.inputValue("#query"), "archive.cretae");
    await page.click("#no-results button");
    assert.equal(await page.getAttribute("#results .selected", "href"), "#api/archive.create");
    await page.fill("#query", "Build a stop report");
    const report = '#results a[href="#guide/sequences/build-a-stop-report"]';
    assert.equal(await page.locator(report).count(), 1);
    for (const name of ["Guides", "Examples", "All"]) {
        await page.click('[data-scope="' + name + '"]');
        assert.equal(await page.locator(report).count(), 1);
    }
    await page.fill("#query", "tar");
    assert.equal(await page.getAttribute("#results .selected", "href"), "#api/archive");
    await page.click('[data-scope="API"]');
    assert.equal(await page.getAttribute("#results .selected", "href"), "#api/archive.create");
    await page.fill("#query", "text");
    await page.click("#search-next");
    assert.equal(await page.getAttribute("#query", "aria-activedescendant"), "result-20");
    await page.keyboard.press("ArrowUp");
    assert.equal(await page.getAttribute("#query", "aria-activedescendant"), "result-19");
    await page.keyboard.press("ArrowDown");
    await page.click("#search-previous");
    assert.equal(await page.getAttribute("#query", "aria-activedescendant"), "result-0");
    await page.fill("#query", "returns:archive.Writer");
    assert.equal(await page.locator("#results a").count(), 2);
    await page.click('[data-scope="Examples"]');
    await page.click("#no-results button");
    assert.equal(await page.getAttribute('[data-scope="All"]', "aria-pressed"), "true");
    await page.fill("#query", "publish an archive");
    await page.click('[data-scope="Examples"]');
    assert.match(await page.getAttribute("#results .selected", "href"), /^#api\/archive\//);
    await page.fill("#query", "third greeting");
    const greet = '#results a[href="#guide/cli/declare-the-interface"]';
    assert.match(await page.textContent(greet + " .excerpt"), /third greeting/);
    assert.deepEqual(await page.locator(greet + " mark").allTextContents(), ["third", "greeting"]);
    await page.fill("#query", "uses:archive.file uses:archive.finish");
    assert.equal(await page.locator("#results a").count(), 2);
    await page.click('[data-scope="Types"]');
    await page.fill("#query", "archive.Writer");
    await page.keyboard.press("Enter");
    await page.waitForSelector("#archivewriter:focus");
    await page.click(".chapter-menu summary");
    assert.equal(await page.getAttribute(".chapter-menu [aria-current]", "href"), "#guide/api-types/archivewriter");
    await page.keyboard.press("Escape");
    await page.waitForSelector(".chapter-menu summary:focus");
    await page.click(".drawer summary");
    await page.click(".chapter-menu summary");
    assert.equal(await page.locator(".jump-bar details[open]").count(), 1);
    await page.keyboard.press("Escape");
    await page.click('a.api-uses[href*="takes%3Aarchive.Writer"]');
    await page.waitForSelector(".api-matches");
    assert.equal(await page.locator(".api-row").count(), 3);
    await page.fill("#api-search", "takes:archive.Writre");
    assert.equal(await page.textContent("#api-suggest"), "takes:archive.Writer");
    await page.click("#api-suggest");
    assert.equal(await page.inputValue("#api-search"), "takes:archive.Writer");
    assert.equal(await page.locator(".api-row").count(), 3);
    await page.fill("#api-search", "takes:archive.Writer finish");
    assert.equal(await page.locator(".api-row").count(), 1);
    await page.fill("#api-search", "finish archive.Writer");
    assert.equal(await page.locator(".api-row").first().getAttribute("href"), "#api/archive.finish");
    await page.fill("#api-search", "archive.create()");
    await page.keyboard.press("Enter");
    await page.waitForSelector('[id="api-archive.create"]');
    await fits(page);
    const code = page.locator(".api-example code");
    const link = code.locator('.code-ref[href="#api/archive.file"]');
    assert.match(await link.getAttribute("title"), /^archive\.file\(/);
    assert.equal(await page.getAttribute(".code-wrap", "aria-pressed"), "true");
    assert.ok(await code.evaluate(node => node.scrollWidth <= node.clientWidth + 1));
    await page.click(".code-wrap");
    assert.equal(await page.getAttribute(".code-wrap", "aria-pressed"), "false");
    await link.evaluate(node => node.scrollIntoView({block: "center"}));
    const before = await page.evaluate(() => scrollY);
    await link.press("Enter");
    await page.waitForSelector('[id="api-archive.file"]');
    await page.goBack();
    await page.waitForSelector('[id="api-archive.create"]');
    assert.ok(Math.abs(await page.evaluate(() => scrollY) - before) < 3);
    assert.equal(await page.getAttribute(".code-wrap", "aria-pressed"), "false");
    assert.ok(await link.evaluate(node => node === document.activeElement));
    await page.click(".api-menu summary");
    await page.click('.api-nav a[href="#api/archive.finish"]');
    await page.waitForSelector('[id="api-archive.finish"]');
    await page.fill("#api-search", "archive.");
    await page.fill("#api-search", "archive.create");
    await page.goBack();
    await page.waitForSelector('[id="api-archive.finish"] .api-example');
    assert.equal(await page.inputValue("#api-search"), "");
    await page.setViewportSize({width: 1280, height: 800});
    await page.waitForSelector('.api-side > .api-nav [aria-current="page"]');
    assert.equal(await page.locator(".api-more .api-program").count(), 1);
    await page.emulateMedia({media: "print"});
    assert.equal(await page.locator(".api-side").isVisible(), false);
    assert.equal(await page.locator(".api-copy-link").isVisible(), false);
    assert.ok(await page.locator(".api-declaration").isVisible());
    assert.ok(await code.evaluate(el => el.scrollWidth <= el.clientWidth + 1));
    await page.emulateMedia({media: "screen"});
    await page.goto(url + "#api/seq");
    await page.click(".topic-menu summary");
    const part = "track-elapsed-time-between-checkpoints";
    await page.click('.api-topics a[href="#api/seq/' + part + '"]');
    await page.waitForSelector("#topic-" + part + " h2:focus");
    await page.waitForSelector('.api-subhead[aria-current="location"][href="#api/seq/' + part + '"]');
    assert.equal(await page.getAttribute(".api-read", "href"), "read/module-seq.html#topic-" + part);
    await page.locator("#topic-expand-and-combine-rows h2").evaluate(h => h.scrollIntoView());
    await page.waitForSelector('.api-subhead[aria-current="location"][href="#api/seq/expand-and-combine-rows"]');
    assert.equal(await page.getAttribute(".api-read", "href"), "read/module-seq.html#topic-expand-and-combine-rows");
    await page.goBack();
    await page.waitForSelector(".topic-menu[open]");
    await page.goto(url + "#api/archive?all=1");
    await page.waitForSelector(".api-matches");
    await page.fill("#api-search", "archive.file");
    await page.fill("#api-search", "");
    assert.equal(await page.textContent(".api-matches h1"), "All signatures");
    assert.equal(await page.locator(".api-row").count(), 5);
    assert.equal(await page.locator(".api-example").count(), 0);
    await page.goto(url + "#api?examples=1");
    await page.waitForSelector(".api-matches .api-program");
    assert.equal(await page.getAttribute(".api-read", "href"), "read/examples.html");
    await page.fill("#api-search", "third greeting");
    assert.ok(await page.isVisible('.api-program[href="#guide/cli/declare-the-interface"]'));
    await page.fill("#api-search", "uses:text.lower uses:seq.chunk_by");
    assert.ok(await page.isVisible('.api-program[href="#api/seq/split-a-trip-into-batches-and-stops"]'));
    const stationQuery = "uses:seq.chunk_by uses:seq.filter_map_indexed";
    await page.fill("#api-search", stationQuery);
    const station = page.locator('.program-row:has(a[href="#play/guide-station-log"])');
    await station.locator(".api-program").click();
    await page.waitForSelector("#build-a-stop-report:focus");
    assert.ok(await page.locator(".table-scroll").first().evaluate(table =>
        table.scrollWidth <= table.clientWidth + 1));
    await page.goBack();
    await station.waitFor();
    assert.equal(await page.inputValue("#api-search"), stationQuery);
    await page.fill("#api-search", "uses:archive.file");
    assert.equal(await page.locator(".api-program").count(), 2);
    await page.fill("#api-search", "uses:archive.file uses:archive.f");
    assert.equal(await page.locator(".filter-choices button").count(), 1);
    await page.keyboard.press("ArrowDown");
    await page.waitForSelector(".filter-choices button:focus");
    await page.keyboard.press("Enter");
    assert.equal(await page.inputValue("#api-search"), "uses:archive.file uses:archive.finish");
    assert.equal(await page.locator(".api-program").count(), 2);
    await page.check("#web-only");
    assert.equal(await page.locator(".api-program").count(), 0);
    await page.click("#api-include");
    await page.fill("#api-search", "uses:lantern.Triangle");
    assert.equal(await page.locator(".api-program").count(), 1);
    assert.match(await page.getAttribute(".api-program", "href"), /construct-a-colored-triangle/);
    await page.fill("#api-search", "uses:lantern.triangle");
    assert.ok(await page.locator(".api-program").count() > 1);
    await page.fill("#api-search", "uses:lantern.tile_path");
    assert.ok(await page.isVisible('.api-program[href="#play/honey"]'));
    await page.fill("#api-search", "uses:lantern.grid_path blocked");
    assert.equal(await page.locator(".api-program").count(), 1);
    await page.keyboard.press("Enter");
    await page.waitForSelector("#topic-route-around-a-blocked-cell h2:focus");
    await page.goto(url + "#guide/api");
    await page.click('article a:has-text("takes:archive.Writer finish")');
    await page.waitForSelector(".api-matches");
    assert.equal(await page.locator(".api-row").count(), 1);
    assert.equal(await page.inputValue("#api-search"), "takes:archive.Writer finish");
    await page.goBack();
    await page.click('article a:has-text("uses:archive.file uses:archive.finish")');
    await page.waitForSelector(".api-program");
    assert.equal(await page.locator(".api-program").count(), 2);
    assert.equal(await page.inputValue("#api-search"), "uses:archive.file uses:archive.finish");
    await page.goto(url + "#api/borrow");
    await page.waitForSelector(".api-example");
    assert.equal(await page.locator(".run-here,.api-run").count(), 0);
    const [cargo] = await Promise.all([
        page.waitForEvent("download"), page.click('.api-example [data-action="save"]')
    ]);
    assert.equal(cargo.suggestedFilename(), "rustv-project.zip");
    assert.deepEqual(await fs.readFile(await cargo.path()), await fs.readFile(path.resolve(__dirname,
        "../build/site/read/programs/api-core-adapt-a-rust-library-call.zip")));
    await page.goto(url + "#guide/lantern-assets");
    const boat = page.locator('pre:has([data-example="guide-embedded-boat"])');
    const [project] = await Promise.all([
        page.waitForEvent("download"), boat.locator('[data-action="save"]').click()
    ]);
    assert.equal(project.suggestedFilename(), "rustv-project.zip");
    const data = await fs.readFile(await project.path());
    // A project from the script-free manual must reopen in the same editor.
    assert.deepEqual(data, await fs.readFile(path.resolve(__dirname, "../build/site/read/programs/guide-embedded-boat.zip")));
    assert.ok(await page.evaluate(async bytes => {
        const zip = await readProject(new Blob([new Uint8Array(bytes)]));
        const original = MANUAL.guideExamples.find(item => item.id === "guide-embedded-boat");
        const files = projectFiles(original.files);
        return zip.source === original.source && files.length > 0 && zip.assets.length === files.length &&
            files.every(([name, content], i) => name === zip.assets[i][0] && content.length === zip.assets[i][1].length &&
                content.every((byte, j) => byte === zip.assets[i][1][j]));
    }, [...data]));
    await page.goto(url + "#guide/sequences");
    const [source] = await Promise.all([
        page.waitForEvent("download"), page.click('article [data-action="save"]')
    ]);
    assert.equal(source.suggestedFilename(), "main.rv");
    assert.equal(await fs.readFile(await source.path(), "utf8"), await page.textContent('code[data-example="guide-station-log"]'));
    await fits(page);
    assert.deepEqual(await runtimes(), []);

    await page.goto(url + "#guide/getting-started");
    const run = page.locator(".run-here").first();
    // Stop a cold load, then immediately retry without creating duplicate scripts.
    await run.evaluate(button => { button.click(); button.click(); });
    assert.equal(await page.locator(".run-output").count(), 0);
    await run.click();
    await page.waitForSelector(".run-output samp");
    assert.equal(await page.textContent(".run-output samp"), "Hello, RustV\n");
    await page.goto(url + "#guide/cli/declare-the-interface");
    await page.waitForSelector("#declare-the-interface");
    await page.click('pre:has(code[data-example="guide-greet"]) .run-here');
    await page.waitForSelector(".run-output samp");
    assert.equal(await page.textContent(".run-output samp"), "Hello Sam\nHello Sam\n");
    assert.equal(await page.textContent(".run-output + .api-output samp"), "Hello Sam\nHello Sam\n");
    await page.click('pre:has(code[data-example="guide-greet"]) a[href="#play/guide-greet"]');
    await page.waitForSelector(".example-notes p");
    assert.match(await page.textContent(".example-notes"), /\.\/greet -n2 Sam/);
    assert.match(await page.textContent(".example-notes"), /-n3 Sam/);
    await page.waitForFunction(() => document.querySelector("#console")?.textContent === "Hello Sam\nHello Sam\n");
    await page.fill("#args", "-n3 Sam");
    await page.click("#run");
    await page.waitForFunction(() => document.querySelector("#console").textContent === "Hello Sam\n".repeat(3));
    assert.equal(await page.textContent(".original-output samp"), "Hello Sam\nHello Sam\n");
    await fits(page);
    await page.goto(url + "#guide/standard/choosing-a-fallback");
    await page.waitForSelector("#choosing-a-fallback:focus");
    const players = page.locator('pre:has(code[data-example="guide-players"])');
    await players.locator(".run-here").click();
    await page.waitForSelector(".run-output samp");
    assert.equal(await page.textContent(".run-output samp"), "Players 2\nPlayers 4\nExpected a player count, got four\n");
    await page.click('td:first-child a[href="#api/option"]');
    await page.waitForSelector(".api-guide");
    assert.equal(await page.textContent(".api-guide h1"), "option");
    await page.goto(url + "#guide/sequences");
    await run.click();
    await page.waitForSelector(".run-output samp");
    assert.equal(await page.textContent(".run-output samp"), await page.textContent(".api-output samp"));
    assert.equal(await page.isVisible(".api-output"), false);
    await page.click('.run-output [aria-label="Close output"]');
    assert.ok(await page.isVisible(".api-output"));
    await page.goto(url + "#api/embed_text");
    await page.waitForSelector('[id="api-embed_text"]');
    await run.click();
    await page.waitForSelector(".run-output samp");
    assert.equal(await page.textContent(".run-output samp"), "STAR FERRY\nPNG signature starts here\n");
    assert.equal(await page.isVisible(".api-output"), false);
    await page.click('.run-output [aria-label="Close output"]');
    assert.ok(await page.isVisible(".api-output"));
    assert.deepEqual(await runtimes(), ["compiler.js", "worker.js"]);
    await page.goto(url + "#api?examples=1");
    await page.fill("#api-search", stationQuery);
    await station.locator("a.play-label").click();
    await page.waitForURL("**#play/guide-station-log");
    assert.match(await page.inputValue("#editor"), /fn parse_visit\(/);
    assert.match(await page.textContent(".example-notes"), /look for row 4/);
    assert.match(await page.textContent(".original-output samp"), /row 1 \| lake/);
    await page.goto(url + "#api/text.byte_len");
    await page.waitForSelector('[id="api-text.byte_len"]');
    const exercise = await page.textContent(".api-output + p");
    assert.match(exercise, /start \+ 2/);
    await page.click(".api-run");
    await page.waitForFunction(() => document.querySelector("#console")?.textContent === "7\n5\n雪\n");
    assert.equal(await page.textContent(".example-notes p:last-child"), exercise);
    const edited = (await page.inputValue("#editor")).replace("雪", "é").replace("start + 1", "start + 2");
    await page.fill("#editor", edited);
    await page.click("#run");
    await page.waitForFunction(() => document.querySelector("#console").textContent === "6\n5\n");
    await page.click(".original-output summary");
    assert.equal(await page.textContent(".original-output samp"), "7\n5\n雪\n");
    assert.equal(await page.inputValue("#editor"), edited);
    await fits(page);
    assert.deepEqual(errors, []);
    await page.close();
}

async function navigate(browser) {
    const page = await browser.newPage({viewport: {width: 1440, height: 790}});
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.goto(root + "index.html");
    await page.keyboard.press("/");
    await page.fill("#query", "seq.");
    // A module prefix can lead to either a type or a function. The type's
    // description can omit the module prefix shown in its title.
    const selected = page.locator("#results .selected");
    assert.match(await selected.locator(".result-title").textContent(), /^seq\./);
    await page.keyboard.press("ArrowDown");
    assert.equal(await page.getAttribute("#query", "aria-activedescendant"), "result-1");
    assert.equal(await page.getAttribute("#result-1", "aria-selected"), "true");
    await page.fill("#query", "seq.Partition");
    assert.equal(await selected.getAttribute("href"), "#guide/api-types/seqpartition");
    await page.fill("#query", "seq.partition");
    assert.equal(await selected.getAttribute("href"), "#api/seq.partition");
    assert.match(await selected.locator(".excerpt").textContent(), /^seq\.partition\(.*seq\.Partition<T>/);
    await page.fill("#query", "<x-test>");
    assert.equal(await page.getAttribute("#query", "aria-activedescendant"), null);
    assert.ok(await page.isVisible("#no-results"));
    await page.fill("#query", "station_report.rv");
    await page.keyboard.press("Enter");
    await page.waitForSelector(".source-view");
    assert.equal(await page.textContent(".source-view h1"), "examples/station_report.rv");
    assert.equal(await page.locator('.source-view a[href="#play/station-report"]').count(), 1);
    await page.click('.source-view a[href="#guide/collections/count-valid-reports"]');
    await page.waitForSelector("#count-valid-reports:focus");
    await page.keyboard.press("Control+k");
    await page.fill("#query", "nested patterns");
    await page.keyboard.press("Enter");
    await page.waitForSelector('#nested-patterns:focus');
    assert.equal(await page.locator('.toc [aria-current="location"]').textContent(), "Nested patterns");
    assert.equal(await page.getAttribute("#nested-patterns .section-link", "href"),
        "#guide/language/nested-patterns");
    await page.click('.toc a[href$="/ordered-sets"]');
    await page.waitForSelector("#ordered-sets:focus");
    for (const [id, anchor, output] of [
        ["escaped-text", "text-and-byte-literals", "雪!\n"],
        ["greeting", "embed-a-file", "STAR FERRY\n"],
        ["count-argument", "early-exits-and-literal-matches", "many\n"],
    ]) {
        await page.click('article .code-tools a[href="#play/guide-' + id + '"]');
        await page.waitForFunction(() => document.querySelector("#status")?.textContent.startsWith("Exit 0"));
        assert.equal(await page.getByRole("heading", {level: 1}).count(), 1);
        assert.equal(await page.textContent("#console"), output);
        if (id === "count-argument") {
            await page.fill("#args", "1");
            await page.click("#run");
            await page.waitForFunction(() => document.querySelector("#console")?.textContent === "one\n");
            await page.fill("#args", "");
            await page.click("#run");
            await page.waitForFunction(() => document.querySelector("#status")?.textContent.startsWith("Exit 2"));
            assert.match(await page.textContent("#console"), /usage: count NUMBER/);
        }
        await page.click('.work-heading a[href="#guide/language/' + anchor + '"]');
        await page.waitForSelector("#" + anchor + ":focus");
    }
    await page.setViewportSize({width: 375, height: 800});
    await page.goto(root + "index.html#guide/collections");
    await fits(page);
    await page.locator(".chapter-menu summary").press("Enter");
    await page.locator('.chapter-menu a[href$="/inspect-optional-data"]').press("Enter");
    await page.waitForSelector("#inspect-optional-data:focus");
    assert.equal(await page.locator(".chapter-menu").getAttribute("open"), null);
    await page.click('article .code-tools a[href="#play/readings"]');
    await page.waitForFunction(() => document.querySelector("#status")?.textContent.startsWith("Exit 0"));
    assert.ok(await page.getByRole("heading", {level: 1, name: /Check a reading/}).isVisible());
    assert.equal(await page.textContent("#console"), "no reading\nout of range\n");
    await page.goBack();
    await page.waitForSelector("#inspect-optional-data:focus");
    await page.click(".reading-link");
    await page.waitForURL("**/read/collections.html*");
    await fits(page);
    await page.goto(root + "index.html#guide/embedded/share-an-ordered-map-with-rust");
    const prices = page.locator("article pre").filter({hasText: "fn with_price("});
    const shop = page.locator("article pre").filter({hasText: "rv_with_price("});
    assert.equal(await prices.locator(".code-tools span").textContent(), "RustV");
    assert.equal(await shop.locator(".code-tools span").textContent(), "Rust");
    assert.equal(await shop.locator(".code-ref, .run-here, .code-tools a").count(), 0);
    assert.equal(await shop.locator('button[title="Copy code"]').count(), 1);
    await fits(page);
    assert.deepEqual(errors, []);
    await page.close();
}

(async () => {
    for (const engine of [chromium, firefox]) {
        const browser = await engine.launch();
        try {
            await read(browser);
            await navigate(browser);
            await discover(browser);
            console.log(engine.name() + " offline reading, print and keyboard navigation passed");
        } finally {
            await browser.close();
        }
    }
})().catch(error => { console.error(error); process.exitCode = 1; });
