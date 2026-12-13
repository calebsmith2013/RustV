// Load, edit, export, reopen and compile actual local projects with Playwright.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const {execFileSync} = require("node:child_process");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const root = path.join(__dirname, ".."), site = path.join(root, "build/site/index.html");
const compiler = path.join(path.resolve(process.argv[2] || "build/lantern-local"), "rustv1");
const file = pathToFileURL(site).href;
const title = "CLOUD POST";
const source = fs.readFileSync(path.join(root, "docs/tutorials/ferry.rv"), "utf8");

async function test(engine, name) {
    const folder = fs.mkdtempSync(path.join(os.tmpdir(), "RustV draft "));
    const browser = await engine.launch({headless: true});
    try {
        const ctx = await browser.newContext({offline: true, viewport: {width: 360, height: 740}});
        const page = await ctx.newPage();
        const errors = [];
        ctx.on("page", app => app.on("pageerror", err => errors.push(err.message)));
        page.on("pageerror", err => errors.push(err.message));
        ctx.on("request", req => {
            if (!/^(file:|blob:|data:)/.test(req.url())) errors.push(req.url());
        });
        page.setDefaultTimeout(15000);
        await page.addInitScript(() => {
            const start = AudioBufferSourceNode.prototype.start;
            window.samples = [];
            AudioBufferSourceNode.prototype.start = function(...args) {
                if (this.buffer) window.samples.push(this.buffer.duration);
                return start.apply(this, args);
            };
        });
        const download = async (app, selector) => {
            const saving = app.waitForEvent("download");
            await app.click(selector);
            const result = await saving;
            return fs.readFileSync(await result.path());
        };
        const status = prefix => page.waitForFunction(value =>
            document.getElementById("status")?.textContent.startsWith(value), prefix);
        const upload = async (name, text) => page.setInputFiles("#attachments",
            {name, mimeType: "text/plain", buffer: Buffer.from(text)});
        await page.goto(file + "#play/ferry");
        await status("Playing");
        await page.click("#open-files");
        assert.equal(await page.locator(".asset-row").count(), 3);
        assert.equal(await page.locator(".asset-icon img").evaluate(img => img.naturalWidth), 28);
        assert.ok(await page.locator("#project-files").evaluate(dialog =>
            dialog.scrollWidth <= dialog.clientWidth && dialog.scrollHeight <= dialog.clientHeight + 1));
        await page.getByText("Listen", {exact: true}).click();
        await page.waitForFunction(() => window.samples.some(n => Math.abs(n - 0.5) < 0.001));
        await page.getByText("Edit text", {exact: true}).click();
        const sign = page.getByLabel("Contents of ferry/greeting.txt");
        assert.equal(await sign.inputValue(), "STAR FERRY");
        await sign.fill(title);
        await page.getByText("Save text", {exact: true}).click();
        await upload("MAIN.RV", "do not overwrite");
        await page.waitForSelector("#file-status.file-error");
        assert.match(await page.textContent("#file-status"), /conflict/);
        await upload("too-big.bin", Buffer.alloc(131073));
        await page.waitForFunction(() => document.getElementById("file-status").textContent.includes("128 KiB"));
        await upload("greeting.txt", "horizons");
        await page.waitForSelector(".asset-row:nth-child(4)");
        const row = page.locator(".asset-row").last();
        await row.locator(".rename-file").click();
        await row.locator("input").fill("../outside");
        await row.locator(".rename-file").click();
        await page.waitForSelector("#file-status.file-error");
        await row.locator("input").fill("notes/été 雪.txt");
        await row.locator(".rename-file").click();
        await page.waitForSelector(".asset-row:nth-child(4) strong");
        await page.click("#files-done");
        const snapshot = await download(page, "#download");
        const archive = path.join(folder, "assets.zip");
        fs.writeFileSync(archive, snapshot);
        // Check this with an unrelated reader. Inspect names before writing.
        execFileSync("python3", ["-c", [
            "import zipfile,sys,pathlib",
            "z=zipfile.ZipFile(sys.argv[1])",
            "assert z.testzip() is None",
            "assert z.namelist()==['main.rv','ferry/boat.png','ferry/horn.wav','ferry/greeting.txt','notes/été 雪.txt']",
            "assert z.read('ferry/greeting.txt')==b'CLOUD POST'",
            "assert z.read('notes/été 雪.txt')==b'horizons'",
            "z.extractall(sys.argv[2])",
        ].join("\n"), archive, folder]);
        assert.equal(fs.readFileSync(path.join(folder, "main.rv"), "utf8"), source);
        await page.click("#share");
        await page.waitForFunction(() => document.getElementById("notification").textContent.includes("custom files"));
        await page.click("#run");
        await status("Playing");
        await page.click("#export-game");
        const html = await download(page, "#save-html");
        const target = path.join(folder, "my game.html");
        fs.writeFileSync(target, html);
        const game = await ctx.newPage();
        await game.goto(pathToFileURL(target).href);
        await game.waitForSelector("#picture[data-frame]");
        assert.equal(await game.textContent("#source"), "Save RustV project");
        assert.ok(snapshot.equals(await download(game, "#source")));
        assert.equal(await game.textContent("#output"), "150");
        await game.close();

        // Opening a project changes the draft. No imported source runs
        // until an explicit Run. An invalid ZIP leaves the draft unchanged.
        await page.selectOption("#lesson", "symbol");
        await status("Exit 0");
        const earlier = await page.inputValue("#editor");
        await page.click("#open-files");
        assert.equal(await page.locator(".asset-row").count(), 0);
        const broken = Buffer.from(snapshot);
        broken[broken.indexOf(Buffer.from(title))] ^= 1;
        await page.setInputFiles("#project-zip", {name: "broken.zip", mimeType: "application/zip", buffer: broken});
        await page.waitForSelector("#file-status.file-error");
        assert.equal(await page.inputValue("#editor"), earlier);
        await page.setInputFiles("#project-zip", archive);
        await status("Project opened");
        assert.equal(await page.inputValue("#editor"), source);
        assert.ok(snapshot.equals(await download(page, "#download")));
        await page.click("#reset");
        assert.equal(await page.inputValue("#editor"), earlier);
        await page.click("#open-files");
        await page.setInputFiles("#project-zip", archive);
        await status("Project opened");
        await page.click("#run");
        await status("Playing");
        await page.fill("#editor", "fn main() { print(); }");
        await page.locator("#editor").evaluate(e => e.setSelectionRange(18, 18));
        await page.click("#open-files");
        await row.getByText("Insert text", {exact: true}).click();
        assert.equal(await page.inputValue("#editor"), 'fn main() { print(embed_text("notes/été 雪.txt")); }');
        await page.click("#run");
        await status("Exit 0");
        assert.equal(await page.textContent("#console"), "horizons\n");
        // Insert a ready-to-use sprite expression. Check file content,
        // a Lantern alias and the exact colors of a padded RLE4 literal.
        const art = 'use lantern as art;\nfn main() -> result<unit> {\n    let tile = ;\n' +
            '    let page = art.frame(5, 2)?;\n    return art.blit(page, tile, 0.0, 0.0, 5, 2);\n}';
        const compressed = Buffer.from("424d52000000000000004600000028000000050000000200000001000400020000000c0000000000000000000000040000000000000038220c6344c3ff63cfe52063543dfa6305120000000501232fee0001", "hex");
        const pixels = "0c2238ffffc344ff20e5cffffa3d54ff20e5cfffffc344ff20e5cfffffc344ff20e5cfffffc344ff";
        async function rgba(canvas) {
            const bytes = await canvas.evaluate(c => Array.from(c.getContext("2d")
                .getImageData(0, 0, c.width, c.height).data));
            return Buffer.from(bytes).toString("hex");
        }
        await page.fill("#editor", art);
        await page.locator("#editor").evaluate(e => {
            const at = e.value.indexOf("= ;") + 2;
            e.setSelectionRange(at, at);
        });
        await page.click("#open-files");
        const png = page.locator(".asset-row").first();
        assert.equal(await png.getByText("Insert sprite").getAttribute("title"),
            'art.decode_sprite(embed_bytes("ferry/boat.png"))?');
        await upload("run.bmp", compressed);
        const bmp = page.locator(".asset-row").filter({hasText: "run.bmp"});
        await bmp.getByText("Insert sprite").waitFor();
        assert.match(await bmp.textContent(".asset-info"), /5 × 2/);
        assert.equal(await rgba(bmp.locator("canvas")), pixels);
        assert.ok(await page.locator("#project-files").evaluate(d => d.scrollWidth <= d.clientWidth));
        await bmp.getByText("Insert sprite").click();
        assert.equal(await page.inputValue("#editor"),
            art.replace("= ;", '= art.decode_sprite(embed_bytes("run.bmp"))?;'));
        await page.click("#run");
        await page.waitForFunction(() => document.querySelector("#picture").width === 5);
        assert.equal(await rgba(page.locator("#picture")), pixels);

        await page.click("#open-files");
        await upload("one.qoi", Buffer.from("716f696600000001000000010400ff11ddccff0000000000000001", "hex"));
        const qoi = page.locator(".asset-row").filter({hasText: "one.qoi"});
        await qoi.getByText("Insert sprite").waitFor();
        assert.equal(await rgba(qoi.locator("canvas")), "11ddccff");
        await upload("cut.bmp", compressed.subarray(0, 68));
        const bad = page.locator(".asset-row").filter({hasText: "cut.bmp"});
        await bad.getByText(/Cannot preview/).waitFor();
        assert.equal(await bad.getByText("Insert sprite").count(), 0);
        await page.click("#files-done");
        assert.deepEqual(errors, []);

        const env = {...process.env, SDL_VIDEO_DRIVER: "unavailable", SDL_AUDIO_DRIVER: "unavailable"};
        if (fs.existsSync(path.join(path.dirname(compiler), "backend"))) env.PATH = "";
        const output = execFileSync(compiler, ["preview", folder, "-o", path.join(folder, "cloud.png")],
            {cwd: folder, env, timeout: 90000});
        assert.equal(output.toString(), "150\n");
        assert.ok(!fs.readFileSync(path.join(folder, "cloud.png")).equals(
            fs.readFileSync(path.join(root, "docs/assets/star-ferry.png"))));
        console.log(name, "opened, edited, played, exported, recovered and compiled a local project");
    } finally {
        await browser.close();
        fs.rmSync(folder, {recursive: true, force: true});
    }
}

(async () => {
    await test(chromium, "Chromium");
    await test(firefox, "Firefox");
})().catch(error => { console.error(error); process.exitCode = 1; });
