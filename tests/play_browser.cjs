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
async function check(engine, width) {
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
        compiler=spawn(driver,["play","--no-open","--interval","80"],{cwd:root,stdio:["ignore","pipe","pipe"]});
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
        const previous=await page.getAttribute("body","data-generation");
        put("message.rv",'fn label() -> text { return @; }\n');
        await page.waitForSelector("#problem:visible");
        assert.equal(await page.textContent("#status"),"Last good build");
        assert.match(await page.textContent("#problem"),/message\.rv/);
        assert.equal(await page.getAttribute("body","data-generation"),previous);
        await waitFor("Second launch");
        put("message.rv",'fn label() -> text { return prefix() + embed_text("message.txt"); }\n');
        put("extra.rv",'fn prefix() -> text { return "Ready "; }\n');
        await waitFor("Ready Second launch");
        assert.equal(await page.isHidden("#problem"),true);
        await page.click("#restart");
        await waitFor("Ready Second launch");
        const destination = path.join(root,"shared game.html");
        run("package","-o",destination);
        const source = fs.readFileSync(destination,"utf8");
        assert.ok(!source.includes("http://127.0.0.1:") && !source.includes(root));
        assert.match(source,/connect-src 'none'/);
        await context.setOffline(true);
        await page.goto(pathToFileURL(destination).href);
        await page.waitForFunction(()=>document.querySelector("#output")?.textContent.includes("Ready Second launch") &&
            Number(document.querySelector("canvas")?.dataset.frame)>1);
        assert.deepEqual(errors,[]);
        console.log(engine.name(),width,"live source, asset and sibling reload, recovery and offline game passed");
    } catch (error) {
        console.error(stdout,stderr);
        throw error;
    } finally {
        if (compiler) compiler.kill();
        await browser.close();
    }
}
(async()=>{
    try {
        put("RustV.toml",'[package]\nname = "pond"\n');
        await check(chromium,1280);
        await check(firefox,365);
    } finally {
        fs.rmSync(root,{force:true,recursive:true});
    }
})().catch(error=>{console.error(error);process.exitCode=1;});
