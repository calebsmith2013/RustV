// SPDX-License-Identifier: GPL-3.0-only
// Compare ordinary RustV programs in the offline interpreter, native driver
// and compiled WebAssembly. Pass --browser to exercise the exported UI too.
"use strict";
const assert = require("node:assert/strict");
const cp = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {compiledProgram} = require("../../web/worker.js");
const {createRunner} = require("../../build/worker.cjs");
const compiler = path.resolve(process.argv[2]);
const compiled = process.argv.includes("--compiled");
const work = fs.mkdtempSync(path.join(os.tmpdir(), "console export "));
const pageFile = path.join(work, "report.html");
const io = path.join(__dirname, "../programs/runtime/console_io.rv");
const fixture = path.join(__dirname, "../programs/language/portable_language.rv");
const marker = "</script><script>window.injected=true</script>";
const args = ["two words", "", "雪", marker];
const limitArg = "a".repeat(8192), limitInput = "雪".repeat(8192);
const binary = new WebAssembly.Module(fs.readFileSync(path.join(__dirname, "../../build/rustv-frontend.wasm")));
const source = file => fs.readFileSync(file, "utf8");
const driver = (...args) => cp.execFileSync(compiler, args, {cwd: work, encoding: "utf8", timeout: 180000});
const variants = compiled ? ["--console"] : ["--console", "--playground"];
const decode = value => Buffer.from(value, "base64").toString("utf8");

function runCases(file, cases) {
    const code = source(file);
    const executable = path.join(work, process.platform === "win32" ? "app.exe" : "app");
    driver("build", file, "-o", executable);
    let web;
    if (compiled) {
        driver("web", "--console", file, "-o", "report.wasm");
        const bytes = fs.readFileSync(path.join(work, "report.wasm"));
        require("./web_messages.cjs")(bytes, false);
        web = compiledProgram(bytes);
    }
    for (const [args, stdin, stdout, stderr, status] of cases) {
        const expected = {stdout, stderr, status};
        const compare = result => {
            const {stdout, stderr, status} = result;
            assert.deepEqual({stdout, stderr, status}, expected, result.error || JSON.stringify(result).slice(0, 300));
            assert.equal(result.frame, undefined);
        };
        compare(cp.spawnSync(executable, args, {input: stdin, cwd: work, encoding: "utf8", timeout: 30000}));
        compare(createRunner()({binary, source: code, args, stdin}));
        if (web) compare(web({args, stdin}));
    }
    if (web) {
        assert.match(web({args: new Array(257).fill("x")}).error, /256 arguments/);
        assert.match(web({args: [], stdin: "雪".repeat(11000)}).error, /32 KiB/);
        // One empty argument adds exactly one separator to the full input.
        assert.match(web({args: [limitArg, ""], stdin: limitInput}).error, /32 KiB/);
        assert.match(web({args: [], record: true}).error, /no input to record/);
        if (file === io) {
            const attachment = "🍵".repeat(2097152);
            assert.equal(web({stdin: {file: attachment}}).status, 0);
            assert.match(web({stdin: {file: attachment + "x"}}).error, /8 MiB/);
            const input = "🍵".repeat(8193);
            const result = web({args: ["a"], stdin: {file: input + "\r\n\ny"}});
            assert.equal(result.stdout, "arguments a\n01 " + input + "\n02 \n03 y\n");
            assert.equal(web({stdin: {file: ""}}).stderr, "read 0\n");
            assert.match(web({args: new Array(257).fill(""), stdin: {file: ""}}).error, /256 arguments/);
        }
        // Re-run the first valid input after a failed launch. Its streams and
        // exit code must be independent of the previous calls.
        const [args, stdin, stdout, stderr, status] = cases[0];
        const rerun = web({args, stdin});
        assert.deepEqual([rerun.stdout, rerun.stderr, rerun.status], [stdout, stderr, status]);
    }
}

