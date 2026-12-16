// SPDX-License-Identifier: GPL-3.0-only
// Exercise the generated file from disk, with no manual or HTTP server.
'use strict';
const { chromium, firefox } = require('playwright');
const { execFileSync } = require('node:child_process');
const { mkdtempSync, rmSync, writeFileSync } = require('node:fs');
const path = require('node:path');
const { tmpdir } = require('node:os');
const { pathToFileURL } = require('node:url');
const assert = require('node:assert/strict');

async function check(engine, url) {
    const browser = await engine.launch();
    try {
        for (const width of [1280, 360]) {
            const page = await browser.newPage({ viewport: { width, height: 860 } });
            const errors = [];
            page.on('pageerror', error => errors.push(error.message));
            page.on('request', request => { if (request.url() !== url) errors.push(request.url()); });
            await page.goto(url);
            assert.ok(await page.evaluate(() => document.body.scrollWidth <= innerWidth));
            assert.equal(await page.locator('article').count(), 6);
            assert.equal(await page.locator('img').count(), 0);
            const menu = page.locator('aside details');
            assert.equal(await menu.evaluate(node => node.open), width > 768);
            if (width < 768) {
                await menu.locator('summary').click();
                await menu.locator('a[href="#deliveries.Stop"]').click();
                assert.equal(await menu.evaluate(node => node.open), false);
            }
            const input = page.getByRole('searchbox');
            await page.keyboard.press('/');
            assert.ok(await input.evaluate(node => document.activeElement === node));
            await input.fill('SCORE deliveries');
            assert.equal(await page.locator('article:visible').count(), 1);
            await page.keyboard.press('Enter');
            await page.waitForURL(url + '#deliveries.score');
            await page.locator('article:visible pre a').click();
            await page.waitForURL(url + '#deliveries.Stop');
            assert.equal(await page.locator('article:visible').count(), 6);
            assert.equal(await input.inputValue(), '');
            await input.fill('unmatched');
            assert.ok(await page.locator('#rv-empty').isVisible());
            await input.press('Escape');
            assert.equal(await page.locator('article:visible').count(), 6);
            await page.locator('article[id="deliveries.Stop"] p a[href="#deliveries.Route"]').click();
            await page.waitForURL(url + '#deliveries.Route');
            await page.locator('article[id="deliveries.Route"] pre a').click();
            await page.waitForURL(url + '#deliveries.Named');
            await page.locator('article[id="deliveries.Named"] p a[href="#deliveries.Stop"]').click();
            await page.waitForURL(url + '#deliveries.Stop');
            assert.deepEqual(errors, []);
            await page.close();
        }
        const page = await browser.newPage({ javaScriptEnabled: false });
        await page.goto(url);
        assert.equal(await page.getByRole('searchbox').count(), 0);
        assert.equal(await page.locator('article:visible').count(), 6);
        await page.locator('nav a[href="#deliveries.score"]').click();
        await page.waitForURL(url + '#deliveries.score');
        console.log(engine.name() + ' offline links, filtering, mobile layout and script-free reading passed');
    } finally {
        await browser.close();
    }
}

(async () => {
    const work = mkdtempSync(path.join(tmpdir(), 'RustV docs # '));
    try {
        const file = path.join(work, 'lib.rv');
        writeFileSync(file, `module deliveries;
// An address with <img src=x> and </script>.
pub struct Stop(int number);
pub trait Named { fn name(self) -> text { "pending" } }
pub trait Route: Named {}
impl Named for Stop {}
impl Route for Stop {}
// Check a delivery.
pub fn score(Stop stop) -> int { stop.number * 2 }
`);
        const output = path.join(work, 'orders.html');
        const driver = path.resolve(process.argv[2] || 'build/rustv1');
        execFileSync(driver, ['doc', file, '-o', output]);
        for (const engine of [chromium, firefox]) await check(engine, pathToFileURL(output).href);
    } finally { rmSync(work, { recursive:true, force:true }); }
})().catch(error => { console.error(error); process.exitCode = 1; });
