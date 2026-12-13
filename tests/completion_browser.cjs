// Optional end-to-end checks using the built manual and local browsers.
"use strict";
const assert = require("node:assert/strict");
const path = require("node:path");
const {pathToFileURL} = require("node:url");
const {chromium, firefox} = require("playwright");
const manual = pathToFileURL(path.resolve(process.argv[2] || path.join(__dirname, "../build/site/index.html"))).href;

async function check(engine) {
    const browser = await engine.launch();
    try {
        const errors = [];
        const p = await browser.newPage({offline: true, hasTouch: true, viewport: {width: 1260, height: 880}});
        p.setDefaultTimeout(30000);
        p.on("pageerror", error => errors.push(error.message));
        p.on("request", req => { if (!/^(file:|data:|blob:)/.test(req.url())) errors.push(req.url()); });
        await p.goto(manual + "#play/hello");
        const editor = p.locator("#editor");
        const panel = p.locator("#call-tips");
        const selected = p.locator('#call-options [aria-selected="true"]');
        const put = async text => {
            const cursor = text.indexOf("▏");
            await editor.fill(text.replace("▏", ""));
            await editor.evaluate((e, i) => { e.focus(); e.setSelectionRange(i, i); }, cursor);
        };
        const source = () => editor.inputValue();
        const write = text => p.keyboard.type(text);
        const key = name => p.keyboard.press(name);
        const active = () => p.textContent("#call-signature mark");
        // Chromium can dispatch a burst of identical input events for one
        // multiline paste. Exercise it directly on both browser engines.
        await editor.evaluate(e => {
            const mirror = document.getElementById("mirror");
            e.value = "fn main() {\n" + "    print(\"splash\");\n".repeat(150) + "}";
            const send = () => e.dispatchEvent(new InputEvent("input", {inputType: "insertText"}));
            send();
            const first = mirror.firstChild;
            for (let i = 0; i < 200; i++) send();
            if (mirror.firstChild !== first || mirror.textContent !== e.value + "\n")
                throw Error("Identical input events must keep the current highlighted source");
        });
        const scene = "use lantern as art;\nfn main() -> result<unit> {\n    let p = art.frame(80, 80)?;\n    return ";
        await put(scene + "▏;\n}");
        await write("art.st");
        assert.equal(await selected.textContent(), "art.stamp");
        assert.equal(await editor.getAttribute("aria-activedescendant"), await selected.getAttribute("id"));
        await key("ArrowDown");
        assert.equal(await selected.textContent(), "art.star");
        assert.equal(await p.getAttribute("#call-guide", "href"), "#api/lantern.star");
        if (process.env.RUSTV_CALL_SHOTS) await p.screenshot({path: "build/lantern-fun/call-list.png"});
        await key("Enter");
        assert.equal(await source(), scene + "art.star();\n}");
        assert.equal(await active(), "art.Frame frame");
        await write("p, art.Vec2(40.0, 40.0), ");
        assert.equal(await active(), "int tips");
        await write("5, 26.0, 0.0, 0xffb858");
        assert.equal(await active(), "int rgb");
        await key("Escape");
        assert.ok(await panel.isHidden());
        await key("Control+Enter");
        await p.waitForFunction(() => document.getElementById("status").textContent.startsWith("Exit 0"));
        assert.equal(await p.locator("#picture:visible").evaluate(c => c.width), 80);

        const partial = '// Keep me\nfn main() { print(f"hit"); let x = tween.smo';
        await put(partial + "▏; }");
        await key("Control+Space");
        assert.match(await selected.textContent(), /tween\.smooth/);
        assert.match(await p.textContent("#call-signature"), /Adds use std tween;/);
        await key("Enter");
        assert.equal(await source(), partial.replace("fn main", "use std tween;\nfn main") + "oth(); }");
        await key("Control+z");
        assert.equal(await source(), partial + "; }");

        const local = "// 🎨 sketch\nstruct Swatch(int red, int blue);\n" +
            "fn paint(Swatch ink) {}\nfn main() { paint(Sw";
        await put(local + "▏); }");
        await key("Control+Space");
        assert.equal(await selected.textContent(), "Swatch");
        await key("Enter");
        assert.equal(await source(), local + "atch()); }");
        await write("255, ");
        assert.equal(await active(), "int blue");
        assert.ok(await p.isHidden("#call-guide"));
        assert.equal(await p.textContent("#call-definition"), "Go to line 2 →");
        await p.click("#call-definition");
        assert.ok(await panel.isHidden());
        assert.equal(await editor.evaluate(e => e.value.slice(e.selectionStart, e.selectionEnd)), "Swatch");
        assert.equal(await editor.evaluate(e => e.selectionStart), local.indexOf("Swatch"));

        const draw = 'use lantern as art;\nfn draw(art.Frame page, art.Input event) -> result<unit> {\n    let t = event';
        await put(draw + "▏; ok(()) }");
        await write(".elap");
        assert.equal(await selected.textContent(), "event.elapsed");
        assert.equal(await p.textContent("#call-signature"), "event.elapsed → f32");
        assert.equal(await p.getAttribute("#call-guide", "href"), "#guide/api-types/lanterninput");
        await key("Enter");
        assert.equal(await source(), draw + ".elapsed; ok(()) }");
        assert.ok(await panel.isHidden());
        await key("Control+z");
        assert.equal(await source(), draw + ".elap; ok(()) }");
        const fields = 'use lantern as art;\nstruct Light(art.Vec2 spot, int ink);\nfn paint(Light a) { a.';
        await put(fields + "sp▏ }");
        await key("Control+Space");
        assert.equal(await p.textContent("#call-signature"), "a.spot → art.Vec2");
        assert.equal(await p.textContent("#call-definition"), "Go to line 2 →");
        await selected.tap();
        assert.equal(await source(), fields + "spot }");
        await write(".y");
        assert.equal(await selected.textContent(), "a.spot.y");
        await key("Enter");
        assert.equal(await source(), fields + "spot.y }");

        // A fix edits only the name reported by the worker, including after
        // characters outside the BMP. Running the corrected program is explicit.
        const typo = scene.replace("return ", 'print("🌱"); return ') +
            "art.circel(p, 2.0, 3.0, 1.0, 0xffcc55);\n}";
        await put(typo + "▏");
        await key("Control+Enter");
        const fix = p.locator("#apply-fix");
        await fix.waitFor();
        assert.equal(await fix.textContent(), "Use art.circle");
        await fix.click();
        assert.equal(await source(), typo.replace("circel", "circle"));
        assert.ok(await fix.isHidden());
        await key("Control+z");
        assert.equal(await source(), typo);
        const fieldTypo = 'use lantern as art; fn main() { let mut w = art.window("✨", 8, 9); w.heigth = 10; }';
        await put(fieldTypo + "▏");
        await key("Control+Enter");
        await fix.waitFor();
        assert.equal(await fix.textContent(), "Use height");
        await fix.click();
        assert.equal(await source(), fieldTypo.replace("heigth", "height"));
        await key("Control+Enter");
        await p.waitForFunction(() => document.getElementById("status").textContent.startsWith("Exit 0"));
        const missing = '// My sketch\nfn main() { let light = math.abs(-1.0); print(f"{light:.1}"); }';
        await put(missing + "▏");
        await key("Control+Enter");
        await fix.waitFor();
        assert.equal(await fix.textContent(), "Add use std math;");
        await fix.click();
        assert.equal(await source(), missing.replace("fn main", "use std math;\nfn main"));
        await key("Control+Enter");
        await p.waitForFunction(() => document.getElementById("status").textContent.startsWith("Exit 0"));
        await put(missing + "▏");
        await key("Control+Enter");
        await fix.waitFor();
        await editor.focus();
        await write(" ");
        assert.ok(await fix.isHidden());

        // Native undo, ordinary Tab navigation, comments and text literals.
        await put(scene + "// ▏\n}");
        await write("art.st");
        assert.ok(await panel.isHidden());
        await put(scene + '"▏";\n}');
        await write("art.st");
        assert.ok(await panel.isHidden());
        await put(scene + "▏;\n}");
        await write("art.");
        await key("Tab");
        assert.ok(await panel.isHidden());
        assert.equal(await p.evaluate(() => document.activeElement.id), "open-calls");

        // Touch lookup with no hardware keyboard. Keep arguments on edits.
        await p.setViewportSize({width: 320, height: 680});
        await put(scene + "art.star▏(p, art.Vec2(25.0, 25.0), 5, 17.0, 0.0, 0xffbb44);\n}");
        await p.tap("#open-calls");
        assert.match(await selected.textContent(), /art\.star/);
        assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
        if (process.env.RUSTV_CALL_SHOTS) await p.screenshot({path: "build/lantern-fun/call-phone.png"});
        await selected.tap();
        assert.equal(await source(), scene + "art.star(p, art.Vec2(25.0, 25.0), 5, 17.0, 0.0, 0xffbb44);\n}");
        await put(scene + "art.ca▏;\n}");
        await p.tap("#open-calls");
        await p.locator('[role="option"]').filter({hasText: "art.caption"}).first().tap();
        assert.equal(await source(), scene + "art.caption();\n}");
        const saved = await source();
        await p.click("#call-guide");
        await p.waitForURL(manual + "#api/lantern.caption");
        await p.goBack();
        assert.equal(await source(), saved);
        assert.deepEqual(errors, []);
        console.log(engine.name(), "offline call lookup, signature help, undo, touch and draft restoration passed");
    } finally { await browser.close(); }
}

(async () => {
    for (const engine of [chromium, firefox]) await check(engine);
})().catch(error => {console.error(error); process.exitCode = 1;});
