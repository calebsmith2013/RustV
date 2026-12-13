// Optional real-browser checks. Use a local installation of Playwright.
// NODE_PATH=/path/to/node_modules node tests/docs_browser.cjs
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const http = require("node:http");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const saveFrame = require("./frame_png.cjs");
const root = path.resolve(__dirname, "../build/site");
const offline = pathToFileURL(root + "/index.html").href;
const types = {".js": "text/javascript", ".css": "text/css", ".html": "text/html",
    ".woff2": "font/woff2", ".png": "image/png", ".svg": "image/svg+xml"};
const server = http.createServer((req, res) => {
    const name = req.url.split("?")[0];
    const file = path.resolve(root, name.replace(/^\/RustV\//, "") || "index.html");
    if (!name.startsWith("/RustV/") || !file.startsWith(root + path.sep) || !fs.existsSync(file)) {
        res.writeHead(404); res.end(); return;
    }
    res.writeHead(200, {"Content-Type": types[path.extname(file)] || "text/plain"});
    fs.createReadStream(file).pipe(res);
});

async function apiReference(page, url) {
    await page.goto(url + "#api/archive.create");
    await page.waitForSelector('[id="api-archive.create"] .api-example');
    assert.equal(await page.textContent("h1"), "archive.create");
    assert.equal(await page.textContent(".api-declaration code"), "use std archive;");
    assert.equal(await page.textContent(".api-declaration .signature"),
        "archive.create(path destination) -> result<archive.Writer>");
    assert.equal(await page.textContent(".api-highlight"), "create");
    assert.equal(await page.getAttribute(".api-read", "href"), "read/module-archive.html#archive.create");
    assert.equal(await page.locator(".api-run").count(), 0);
    assert.equal(await page.getAttribute(".api-build", "href"), "#guide/api/build-a-native-program");
    await page.click(".api-build");
    await page.waitForSelector("#build-a-native-program:focus");
    await page.goBack();
    await page.waitForSelector('[id="api-archive.create"] .api-example');
    const example = await page.textContent(".api-example code");
    assert.match(example, /archive\.finish\(bundle\)\?/);
    const source = page.waitForEvent("download");
    await page.click('[data-action="save"]');
    assert.equal(fs.readFileSync(await (await source).path(), "utf8"), example);
    await page.click('.api-declaration a[href="#guide/api-types/archivewriter"]');
    await page.waitForSelector("#archivewriter:focus");
    await page.click("#archivewriter + .api-uses");
    await page.waitForSelector(".api-matches");
    assert.equal(await page.inputValue("#api-search"), "type:archive.Writer");
    assert.equal(await page.locator(".api-row").count(), 5);
    assert.equal(await page.getAttribute(".api-references a", "href"), "#guide/api-types/archivewriter");
    await page.check("#web-only");
    assert.equal(await page.locator(".api-row").count(), 0);
    await page.click("#api-include");
    assert.equal(await page.inputValue("#api-search"), "type:archive.Writer");
    assert.equal(await page.locator(".api-row").count(), 5);
    await page.click('.api-row[href="#api/archive.create"]');
    await page.waitForSelector(".api-intro");
    await page.click('.api-intro a[href="#api/archive.finish"]');
    await page.waitForSelector('[id="api-archive.finish"] .api-example');
    await page.click(".api-guide-link");
    await page.waitForSelector(".api-guide");
    assert.equal(await page.locator(".api-guide .api-row").count(), 5);
    await page.click(".api-topics a:last-child");
    await page.waitForURL("**#api/archive/choose-permissions-for-the-output-file");
    await page.waitForSelector("#topic-choose-permissions-for-the-output-file h2:focus");
    assert.equal(await page.getAttribute(".api-read", "href"),
        "read/module-archive.html#topic-choose-permissions-for-the-output-file");
    await page.fill("#api-search", "split_once");
    assert.equal(await page.getAttribute(".api-read", "href"), "read/module-archive.html");
    assert.equal(await page.locator(".api-row").count(), 0);
    await page.click("#api-widen");
    await page.fill("#api-search", "text.split_once(");
    assert.equal(await page.locator(".api-row").count(), 1);
    assert.equal(await page.getAttribute(".api-references a", "href"), "#api/text");
    await page.keyboard.press("Enter");
    await page.waitForSelector('[id="api-text.split_once"] .api-example');
    await page.goBack();
    await page.waitForSelector(".api-matches");
    assert.equal(await page.inputValue("#api-search"), "text.split_once(");
    await page.click(".api-total a");
    await page.waitForSelector(".api-directory");
    assert.equal(await page.locator(".api-directory a").count(),
        await page.evaluate(() => Object.keys(MANUAL.apiGuides).length));
    await page.fill("#api-search", "tar");
    assert.equal(await page.locator(".api-row").first().getAttribute("href"), "#api/archive.create");
    await page.goto(url + "#api/embed_text");
    await page.waitForSelector(".api-run");
    assert.equal(await page.textContent(".api-output samp"), "STAR FERRY\nPNG signature starts here\n");
    const project = page.waitForEvent("download");
    await page.click('[data-action="save"]');
    assert.equal((await project).suggestedFilename(), "rustv-project.zip");
    await page.click(".api-run");
    await page.waitForFunction(() => document.querySelector("#status")?.textContent.startsWith("Exit 0"));
    assert.match(await page.textContent("#console"), /STAR FERRY\s+PNG signature starts here/);
    assert.equal(await page.locator(".exercise").count(), 0);
    await page.click(".work-heading a");
    await page.waitForSelector("#topic-bundle-assets-with-a-program");
}

// Follow the two short sketches in the manual, including a press that
// spans several frames and all three moves of the tile puzzle.
async function sketchExamples(page, url) {
    const picture = page.locator("#picture");
    const play = async (id, title) => {
        await page.goto(url + "#play/guide-" + id);
        await page.waitForFunction(name => document.querySelector("#status")?.textContent.includes(name)
            && Number(document.querySelector("#picture")?.dataset.frame) >= 1, title);
    };
    const settle = async () => {
        const frame = Number(await picture.getAttribute("data-frame"));
        await page.waitForFunction(n => Number(document.querySelector("#picture").dataset.frame) >= n + 3, frame);
    };
    const pixels = () => picture.evaluate(c => c.toDataURL());
    await play("tap-counter", "Count the taps");
    const zero = await pixels();
    await picture.focus();
    await page.keyboard.down("Space");
    await settle();
    const one = await pixels();
    assert.notEqual(one, zero);
    await settle();
    await page.keyboard.up("Space");
    assert.equal(await pixels(), one);
    await picture.click();
    await settle();
    assert.notEqual(await pixels(), one);
    await page.click("#game-restart");
    await settle();
    assert.equal(await pixels(), zero);

    await play("tile-paint", "Paint the tiles");
    const tiles = () => picture.evaluate(c => {
        const ctx = c.getContext("2d");
        return Array.from({length: 12}, (_, i) => {
            const [r, g, b] = ctx.getImageData(30 + i % 4 * 40, 30 + Math.floor(i / 4) * 40, 1, 1).data;
            return [0xff9383, 0xffda73, 0x53e2d0].indexOf(r << 16 | g << 8 | b);
        }).join("");
    });
    const click = async (x, y) => {
        const box = await picture.boundingBox();
        await picture.click({position: {x: x * box.width / 180, y: y * box.height / 160}});
        await settle();
    };
    assert.equal(await tiles(), "001201221100");
    await click(4, 4);
    assert.equal(await tiles(), "001201221100");
    for (const expected of ["111211221100", "222222222200", "000000000000"]) {
        await click(30, 30);
        assert.equal(await tiles(), expected);
    }
}

async function livePrograms(page) {
    const status = (text, options) => page.waitForFunction(prefix =>
        document.getElementById("status")?.textContent.startsWith(prefix), text, options);
    const enabled = () => page.waitForSelector("#game-step:enabled");
    const number = () => page.locator("#picture").evaluate(c => Number(c.dataset.frame));
    const later = n => page.waitForFunction(target => Number(document.getElementById("picture").dataset.frame) >= target, n);
    const center = () => page.locator("#picture").evaluate(c => {
        const data = c.getContext("2d").getImageData(0, 0, c.width, c.height).data;
        let sum = 0, count = 0;
        for (let i = 0; i < data.length; i += 4) {
            if (data[i] === 255 && data[i + 1] === 241 && data[i + 2] === 191) {
                sum += (i / 4) % c.width;
                count++;
            }
        }
        return sum / count;
    });
    await page.selectOption("#lesson", "tea");
    await status("Playing");
    await require("./tea_browser.cjs")(page);
    await page.selectOption("#lesson", "glow");
    await status("Playing");
    await later(2);
    assert.match(await page.textContent("#status"), /Paper lantern/);
    assert.ok(await page.isHidden("#game-sound"));
    await page.click("#game-pause");
    await enabled();
    const frame = await number();
    await page.click("#game-step");
    await enabled();
    assert.equal(await number(), frame + 1);
    assert.match(await page.textContent("#status"), /Paused/);
    await saveFrame(page, "glow");
    await page.click("#game-expand");
    await page.waitForSelector("#enlarged[open] #picture");
    await page.keyboard.press("Escape");
    await page.waitForSelector("#canvas.interactive #picture:visible");
    assert.ok(await page.isHidden("#enlarged"));
    await page.click("#game-pause");
    await status("Playing");
    const first = await center();
    assert.ok(Math.abs(first - 128) < 2);
    await page.keyboard.down("ArrowRight");
    await later((await number()) + 7);
    await page.keyboard.up("ArrowRight");
    const moved = await center();
    assert.ok(moved > first + 2, [first, moved]);
    // The standard mapping exposes D-pad Left as button 14.
    await page.evaluate(() => Object.defineProperty(navigator, "getGamepads", {
        configurable: true, value: () => [null, {mapping: "standard", connected: true, axes: [],
            buttons: Array.from({length: 17}, (_, i) => ({pressed: i === 14}))}],
    }));
    await later((await number()) + 8);
    const pad = await center();
    assert.ok(pad < moved - 2, [pad, moved]);
    await page.focus("#editor");
    await later((await number()) + 3);
    const blurred = await center();
    await later((await number()) + 5);
    assert.ok(Math.abs(await center() - blurred) < 1.1);
    await page.evaluate(() => delete navigator.getGamepads);
    await page.click("#game-restart");
    await status("Playing");
    assert.ok(Math.abs(await center() - first) < 2);
    const box = await page.locator("#picture").boundingBox();
    await page.mouse.move(box.x + box.width * 0.75, box.y + box.height * 0.5);
    await page.mouse.down();
    await later((await number()) + 6);
    await page.mouse.up();
    assert.ok(await center() > first + 2);
    await page.keyboard.press("Escape");
    await status("Exit 0");
    assert.ok(await page.isHidden(".game-tools"));
    assert.equal(await page.getAttribute("#picture", "data-frame"), null);
    await page.emulateMedia({reducedMotion: "reduce"});
    await page.selectOption("#lesson", "bells");
    await status("Paused");
    assert.equal(await number(), 0);
    assert.equal(await page.getAttribute("#game-sound", "aria-pressed"), "false");
    await page.click("#game-sound");
    assert.equal(await page.getAttribute("#game-sound", "aria-pressed"), "true");
    await page.click("#game-pause");
    await status("Playing");
    await page.keyboard.press("a");
    await page.waitForFunction(() => {
        const data = document.getElementById("picture").getContext("2d").getImageData(42, 87, 1, 1).data;
        return data[0] === 255 && data[1] === 244 && data[2] === 197;
    });
    await page.click("#game-sound");
    assert.equal(await page.getAttribute("#game-sound", "aria-pressed"), "false");
    await page.click("#run");
    await status("Run stopped");
    await page.setViewportSize({width: 390, height: 820});
    await page.click("#run");
    await status("Paused");
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    await page.click("#game-expand");
    await page.waitForSelector("#enlarged[open]");
    const dialog = await page.locator("#enlarged").boundingBox();
    assert.ok(dialog.x >= 0 && dialog.x + dialog.width <= 390, JSON.stringify(dialog));
    await page.click("#game-expand");
    await page.emulateMedia({reducedMotion: "no-preference"});
    await page.click("#open-replays");
    assert.ok(await page.isHidden("#replay-demo"));
    await page.click("#replay-record");
    await status("Recording");
    await page.keyboard.down("d");
    await later(5);
    await page.click("#game-pause");
    await page.keyboard.up("d");
    await enabled();
    const pixels = async () => require("node:crypto").createHash("sha256")
        .update(await page.locator("#picture").evaluate(c => c.toDataURL())).digest("hex");
    const saved = await pixels();
    await page.click("#open-replays");
    await page.waitForSelector("#replay-last:visible");
    const download = page.waitForEvent("download");
    await page.click("#replay-save");
    const replay = await download;
    assert.equal(replay.suggestedFilename(), "bells-recording.json");
    const tape = JSON.parse(fs.readFileSync(await replay.path(), "utf8"));
    assert.ok(tape.frames.some(frame => frame.keys?.includes("D")));
    assert.equal(tape.frames.length, await number() + 1);
    await page.click("#replay-watch");
    await status("Exit 0");
    assert.equal(await pixels(), saved);
    await page.click("#open-replays");
    await page.setInputFiles("#replay-file", await replay.path());
    await page.waitForSelector("#replays[open]", {state: "hidden"});
    await status("Exit 0");
    assert.equal(await pixels(), saved);
    await page.selectOption("#lesson", "cove");
    await status("Playing");
    await page.click("#open-replays");
    assert.ok(await page.isHidden("#replay-last"), "recordings must stay in their own lesson");
    await page.click("#replay-demo");
    await status("Replaying");
    await page.waitForFunction(() => document.getElementById("console").textContent === "The cove is lit!\n",
        undefined, {timeout: 30000});
    // The win occurs on frame 214. Render the remaining celebration through
    // frame 267 with the same allowance as the first part of this replay.
    await status("Exit 0", {timeout: 30000});
    assert.match(await page.textContent("#feedback"), /complete/);
    await page.selectOption("#lesson", "pocket");
    await status("Playing");
    await page.focus("#picture");
    await page.keyboard.press("p");
    await page.waitForFunction(() => document.querySelector("#picture").getContext("2d")
        .getImageData(100, 110, 1, 1).data[1] === 203);
    await page.keyboard.press("e");
    await page.waitForFunction(() => document.getElementById("console").textContent.includes("indexed_sprite"));
    assert.equal(await page.textContent("#console"),
        require("../docs/tutorials/lessons.json").find(item => item.id === "pocket").goal);
    await page.selectOption("#lesson", "kingfisher");
    await status("Playing");
    const palette = i => page.waitForFunction(index => {
        const data = document.getElementById("picture").getContext("2d").getImageData(103 + 9 * index, 116, 1, 1).data;
        return data[0] === 255 && data[1] === 229 && data[2] === 172;
    }, i);
    await palette(0);
    await page.focus("#picture");
    await page.keyboard.press("Space");
    await palette(1);
    await page.click("#picture");
    await palette(2);
    await page.evaluate(() => Object.defineProperty(navigator, "getGamepads", {
        configurable: true, value: () => [{mapping: "standard", connected: true, axes: [],
            buttons: [{pressed: true}]}],
    }));
    await palette(0);
    await page.evaluate(() => delete navigator.getGamepads);
    const temp = fs.mkdtempSync(path.join(require("node:os").tmpdir(), "rustv game "));
    const player = await page.context().browser().newPage({offline: true});
    try {
        const errors = [];
        player.on("pageerror", error => errors.push(error.message));
        player.on("request", req => {
            if (!/^(file:|blob:|data:)/.test(req.url())) errors.push(req.url());
        });
        await page.click("#export-game");
        await page.waitForSelector("#web-save[open]");
        assert.ok(await page.isHidden("#include-demo"));
        const hint = "Press Space </script><script>window.escapeTest=true</script> 雨";
        await page.fill("#game-hint", hint);
        const download = page.waitForEvent("download");
        await page.click("#save-html");
        const artifact = await download;
        assert.equal(artifact.suggestedFilename(), "kingfisher.html");
        const file = path.join(temp, artifact.suggestedFilename());
        await artifact.saveAs(file);
        const source = await page.inputValue("#editor");
        await player.goto(pathToFileURL(file).href);
        await player.waitForSelector("#picture:visible");
        assert.equal(await player.title(), "Kingfisher pond · RustV");
        await player.click("#game-pause");
        await player.waitForSelector("#game-step:enabled");
        await saveFrame(player, "lantern");
        await player.click("#game-pause");
        assert.equal(await player.textContent("#play-hint"), hint);
        assert.ok(!await player.evaluate(() => window.escapeTest));
        const saving = player.waitForEvent("download");
        await player.click("#source");
        const exported = await saving;
        assert.equal(fs.readFileSync(await exported.path(), "utf-8"), source);
        await player.focus("#picture");
        await player.keyboard.press("Space");
        await player.waitForFunction(() => {
            const ink = document.getElementById("picture").getContext("2d").getImageData(112, 116, 1, 1).data;
            return ink[0] === 255 && ink[1] === 229;
        });
        assert.deepEqual(errors, []);
    } finally {
        await player.close();
        fs.rmSync(temp, {recursive: true, force: true});
    }
    await page.selectOption("#lesson", "symbol");
    await status("Exit 0");
    assert.equal(await page.textContent("#console"), "Hello, RustV\n");
    assert.ok(await page.isHidden(".game-tools"));
}

async function checks(browserType, name, url) {
    const browser = await browserType.launch({headless: true});
    try {
        const page = await browser.newPage({viewport: {width: 1360, height: 855}, colorScheme: "light"});
        const errors = [], external = [];
        page.on("pageerror", e => errors.push(e.message));
        page.on("request", req => {
            if (!/^(file:|blob:|http:\/\/127\.0\.0\.1:)/.test(req.url())) external.push(req.url());
        });
        page.setDefaultTimeout(8500);
        const wait = async () => page.waitForFunction(() => document.getElementById("status")?.textContent.startsWith("Exit"));
        await page.goto(url);
        await page.waitForSelector(".landscape img");
        await page.evaluate(() => document.fonts.ready);
        await require("./contact_browser.cjs")(page);
        assert.equal(await page.locator(".landscape img").evaluate(img => img.naturalWidth), 512);
        await page.click('#nav [data-tab="gallery"]');
        await page.waitForSelector('.gallery-card[data-game="sunskip"]');
        assert.equal(await page.getAttribute('[data-tab="gallery"]', "aria-current"), "page");
        await page.evaluate(() => Promise.all([...document.querySelectorAll(".gallery-card img")].map(img => img.decode())));
        assert.ok(await page.locator(".gallery-card").count() >= 12);
        assert.equal(await page.locator('[data-game="night"] h2').textContent(), "Night Line");
        assert.equal(await page.locator('[data-game="carp"] h2').textContent(), "Sky Carp");
        assert.equal(await page.locator('[data-game="mail"] h2').textContent(), "Air Mail");
        assert.equal(await page.locator('[data-game="rose"] h2').textContent(), "Rose Window");
        await page.setViewportSize({width: 320, height: 650});
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
        await require("./gallery_filters.cjs")(page);
        await page.click("#show-first");
        assert.ok(page.url().endsWith("#gallery?show=first"));
        await page.click('[data-game="stars"]');
        await page.waitForSelector("#picture:visible");
        await page.goBack();
        await page.waitForSelector("#show-first:checked");
        assert.ok(await page.isHidden('[data-game="sunskip"]'));
        await page.click("#show-all");
        await page.setViewportSize({width: 1360, height: 855});
        await page.click('[data-game="sunskip"]');
        await page.waitForFunction(() => document.querySelector("#picture")?.dataset.frame !== undefined);
        assert.equal(await page.inputValue("#lesson"), "sunskip");
        assert.match(await page.inputValue("#editor"), /lantern\.action_prompt/);
        await page.click("#starter-cli summary");
        assert.equal(await page.locator("#starter-cli pre code").textContent(),
            "rustv1 new --lantern --template sunskip --with-demo my-sunskip &&\n" +
            "rustv1 web --playground --replay my-sunskip/demo.json my-sunskip -o my-sunskip/game.html");
        assert.ok(await page.isVisible("#copy-starter"));
        await page.click("#starter-cli summary");
        await sketchExamples(page, url);
        await page.goto(url + "#home");
        await page.waitForSelector(".landscape img");
        await page.keyboard.press("/");
        await page.fill("#query", "regex.replace_records");
        await page.keyboard.press("Enter");
        await page.waitForSelector(".api-item.highlighted");
        assert.match(await page.textContent(".highlighted"), /use std regex/);
        await page.selectOption("#group", "native");
        const bytes = page.locator('[id="api-native.equal_ascii_case"]');
        assert.match(await bytes.textContent(), /native\.equal_ascii_case\(native\.View left, native\.View right\) -> bool/);
        await bytes.click();
        await page.waitForSelector('[id="api-native.equal_ascii_case"].highlighted');
        assert.match(await bytes.textContent(), /use native;/);
        assert.equal(await bytes.locator(".api-guide-link").getAttribute("href"), "#api/native");
        await page.check("#web-only");
        assert.equal(await page.locator(".api-item").count(), 0);
        await page.uncheck("#web-only");
        await page.selectOption("#group", "hash");
        await page.fill("#api-search", "hash.blake3(");
        assert.equal(await page.locator(".api-item").count(), 1);
        assert.match(await page.textContent(".signature"), /hash.blake3\(\) -> hash.Blake3/);
        await page.fill("#api-search", "");
        await page.check("#web-only");
        assert.equal(await page.locator('[id="api-hash.pool"]').count(), 0);
        assert.match(await page.textContent('[id="api-hash.update"]'), /hash.update\(hash.Blake3 state, bytes bytes\) -> hash.Blake3/);
        await page.selectOption("#group", "qr");
        assert.equal(await page.locator('[id="api-qr.encode"]').count(), 1);
        await page.selectOption("#group", "color");
        assert.equal(await page.locator('[id="api-color.gradient"]').count(), 1);
        assert.equal(await page.locator('[id="api-color.distinct"]').count(), 0);
        await page.selectOption("#group", "sdl");
        assert.match(await page.textContent('[id="api-sdl.read_int"]'),
            /sdl\.read_int\(sdl\.Stream stream, text format\) -> result<i64>/);
        await apiReference(page, url);
        await page.click("#theme");
        assert.equal(await page.locator("html").getAttribute("data-theme"), "dark");
        await page.goto(url + "#guide/getting-started");
        await page.click(".code-tools a");
        await wait();
        assert.equal(await page.textContent("#console"), "Hello, RustV\n");
        await page.fill("#editor", 'fn main() { print("Hello, Lantern"); }');
        await page.keyboard.press("Control+Enter");
        await wait();
        assert.match(await page.textContent("#feedback"), /complete/);
        await page.click("[data-view=rust]");
        assert.match(await page.textContent("#rust"), /pub async fn rv_main/);
        const download = page.waitForEvent("download");
        await page.click("#download");
        assert.equal((await download).suggestedFilename(), "main.rv");
        await page.click("#reset");
        await wait();
        assert.equal(await page.textContent("#console"), "Hello, RustV\n");
        await page.click("#reset");
        assert.match(await page.inputValue("#editor"), /Lantern/);
        await page.fill("#editor", 'fn main() {\n    let answer = 1;\n    answer = 2;\n}');
        await page.click("#run");
        await page.waitForSelector(".jump");
        assert.match(await page.textContent("#console"), /main.rv:3:/);
        await page.click(".jump");
        assert.equal(await page.evaluate(() => document.activeElement.id), "editor");
        // A write in a browser only prepares a save button. No automatic downloads.
        const automatic = [];
        const capture = item => automatic.push(item.suggestedFilename());
        page.on("download", capture);
        await page.fill("#editor", 'fn main() { write_bytes("dir/out.bin", hex"00ff807f"); }');
        await page.click("#run");
        await page.waitForSelector("#save-file:visible");
        assert.equal(await page.textContent("#save-file"), "Save out.bin");
        assert.deepEqual(automatic, []);
        page.off("download", capture);
        const saving = page.waitForEvent("download");
        await page.click("#save-file");
        const result = await saving;
        assert.equal(result.suggestedFilename(), "out.bin");
        assert.deepEqual(fs.readFileSync(await result.path()), Buffer.from([0, 255, 128, 127]));
        await page.fill("#editor", 'fn main() { print("fresh"); }');
        assert.ok(await page.isHidden("#save-file"));
        await page.click("#run");
        await wait();
        assert.ok(await page.isHidden("#save-file"));
        for (const [raw, safe] of [
            ["../sub/🐚.wav", "🐚.wav"], ["z:\\unsafe\\file.html", "file.html.bin"],
            ["../..", "rustv-output.bin"], ["con.txt", "_con.txt"], ["x\u202egnp.exe", "x_gnp.exe.bin"],
            ["a".repeat(241), "rustv-output.bin"], ["a\tb:.csv", "a_b_.csv"]
        ]) assert.equal(await page.evaluate(text => outputName(text), raw), safe);
        await page.selectOption("#lesson", "checkpoint");
        await page.waitForFunction(() => document.getElementById("console")?.textContent.includes("Score 1234"));
        const checkpoint = async hex => {
            const ready = page.waitForEvent("download");
            await page.click("#save-file");
            const file = await ready;
            assert.equal(file.suggestedFilename(), "checkpoint.bin");
            assert.equal(fs.readFileSync(await file.path()).toString("hex"), hex);
        };
        await checkpoint("52560304d2faff");
        await page.fill("#editor", (await page.inputValue("#editor")).replace("score = 1234", "score = 2048"));
        await page.click("#run");
        await page.waitForFunction(() => document.getElementById("console")?.textContent.includes("Score 2048"));
        assert.match(await page.textContent("#feedback"), /complete/);
        await checkpoint("5256030800faff");
        await page.selectOption("#lesson", "harbor");
        const harbor = async (reverse, reference) => {
            await page.waitForFunction(direction =>
                document.getElementById("console")?.textContent.includes(direction),
                reverse ? "Right then left" : "Left then right");
            const ready = page.waitForEvent("download");
            await page.click("#save-file");
            const file = await ready;
            assert.equal(file.suggestedFilename(), "harbor.wav");
            const wav = fs.readFileSync(await file.path());
            assert.equal(wav.length, 128044);
            assert.equal(wav.toString("ascii", 0, 4), "RIFF");
            assert.equal(wav.readUInt16LE(22), 2);
            assert.equal(wav.readUInt32LE(24), 32000);
            assert.equal(wav.readUInt16LE(34), 16);
            assert.equal(wav.readUInt32LE(40), 128000);
            const call = Buffer.alloc(32000);
            for (let frame = 0; frame < 32000; frame++) {
                const side = Number((frame >= 16000) !== reverse);
                const offset = 44 + 4 * frame;
                const sample = wav.readInt16LE(offset + 2 * side);
                assert.equal(wav.readInt16LE(offset + 2 * (1 - side)), 0);
                if (frame < 16000) call.writeInt16LE(sample, frame * 2);
                else assert.equal(sample, call.readInt16LE((frame - 16000) * 2));
            }
            assert(call.some(value => value !== 0));
            if (reference) assert.deepEqual(call, reference);
            return call;
        };
        const left = await harbor(false);
        await page.fill("#editor", (await page.inputValue("#editor")).replace("reverse = false", "reverse = true"));
        await page.click("#run");
        await harbor(true, left);
        assert.match(await page.textContent("#feedback"), /complete/);
        const fragment = await page.evaluate(() => encodeDraft({source: 'fn main(){print("雪");}', args: "", stdin: ""}));
        await page.goto(url + "#play/hello/" + fragment);
        await page.waitForFunction(() => document.getElementById("editor")?.value.includes("雪"));
        assert.match(await page.textContent("#console"), /Press Run/);
        await page.click("#run");
        await wait();
        assert.equal(await page.textContent("#console"), "雪\n");
        await page.selectOption("#lesson", "route");
        await page.waitForFunction(() => document.getElementById("console")?.textContent === "wait\nright\nride\nwalk\n");
        await page.fill("#editor", (await page.inputValue("#editor")).replace("> 80", "> 100"));
        await page.click("#run");
        await wait();
        assert.equal(await page.textContent("#console"), "wait\nright\nwalk\nwalk\n");
        await page.selectOption("#lesson", "words");
        await page.waitForFunction(() => document.getElementById("console")?.textContent.startsWith("apple,1"));
        await page.fill("#args", '"lime plum lime plum"');
        await page.click("#run");
        await wait();
        assert.equal(await page.textContent("#console"), "lime,2\nplum,2\n");
        await page.selectOption("#lesson", "draw");
        await page.waitForSelector("#picture:visible");
        await page.waitForFunction(() => document.getElementById("drawing-info")?.textContent.includes("256"));
        const pixel = await page.evaluate(() =>
            Array.from(document.getElementById("picture").getContext("2d").getImageData(160, 32, 1, 1).data));
        assert.deepEqual(pixel, [255, 177, 102, 255]);
        await saveFrame(page, "draw");
        await require("./drawing_player.cjs").playground(page);
        await page.selectOption("#lesson", "loop");
        await require("./loop_browser.cjs")(page);
        await page.selectOption("#lesson", "lightkeeper");
        await page.waitForFunction(() => document.getElementById("console")?.textContent === "255\n");
        assert.equal(await page.locator("#picture").evaluate(canvas => canvas.width), 384);
        const stamp = await page.inputValue("#editor");
        // Perform the same single-word edit as a reader, leaving the
        // surrounding program, scroll position and undo history intact.
        const mark = stamp.indexOf('light(sky, "add")');
        assert.ok(mark >= 0);
        await page.locator("#editor").evaluate((editor, start) => {
            editor.focus();
            editor.setSelectionRange(start, start + 3);
        }, mark + 'light(sky, "'.length);
        await page.keyboard.insertText("none");
        assert.equal(await page.inputValue("#editor"), stamp.replace('light(sky, "add")', 'light(sky, "none")'));
        await page.click("#run");
        await wait();
        assert.equal(await page.textContent("#console"), "96\n");
        assert.match(await page.textContent("#feedback"), /complete/);
        await page.selectOption("#lesson", "swatches");
        await page.waitForFunction(() => document.getElementById("drawing-info")?.textContent.includes("420"));
        const middle = await page.evaluate(() =>
            Array.from(document.getElementById("picture").getContext("2d").getImageData(200, 32, 1, 1).data));
        assert.deepEqual(middle, [50, 215, 180, 255]);
        await page.selectOption("#lesson", "symbol");
        await page.waitForFunction(() => document.getElementById("drawing-info")?.textContent.includes("174"));
        assert.equal(await page.textContent("#console"), "Hello, RustV\n");
        await page.selectOption("#lesson", "flags");
        await page.waitForFunction(() => document.getElementById("console")?.textContent.includes("Hello Sam"));
        await page.fill("#args", "--times 3 Ada");
        await page.click("#run");
        await wait();
        assert.equal(await page.textContent("#console"), "Hello Ada\n".repeat(3));
        await page.fill("#args", "--help");
        await page.click("#run");
        await wait();
        assert.match(await page.textContent("#console"), /Usage: greet/);
        await livePrograms(page);
        await page.click("#menu-button");
        await page.click("a[data-tab=guide]");
        await page.waitForSelector(".drawer");
        for (const route of ["home", "guide/language", "guide/standard", "guide/cli", "play/draw", "api",
            "api/archive.create", "api/lantern.ProjectedTriangleHit", "api/engine",
            "source/examples/lantern/postcard.rv"]) {
            await page.goto(url + "#" + route);
            await page.waitForTimeout(90);
            assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), route);
        }
        for (const route of Array(3).fill(["draw", "csv", "config", "captures", "json", "symbol", "swatches", "checksum"]).flat()) {
            await page.goto(url + "#play/" + route);
            await page.waitForFunction(id => document.getElementById("lesson")?.value === id, route);
        }
        await wait();
        assert.equal(await page.textContent("#console"), "6437b3ac\n");
        // Terminate a live run before it can deliver a message. A fresh
        // worker must accept the next program without restoring old output.
        await page.fill("#editor", "fn main() { while true {} }");
        await page.evaluate(async () => {
            const run = document.getElementById("run");
            run.click();
            await Promise.resolve();
            run.click();
        });
        assert.equal(await page.textContent("#status"), "Run stopped");
        await page.fill("#editor", 'fn main() { print("fresh"); }');
        await page.click("#run");
        await wait();
        assert.equal(await page.textContent("#console"), "fresh\n");
        assert.deepEqual(errors, []);
        assert.deepEqual(external, []);
        console.log(name, url.startsWith("file") ? "offline" : "nested base path", "passed");
    } finally { await browser.close(); }
}

(async () => {
    await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
    const url = "http://127.0.0.1:" + server.address().port + "/RustV/";
    try {
        for (const [type, name] of [[chromium, "Chromium"], [firefox, "Firefox"]]) {
            await checks(type, name, offline);
            await checks(type, name, url);
        }
    } finally { server.close(); }
})().catch(error => { console.error(error); process.exitCode = 1; });
