// SPDX-License-Identifier: GPL-3.0-only
// The same radio controls work in the manual, the reading view with
// scripts disabled, and both kinds of offline game archive.
"use strict";
const assert = require("node:assert/strict");
const games = require("../docs/tutorials/lessons.json").filter(item => item.gallery)
    .sort((a, b) => a.gallery.rank - b.gallery.rank);

module.exports = async function checkFilters(page) {
    const visible = page.locator("[data-game]:visible");
    const expected = id => games.filter(item => id === "all" || item.gallery.groups.includes(id));
    const check = async id => {
        const input = page.locator("#show-" + id);
        assert.ok(await input.isChecked());
        assert.equal(await input.locator("..").locator("small").textContent(), String(expected(id).length));
        assert.deepEqual(await visible.evaluateAll(items => items.map(item => item.dataset.game)),
            expected(id).map(item => item.id));
        const rowSizes = await visible.evaluateAll(items => {
            if (innerWidth < 941 || !items[0]?.matches(".gallery-card")) return [];
            const rows = new Map();
            for (const item of items) {
                const y = item.getBoundingClientRect().top;
                rows.set(y, (rows.get(y) || 0) + 1);
            }
            return [...rows.values()];
        });
        assert.ok(rowSizes.every(size => size === 2 || size === 3), id + " rows " + rowSizes);
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
    };
    await check("all");
    await page.focus("#show-all");
    for (const id of ["first", "games", "art", "music"]) {
        await page.keyboard.press("ArrowRight");
        await check(id);
    }
    await page.click("#show-all");
    await check("all");
};
