// SPDX-License-Identifier: GPL-3.0-only
// Exercise multiple files through the same worker, ZIP and HTML that users get.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const {execFileSync} = require("node:child_process");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const ROOT = path.resolve(__dirname, "..");
const sdk = path.resolve(process.argv[2] || path.join(ROOT, "build"));
const compiler = path.join(sdk, process.platform === "win32" ? "rustv1.exe" : "rustv1");
const manual = process.env.RUSTV_DOCS || path.join(ROOT, "build/site");
const entry = 'use std text as lib;\nfn main() { print(lib.ascii_lower(label(21))); }\n';
const helper = 'use std seq as lib;\nfn label(int n) -> text {\n    return "SCORE " + int_text(option_unwrap_or(lib.reduce([n, n], |a,b| a + b), 0));\n}\n';
const file = "logic/score.rv";

async function check(engine, width) {
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "RustV editor "));
    const browser = await engine.launch({headless:true});
    const errors = [];
    try {
        const context = await browser.newContext({offline:true, viewport:{width,height:800}});
        const page = await context.newPage();
        page.setDefaultTimeout(30000);
        page.on("pageerror", e => errors.push(e.message));
        await page.goto(pathToFileURL(path.join(manual, "index.html")).href + "#play/hello");
        await page.waitForFunction(() => document.querySelector("#console")?.textContent.includes("Hello, RustV"));
        await page.fill("#editor", entry);
        await page.click("#open-files");
        await page.fill("#source-name", file);
        await page.click("#add-source button");
        await page.waitForFunction(f=>document.querySelector("#source-label").textContent === f,file);
        assert.equal(await page.inputValue("#editor"), "");
        await page.fill("#editor", 'use lantern;\nconst SKY = 0x3588dd;\n');
        await page.click("#open-sprites");
        assert.ok((await page.textContent("#sprite-info")).includes(file));
        await page.click("#sprite-cancel");
        await page.locator("#editor").evaluate(el => el.setSelectionRange(4, 11));
        await page.click("#open-tiles");
        assert.ok((await page.textContent("#tile-info")).includes(file));
        await page.click("#tile-apply");
        assert.match(await page.inputValue("#editor"), /fn landscape\(\) -> result<lantern\.TileMap>/);
        await page.click("#reset");
        assert.equal(await page.textContent("#source-label"), file);
        assert.deepEqual(await page.locator("#editor").evaluate(el => [el.selectionStart, el.selectionEnd]), [4, 11]);
        assert.equal(await page.inputValue("#editor"), 'use lantern;\nconst SKY = 0x3588dd;\n');
        await page.click("#open-tune");
        assert.equal(await page.textContent("#tune-file"), file);
        await page.click("#tune-cancel");
        const long = "// " + "é".repeat(16500);
        await page.fill("#editor", long);
        await page.click("#reset");
        await page.click("#reset");
        await page.click("#source-tabs button:last-child");
        assert.equal(await page.inputValue("#editor"), long);
        await page.fill("#editor", helper.replace("[n, n]", "[n, bad_value]"));
        await page.click("#source-tabs button:first-child");
        assert.equal(await page.inputValue("#editor"), entry);
        await page.click("#run");
        await page.waitForSelector("#console .jump");
        assert.match(await page.textContent("#console"), /logic\/score\.rv:3:/);
        await page.click("#console .jump");
        assert.equal(await page.textContent("#source-label"), file);
        await page.fill("#editor", helper);
        await page.click("#run");
        await page.waitForFunction(() => document.querySelector("#console").textContent === "score 42\n");
        await page.click('[data-view="rust"]');
        assert.match(await page.textContent("#rust"), /mod source_1/);
        // An unfinished test must stay editable without breaking the game.
        const testFile = "tests/score.rv", broken = "fn test_score() { unfinished( }";
        await page.click("#open-files");
        await page.fill("#source-name", testFile);
        await page.click("#add-source button");
        await page.waitForFunction(name => document.querySelector("#source-label").textContent === name, testFile);
        await page.fill("#editor", broken);
        await page.click("#run-tests");
        await page.waitForFunction(() => document.querySelector("#console").textContent.includes("tests/score.rv:1:"));
        await page.click("#run");
        await page.waitForFunction(() => document.querySelector("#console").textContent === "score 42\n");
        const pending = page.waitForEvent("download");
        await page.click("#download");
        const archive = path.join(tmp, "project.zip");
        await (await pending).saveAs(archive);
        execFileSync("python3", ["-c", "import zipfile,sys; zipfile.ZipFile(sys.argv[1]).extractall(sys.argv[2])",archive,tmp]);
        assert.equal(fs.readFileSync(path.join(tmp, "main.rv"), "utf8"), entry);
        assert.equal(fs.readFileSync(path.join(tmp, file), "utf8"), helper);
        assert.equal(fs.readFileSync(path.join(tmp, testFile), "utf8"), broken);
        assert.equal(fs.readFileSync(path.join(tmp, "RustV.toml"), "utf8"), '[package]\nsources = ["logic/score.rv"]\n');
        assert.equal(execFileSync(compiler, ["run", tmp], {encoding:"utf8"}).trim(), "score 42");
        await page.click("#reset");
        await page.click("#open-files");
        await page.setInputFiles("#project-zip", archive);
        await page.waitForFunction(() => document.querySelector("#status").textContent === "Project opened");
        await page.click("#source-tabs button:last-child");
        assert.equal(await page.inputValue("#editor"), broken);
        await page.locator("#source-tabs button", {hasText: file}).click();
        assert.equal(await page.inputValue("#editor"), helper);
        // Earlier archives made tests explicit sources. Accept their exact
        // bytes and keep validating the directory and checksums.
        await page.evaluate(async ({entry, helper, file, testFile, broken}) => {
            const text = new TextEncoder();
            const assets = [[file, text.encode(helper)], [testFile, text.encode(broken)]];
            const blob = projectArchive(entry, assets, true);
            const opened = await readProject(blob);
            if (opened.assets.length !== 2 || opened.assets[1][0] !== testFile) throw Error("Lost a previous test");
            const bytes = new Uint8Array(await blob.arrayBuffer());
            bytes[bytes.length - 7] ^= 1;
            try { await readProject(new Blob([bytes])); }
            catch { return; }
            throw Error("Accepted a modified archive");
        }, {entry, helper, file, testFile, broken});
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 1));
        fs.writeFileSync(path.join(tmp, "logic/title.txt"), "Moon garden");
        fs.writeFileSync(path.join(tmp, file), 'fn title() -> text { return embed_text("title.txt"); }\n');
        fs.writeFileSync(path.join(tmp, "main.rv"), 'use lantern;\nfn main() -> result<unit> { print(title()); return lantern.sketch(title(), 16, 16, |frame, event| { lantern.clear(frame, 0x003311); return ok(()); }); }\n');
        const html = path.join(tmp, "play.html");
        execFileSync(compiler, ["web","--playground",tmp,"-o",html]);
        assert.ok(!fs.readFileSync(html, "utf8").includes(tmp));
        await page.goto(pathToFileURL(html).href);
        await page.waitForFunction(() => Number(document.querySelector("canvas")?.dataset.frame)>1);
        assert.deepEqual(errors, []);
        console.log(engine.name(),width,"multi-file execution, error jump, ZIP round trip, native build and offline HTML passed");
    } finally {
        await browser.close();
        fs.rmSync(tmp,{recursive:true,force:true});
    }
}
(async()=>{await check(chromium,1280); await check(firefox,365);})().catch(e=>{console.error(e);process.exitCode=1;});