// Supply arbitrary bytes directly after the console options. Check
// leading whitespace, embedded NUL, malformed text and a reused instance.
function checkBinaryInput(binary) {
    const wasm = new WebAssembly.Instance(new WebAssembly.Module(binary)).exports;
    function launch(input, mode = "input-bytes", stdin = {bytes: input.length}) {
        const header = Buffer.from(JSON.stringify({stdin, args: [mode]}));
        const offset = wasm.reserve(header.length + input.length);
        assert.ok(offset);
        new Uint8Array(wasm.memory.buffer, offset, header.length).set(header);
        new Uint8Array(wasm.memory.buffer, offset + header.length, input.length).set(input);
        const size = wasm.start();
        const reply = JSON.parse(Buffer.from(wasm.memory.buffer, wasm.message(), size).toString());
        if (reply.file) {
            reply.data = Buffer.from(new Uint8Array(wasm.memory.buffer, wasm.file_bytes(), reply.file[1]));
        }
        return reply;
    }
    const empty = Buffer.alloc(0);
    const file = Buffer.from([0x20, 0x0a, 0x00, 0xff, 0x7d, 0x7b, 0x09]);
    for (const bytes of [empty, file, Buffer.alloc(8388608, 255)]) {
        const reply = launch(bytes);
        assert.equal(reply.status, 0, reply.error);
        assert.deepEqual(reply.data, bytes);
    }
    assert.match(launch(Buffer.alloc(8388609)).error, /8 MiB/);
    assert.match(launch(file, undefined, {bytes: 1}).error, /length/);
    assert.match(launch(file, undefined, {bytes: 8}).error, /length/);
    assert.match(launch(empty, undefined, {file: "", bytes: 0}).error, /either/);
    assert.match(launch(file, undefined, "").error, /trailing/);
    const first = launch(Buffer.from([0, 65, 13, 10, 255, 0, 10, 32]), "input-mixed");
    assert.equal(first.stdout, "00\nA\n");
    assert.deepEqual(first.data, Buffer.from([255, 0, 10]));
    for (const request of [
        launch(Buffer.from("λ\n1234"), "input-mixed"),
        launch(empty, "input-mixed", "λ\n1234"),
        launch(empty, "input-mixed", {file: "λ\n1234"}),
    ]) {
        assert.equal(request.stdout, "ce\ninvalid line\n");
        assert.deepEqual(request.data, Buffer.from("123"));
    }
    assert.deepEqual(launch(file).data, file);
}

// Exercise the actual wasm buffers and the same instance after failures.
function checkWorkerLimits() {
    const file = path.join(__dirname, "../programs/runtime/worker_limits.rv");
    driver("web", "--console", file, "-o", "limits.wasm");
    const bytes = fs.readFileSync(path.join(work, "limits.wasm"));
    checkBinaryInput(bytes);
    const run = compiledProgram(bytes);
    const start = (...args) => run({args, stdin: ""});
    const full = start("full");
    assert.equal(full.status, 0, full.error);
    assert.equal(full.stdout, "λ".repeat(32766));
    assert.equal(full.stderr, "猫\n");
    const spill = start("spill");
    assert.equal(spill.stdout, "猫".repeat(21845));
    assert.equal(spill.stderr, "[output limit reached]\n");
    const newline = start("newline");
    assert.equal(newline.stdout, "a".repeat(65533) + "[output limit reached]\n");
    assert.equal(newline.stderr, "");
    const leaf = "🍵".repeat(60);
    for (const [arg, wanted] of [["a\\temp/" + leaf, leaf], [leaf + "x", "rustv-output.bin"],
                               ["dir/..", "rustv-output.bin"], ["x\ny", "rustv-output.bin"],
                               ["folder\\", "rustv-output.bin"], ["", "rustv-output.bin"]]) {
        const offered = start(arg);
        assert.equal(offered.status, 0, offered.error);
        assert.equal(offered.file.name, wanted);
        assert.deepEqual([...offered.file.data], [0, 128, 255]);
    }
    const recover = start("recover");
    assert.equal(recover.status, 0, recover.error);
    assert.match(recover.stdout, /8 MiB/);
    assert.equal(recover.file.name, "first.bin");
    assert.deepEqual([...recover.file.data], [255]);
    const edge = start("edge");
    assert.equal(edge.status, 0, edge.error);
    assert.equal(edge.stdout, "saved\n");
    assert.equal(edge.file.name, "next.bin");
    assert.equal(edge.file.data.length, 8388608);
    assert.equal(edge.file.data.at(-1), 102);
    const exact = start("size");
    assert.equal(exact.status, 0, exact.error);
    assert.equal(exact.file.data.length, 8388608);
    assert.equal(exact.file.data.at(-1), 102);
    const failed = start("oversized");
    assert.match(failed.error, /8 MiB/);
    assert.equal(failed.file, undefined);
    const next = run({stdin: "\n".repeat(32768)});
    assert.equal(next.stdout, "32768\n");
    assert.equal(next.file, undefined);
    assert.equal(next.stderr, "");
    assert.equal(next.status, 0);
    assert.equal(start().stdout, "0\n");
}

