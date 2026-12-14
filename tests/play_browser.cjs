// SPDX-License-Identifier: GPL-3.0-only
// Run a real server with the installed compiler. No external requests.
"use strict";
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const os = require("node:os");
const http = require("node:http");
const {spawn,execFileSync} = require("node:child_process");
const {pathToFileURL} = require("node:url");
const {chromium,firefox} = require("playwright");
const driver = path.resolve(process.argv[2] || "build/rustv1");
const root = fs.mkdtempSync(path.join(os.tmpdir(),"RustV preview "));
const run = (...args) => execFileSync(driver,args,{cwd:root, encoding:"utf-8", timeout:120000});
const put = (file, contents) => fs.writeFileSync(path.join(root,file),contents);
const main = 'use lantern;\nfn main() -> result<unit> {\n print(label());\n return lantern.sketch("Moonlit pond", 128, 80, |frame, input| { lantern.clear(frame, 0x183F5B); lantern.star(frame, lantern.Vec2(64.0, 40.0), 5, 22.0, 0.0, 0xFFDC7A)?; return ok(()); });\n}\n';
function get(url, headers={}) {
    return new Promise((resolve,reject)=>{
        const req = http.get(url,{headers},res=>{
            res.resume();
            res.on("end",()=>resolve(res.statusCode));
        });
        req.on("error",reject);
    });
}
const suite = `use std test as verify;
use std bytes;
fn test_title() -> result<unit> {
    verify.equal(label(), verify.fixture("title.txt")?);
    verify.equal(bytes.len(verify.fixture_bytes("art.bin")?), 3);
    verify.equal(embed_text("badge.txt"), "⭐");
    print("Title passed");
    return ok(());
}
`;
async function liveTests(page, url, engine) {
    const remove = file => fs.rmSync(path.join(root,file));
    const wait = label => page.waitForFunction(label=>document.querySelector("#tests").textContent === label,label);
    const report = () => page.textContent("#report");
    const generation = await page.getAttribute("body","data-generation");
    const first = await page.evaluate(()=>{
        const frame = document.querySelector("#game").contentWindow;
        frame.keepPlaying = true;
        return Number(frame.document.querySelector("#picture").dataset.frame);
    });
    await wait("Add a test");
    await page.click("#tests");
    const download = page.waitForEvent("download");
    await page.click("#example");
    const sample = await download;
    assert.equal(sample.suggestedFilename(),"flight_test.rv");
    await sample.saveAs(path.join(root,"flight_test.rv"));
    assert.deepEqual(fs.readFileSync(path.join(root,"flight_test.rv")),
        fs.readFileSync(path.resolve(__dirname,"../bootstrap/starter_tests/flight_test.rv")));
    await wait("1 passed");
    assert.match(await report(),/test_arrival/);
    remove("flight_test.rv");
    await wait("Add a test");
    await page.click("#tests");
    put("tests/check.rv",suite);
    await wait("0 passed, 1 failed");
    assert.match(await report(), /test_title  tests\/check\.rv:4:5[\s\S]*expected "Moonlit pond", received "First launch"/);
    assert.ok(await page.isVisible("#results"));
    assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
    if (process.env.RUSTV_PLAY_CAPTURE)
        await page.screenshot({path:path.join(process.env.RUSTV_PLAY_CAPTURE,engine.name()+"-play-tests.png")});
    const attached = await page.evaluate(async()=> (await (await fetch("/tests")).json()).files.map(([name])=>atob(name)));
    assert.deepEqual(attached.sort(), ["tests/badge.txt","tests/check.rv","tests/fixtures/art.bin","tests/fixtures/title.txt"]);
    put("tests/fixtures/title.txt","First launch");
    await wait("1 passed");
    assert.match(await report(), /Title passed/);
    await page.click("#rerun");
    await wait("1 passed");
    remove("tests/fixtures/title.txt");
    await wait("0 passed, 1 failed");
    assert.match(await report(),/fixture is not attached/);
    if (process.platform !== "win32") {
        fs.symlinkSync("private.txt",path.join(root,"tests/fixtures/title.txt"));
        await wait("Test error");
        assert.match(await report(),/unlinked test asset/);
        remove("tests/fixtures/title.txt");
    }
    put("tests/fixtures/title.txt","First launch");
    await wait("1 passed");
    put("tests/fixtures/art.bin",Buffer.from([0,255]));
    await wait("0 passed, 1 failed");
    assert.match(await report(),/expected 3, received 2/);
    put("tests/fixtures/art.bin",Buffer.from([0,255,127]));
    await wait("1 passed");
    put("tests/badge.txt","☀");
    await wait("0 passed, 1 failed");
    assert.match(await report(),/expected "⭐", received "☀"/);
    put("tests/badge.txt","⭐");
    await wait("1 passed");
    put("score_test.rv","fn test_score() -> bool { double(3) == 7 }");
    await wait("1 passed, 1 failed");
    assert.match(await report(),/test_score  score_test\.rv:1:1\n  returned false/);
    assert.doesNotMatch(await report(), /test_dependency/);
    put("score_test.rv","fn test_score(int score) {}");
    await wait("Test error");
    assert.match(await report(),/without parameters/);
    put("score_test.rv","fn test_score() -> bool { double(3) == 6 }");
    await wait("2 passed");
    put("tests/check.rv","fn test_bad() { let n = ; }");
    await wait("Test error");
    assert.match(await report(),/check\.rv/);
    put("tests/check.rv",suite);
    await wait("2 passed");
    remove("score_test.rv");
    await wait("1 passed");
    assert.equal(await page.getAttribute("body","data-generation"),generation);
    assert.ok(await page.evaluate(first=>{
        const frame = document.querySelector("#game").contentWindow;
        return frame.keepPlaying && Number(frame.document.querySelector("#picture").dataset.frame)>first;
    },first));
    await page.click("#tests");
    assert.ok(await page.isHidden("#results"));
    console.log(engine.name(),"fixture and source updates, test isolation, diagnostics and game continuity passed");
}
async function check(engine, width, withTests = false) {
    const browser = await engine.launch({headless:true});
    const errors = [];
    let compiler, stdout = "", stderr = "";
    try {
        const context = await browser.newContext({viewport:{width,height:800}});
        const page = await context.newPage();
        page.setDefaultTimeout(30000);
        page.on("pageerror",e=>errors.push(e.message));
        page.on("request",req=>{
            if (!/^(file:|http:\/\/127\.0\.0\.1:|data:|blob:)/.test(req.url())) errors.push("External request " + req.url());
        });
        put("main.rv",main);
        put("message.rv",'fn label() -> text { return embed_text("message.txt"); }\n');
        put("message.txt","First launch");
        put("tests/fixtures/title.txt","Moonlit pond");
        put("tests/fixtures/art.bin",Buffer.from([0,255,127]));
        put("tests/fixtures/private.txt","Not referenced");
        put("tests/badge.txt","⭐");
        fs.rmSync(path.join(root,"tests/check.rv"),{force:true});
        compiler=spawn(driver,["play","--no-open","--interval","80",...(withTests?["--tests"]:[])],{cwd:root,stdio:["ignore","pipe","pipe"]});
        compiler.stderr.on("data",data=>{stderr+=data;});
        const url=await new Promise((resolve,reject)=>{
            const timer=setTimeout(()=>reject(Error("No preview URL\n"+stdout+stderr)),30000);
            compiler.stdout.on("data",data=>{
                stdout+=data;
                const match=stdout.match(/http:\/\/127\.0\.0\.1:\d+\//);
                if (match) {clearTimeout(timer);resolve(match[0]);}
            });
            compiler.on("error",reject);
            compiler.on("close",code=>{clearTimeout(timer);reject(Error("Preview exited "+code+"\n"+stderr));});
        });
        assert.equal(await get(url+"main.rv"),404);
        assert.equal(await get(url+"message.txt"),404);
        assert.equal(await get(url+"tests"),withTests?200:404);
        assert.equal(await get(url+"tests/fixtures/private.txt"),404);
        assert.equal(await get(url+"tests",{Origin:"https://example.test"}),403);
        assert.equal(await get(url+"state",{Host:"example.test"}),403);
        assert.equal(await get(url+"player",{Origin:"https://example.test"}),403);
        await page.goto(url);
        async function waitFor(label) {
            await page.waitForFunction(label=>{
                const body=document.querySelector("iframe").contentDocument;
                return body?.querySelector("#output")?.textContent.includes(label) &&
                    Number(body.querySelector("canvas")?.dataset.frame)>1;
            },label);
        }
        await waitFor("First launch");
        if (withTests) await liveTests(page,url,engine);
        else assert.ok(await page.isHidden("#tests"));
        await page.click("#inspect");
        await page.frameLocator("#game").locator("#picture").hover();
        await page.waitForFunction(()=>document.querySelector("#pixel").value === "#ffdc7a" &&
            document.querySelector("#average").value.includes("ms"));
        await page.waitForFunction(()=>document.querySelector("#metrics")?.textContent.includes("128"));
        if (process.env.RUSTV_PLAY_CAPTURE)
            await page.screenshot({path:path.join(process.env.RUSTV_PLAY_CAPTURE,engine.name()+"-play.png")});
        assert.ok(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
        await page.click("#inspect");
        put("message.txt","Second launch");
        await waitFor("Second launch");
        if (withTests) {
            await page.waitForFunction(()=>document.querySelector("#report").textContent.includes('received "Second launch"'));
            put("tests/fixtures/title.txt","Second launch");
            await page.waitForFunction(()=>document.querySelector("#tests").textContent==="1 passed");
        }
        const previous=await page.getAttribute("body","data-generation");
        put("message.rv",'fn label() -> text { return @; }\n');
        await page.waitForSelector("#problem:visible");
        assert.equal(await page.textContent("#status"),"Last good build");
        assert.ok(await page.isHidden("#tests"));
        assert.match(await page.textContent("#problem"),/message\.rv/);
        assert.equal(await page.getAttribute("body","data-generation"),previous);
        await waitFor("Second launch");
        put("message.rv",'fn label() -> text { return prefix() + embed_text("message.txt"); }\n');
        put("extra.rv",'fn prefix() -> text { return "Ready "; }\n');
        await waitFor("Ready Second launch");
        assert.equal(await page.isHidden("#problem"),true);
        if (withTests) await page.waitForFunction(()=>document.querySelector("#report").textContent.includes('received "Ready Second launch"'));
        await page.click("#restart");
        await waitFor("Ready Second launch");
        const destination = path.join(root,"shared game.html");
        run("package","-o",destination);
        const source = fs.readFileSync(destination,"utf8");
        assert.ok(!source.includes("http://127.0.0.1:") && !source.includes(root));
        for (const name of ["tests/check.rv","tests/fixtures/title.txt","tests/fixtures/private.txt"])
            assert.ok(!source.includes(Buffer.from(name).toString("base64")),name);
        assert.match(source,/connect-src 'none'/);
        await context.setOffline(true);
        await page.goto(pathToFileURL(destination).href);
        await page.waitForFunction(()=>document.querySelector("#output")?.textContent.includes("Ready Second launch") &&
            Number(document.querySelector("canvas")?.dataset.frame)>1);
        assert.deepEqual(errors,[]);
        console.log(engine.name(),width,"live source, asset and sibling reload, recovery and offline game passed");
    } catch (error) {
        console.error(stdout,stderr);
        console.error(errors);
        throw error;
    } finally {
        if (compiler) compiler.kill();
        await browser.close();
    }
}
(async()=>{
    try {
        fs.mkdirSync(path.join(root,"tests/fixtures"),{recursive:true});
        fs.mkdirSync(path.join(root,"points"));
        put("points/lib.rv","fn double(int n) -> int { n * 2 }\nfn test_dependency() -> bool { false }\n");
        put("RustV.toml",'[package]\nname = "pond"\n[dependencies]\npoints = "points"\n');
        await check(chromium,1280);
        await check(chromium,1280,true);
        await check(firefox,320,true);
    } finally {
        fs.rmSync(root,{force:true,recursive:true});
    }
})().catch(error=>{console.error(error);process.exitCode=1;});