function packageImports() {
    const app = path.join(work, "packages");
    for (const [name, n] of [["east", 10], ["west", 20]]) {
        fs.mkdirSync(path.join(app, name), {recursive: true});
        fs.writeFileSync(path.join(app, name, "lib.rv"), `module config;
pub struct Settings(int n);
fn parse() -> int { ${n} }
pub fn read() -> Settings { Settings(parse()) }
`);
    }
    fs.writeFileSync(path.join(app, "RustV.toml"), '[dependencies]\neast="east"\nwest="west"\n');
    fs.writeFileSync(path.join(app, "main.rv"), `use local east.config;
use local west.config as west;
fn main() {
    let a = config.read();
    let b = west.read();
    print(int_text(a.n + b.n));
}
`);
    driver("web", ...variants, app, "-o", pageFile);
    const options = JSON.parse(/^const RUSTV_INPUT = (.+);$/m.exec(source(pageFile))[1]);
    const result = compiled ? compiledProgram(Buffer.from(/^const RUSTV_GAME = "(.+)";$/m.exec(source(pageFile))[1], "base64"))({args: [], stdin: ""})
        : createRunner()({binary, source: decode(options.source), args: [], stdin: "",
            assets: options.files.map(([k, v]) => [decode(k), Buffer.from(v, "base64")])});
    assert.equal(result.stdout, "30\n", result.error);
    assert.equal(result.status, 0);
}

function checkExport() {
    driver("web", ...variants, io, "-o", pageFile, "--", ...args);
    const html = source(pageFile);
    assert.equal(html.toLowerCase().split("</script").length, 2);
    assert.ok(!html.includes(marker) && !html.includes(work));
    const options = JSON.parse(/^const RUSTV_INPUT = (.+);$/m.exec(html)[1]);
    assert.equal(options.console, true);
    assert.deepEqual(options.args.map(decode), args);
    if (compiled) assert.equal(options.source, undefined);
    else assert.equal(decode(options.source), source(io));
    const reject = (args, pattern) => {
        const result = cp.spawnSync(compiler, ["web", ...variants, "-o", pageFile, ...args],
            {cwd: work, encoding: "utf8", timeout: 60000});
        assert.ok(result.status, result.stderr);
        assert.match(result.stderr, pattern);
        assert.equal(source(pageFile), html);
    };
    reject(["--console", io], /duplicate --console/);
    reject([io, "--controls", "test"], /cannot be combined/);
    reject([io, "--replay", "unused"], /cannot be combined/);
    reject([path.join(__dirname, "../programs/storage/storage_game.rv")], /omit --console/);
    reject([io, "--", ...new Array(257).fill("x")], /256 arguments/);
    assert.deepEqual(fs.readdirSync(work).filter(name => name.startsWith(".rustv-")), []);
}

async function checkEditor(page) {
    const editor = pathToFileURL(path.join(__dirname, "../../build/site/index.html")).href;
    await page.goto(editor + "#play/words");
    await page.waitForFunction(() => document.querySelector("#console")?.textContent.startsWith("apple,1"));
    await page.fill("#editor", source(io));
    await page.fill("#args", '"two words" second');
    await page.fill("#stdin", "雪\n\nend");
    assert.ok(await page.isHidden("#export-game"));
    await page.click("#run");
    await page.getByRole("button", {name: "Export HTML console"}).click();
    assert.ok(await page.isHidden("#game-hint") && await page.isHidden("#export-replay"));
    assert.equal(await page.textContent("#web-command"), "rustv web --console");
    const ready = page.waitForEvent("download");
    await page.click("#save-html");
    const saved = path.join(work, "from editor.html");
    await (await ready).saveAs(saved);
    await page.fill("#args", "changed");
    assert.ok(await page.isHidden("#export-game"));
    await page.goto(pathToFileURL(saved).href);
    await page.waitForFunction(() => document.querySelector("#status").textContent === "Exit code 0");
    assert.equal(await page.textContent("#stdout"), "arguments two words|second\n01 雪\n02 \n03 end\n");
    assert.equal(await page.inputValue("#stdin"), "雪\n\nend");
}

async function checkBrowser(engine) {
    const browser = await engine.launch({headless: true});
    try {
        const page = await browser.newPage({offline: true, viewport: {width: 1100, height: 760}});
        const errors = [];
        page.on("pageerror", error => errors.push(error.message));
        page.on("request", req => { if (!/^(file:|blob:|data:)/.test(req.url())) errors.push(req.url()); });
        if (!compiled) await checkEditor(page);
        await page.goto(pathToFileURL(pageFile).href);
        const exited = code => page.waitForFunction(n => document.querySelector("#status").textContent === "Exit code " + n, code);
        await exited(0);
        assert.equal(await page.textContent("#stdout"), "arguments " + args.join("|") + "\n");
        assert.equal(await page.textContent("#stderr"), "read 0\n");
        assert.equal(await page.isVisible("#source"), !compiled);
        assert.equal(await page.isVisible("#picture"), false);
        assert.equal(await page.evaluate(() => window.injected), undefined);
        await page.fill("#stdin", "one\n\n🐝");
        await page.locator("#arguments textarea").first().fill("exit");
        await page.click("#run-program");
        await exited(7);
        assert.equal(await page.textContent("#stdout"), "arguments exit||雪|" + marker + "\n01 one\n02 \n03 🐝\n");
        assert.equal(await page.textContent("#stderr"), "read 3\n");
        await page.locator("#arguments textarea").first().fill("fail");
        await page.keyboard.press("Control+Enter");
        await exited(1);
        assert.equal(await page.textContent("#stdout"), "");
        assert.equal(await page.textContent("#stderr"), "Error: invalid receipt\n");
        await page.locator("#arguments button").first().click();
        await page.click("#add-argument");
        await page.keyboard.insertText("space inside");
        await page.fill("#stdin", "");
        await page.click("#run-program");
        await exited(0);
        const edited = ["", "雪", marker, "space inside"];
        const heading = "arguments " + edited.join("|") + "\n";
        assert.equal(await page.textContent("#stdout"), heading);
        await page.setViewportSize({width: 375, height: 740});
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
        const remaining = 32 * 1024 - Buffer.byteLength(edited.join(" "));
        const full = "雪".repeat(Math.floor(remaining / 3)) + "x".repeat(remaining % 3);
        await page.fill("#stdin", full);
        await page.click("#run-program");
        await exited(0);
        assert.equal(await page.textContent("#stdout"), heading + "01 " + full + "\n");
        await page.fill("#stdin", full + "x");
        await page.click("#run-program");
        assert.match(await page.textContent("#status"), /32 KiB/);
        await page.fill("#stdin", "");
        await page.evaluate(() => {
            document.querySelector("#run-program").click();
            document.querySelector("#stop-program").click();
        });
        assert.equal(await page.textContent("#status"), "Stopped");
        await page.click("#run-program");
        await exited(0);
        assert.deepEqual(errors, []);
        if (process.env.RUSTV_CONSOLE_CAPTURE) {
            await page.screenshot({path: path.join(process.env.RUSTV_CONSOLE_CAPTURE, engine.name() + "-console.png"), fullPage: true});
        }
    } finally { await browser.close(); }
}

async function main() {
    runCases(io, [
        [args, "first\r\n\nlast", "arguments " + args.join("|") + "\n01 first\n02 \n03 last\n", "read 3\n", 0],
        [["fail"], "", "", "Error: invalid receipt\n", 1],
        [["exit"], "line\n", "arguments exit\n01 line\n", "read 1\n", 7],
        [[], "\r\n\0中\nlast\r", "arguments \n01 \n02 \0中\n03 last\r\n", "read 3\n", 0],
        [new Array(256).fill(""), "", "arguments " + "|".repeat(255) + "\n", "read 0\n", 0],
        [[limitArg], limitInput, "arguments " + limitArg + "\n01 " + limitInput + "\n", "read 1\n", 0],
        [[], "", "arguments \n", "read 0\n", 0]
    ]);
    runCases(fixture, [[[], "", "milk 00->04, tea 02->05\n", "", 0]]);
    runCases(path.join(__dirname, "../../examples/word_count.rv"),
        [[["pear apple pear"], "", "apple,1\npear,2\n", "", 0],
            [[], "", "", 'usage: word_count "words to count"\n', 2]]);
    if (compiled) checkWorkerLimits();
    packageImports();
    checkExport();
    if (process.argv.includes("--browser")) {
        const {chromium, firefox} = require("playwright");
        for (const engine of [chromium, firefox]) await checkBrowser(engine);
        console.log("Offline console controls, escaped output, input limits and reruns passed Chromium and Firefox");
    }
    console.log("Console exports matched native arguments, input, output and exit codes" + (compiled ? " including WebAssembly" : ""));
}
main().catch(error => { console.error(error); process.exitCode = 1; })
    .finally(() => fs.rmSync(work, {recursive: true, force: true}));
