// SPDX-License-Identifier: GPL-3.0-only
const assert = require("node:assert/strict");

module.exports = async function inputEvents(page) {
    const frames = await page.evaluate(() => {
        const controller = new AbortController();
        const screen = document.createElement("canvas");
        screen.width = 160;
        screen.height = 90;
        screen.tabIndex = 0;
        screen.style.cssText = "position:fixed;left:0;top:0;width:400px;height:180px;border:0;object-fit:contain";
        document.body.append(screen);
        const input = lanternDevices(screen, controller.signal, () => false);
        const frames = [];
        const read = () => frames.push(input.read(1 / 60));
        const send = (type, pointerId, x, y, details = {}) => {
            screen.dispatchEvent(new PointerEvent(type, {
                pointerId, clientX: 40 + 2 * x, clientY: 2 * y, isPrimary: pointerId !== 702,
                pointerType: "touch", button: 0, pressure: 0.5, buttons: 1, ...details,
            }));
        };
        try {
            send("pointerdown", 701, 30, 50);
            send("pointerdown", 702, 130, 60);
            read();
            send("pointermove", 701, 30, 45);
            send("pointermove", 702, 125, 50);
            send("pointermove", 702, 115, 40);
            read();
            send("pointercancel", 702, 0, 0);
            send("lostpointercapture", 702, 0, 0);
            read();
            send("pointerup", 701, 30, 45, {buttons: 0, pressure: 0});
            send("lostpointercapture", 701, 0, 0);
            read();
            const pen = {pointerType: "pen", button: 5, buttons: 34, pressure: 0.75, tiltX: -32, tiltY: 45};
            send("pointerdown", 703, 100, 75, pen);
            read();
            read();
            screen.blur();
            read();
            read();
            for (let i = 0; i < 18; i++) send("pointerdown", 800 + i, 12, 10, {isPrimary: false});
            read();
            input.clear();
            read();
            send("pointerdown", 700, 34, 20);
            send("pointerup", 700, 35, 22);
            send("pointerdown", 700, 51, 8);
            read();
            // Two clicks between ticks must select a swatch before drawing.
            input.clear();
            read();
            const mouse = {pointerType: "mouse"};
            for (const x of [130, 20]) {
                send("pointerdown", 1, x, 41, mouse);
                send("pointerup", 1, x, 41, {...mouse, buttons: 0});
            }
            send("pointermove", 1, 7, 19, {...mouse, buttons: 0});
            read();
            read();
            read();
            // Also preserve a complete drag, even without an intervening tick.
            send("pointerdown", 1, 50, 20, mouse);
            send("pointermove", 1, 12, 20, mouse);
            send("pointerup", 1, 9, 20, {...mouse, buttons: 0});
            read();
            read();
            send("pointerdown", 1, 40, 20, mouse);
            send("pointerup", 1, 40, 20, {...mouse, buttons: 0});
            screen.blur();
            read();
            screen.focus();
            read();
            screen.dispatchEvent(new KeyboardEvent("keydown", {code: "KeyW", key: "w"}));
            read();
            screen.blur();
            screen.focus();
            read();
            read();
        } finally {
            controller.abort();
            screen.remove();
        }
        return frames;
    });
    const [first, motion, canceled, up, pen, hold, blur, empty, maximum, cleared, fast] = frames;
    assert.deepEqual(first.contacts.map(p => [p.id, p.kind, p.x, p.y, p.pressed]),
        [[1, "touch", 30, 50, true], [2, "touch", 130, 60, true]]);
    assert.deepEqual([first.x, first.y, first.left], [30, 50, true]);
    assert.deepEqual(motion.contacts.map(p => [p.dx, p.dy, p.pressed]), [[0, -5, false], [-15, -20, false]]);
    assert.ok(canceled.left && canceled.contacts[1].canceled && !canceled.contacts[0].released);
    assert.ok(!up.left && up.leftReleased && up.contacts[0].released && !up.contacts[0].canceled);
    const tip = pen.contacts[0];
    assert.deepEqual([tip.id, tip.kind, tip.tiltX, tip.tiltY, tip.pressure, tip.eraser, tip.barrel],
        [3, "pen", -32, 45, 0.75, true, true]);
    assert.ok(!hold.contacts[0].pressed && blur.contacts[0].canceled && !empty.contacts);
    assert.equal(maximum.contacts.length, 16);
    assert.ok(cleared.contacts.length === 16 && cleared.contacts.every(p => p.canceled));
    assert.ok(fast.contacts[0].released && fast.contacts[0].pressed && fast.contacts[1].pressed);
    assert.notEqual(fast.contacts[0].id, fast.contacts[1].id);
    const [ink, stroke, hover, begin, finish, blurred, back, down, quick, stable] = frames.slice(-10);
    const changes = [blur, empty, blurred, back, down, quick, stable].map(row =>
        [row.focused !== false, !!row.focusLost, !!row.focusGained]);
    assert.deepEqual(changes, [
        [false, true, false], [false, false, false], [false, true, false],
        [true, false, true], [true, false, false], [true, true, true], [true, false, false],
    ]);
    assert.deepEqual(down.keys, ["W"]);
    assert.deepEqual(quick.keys, []);
    assert.deepEqual(quick.released, ["W"]);
    assert.deepEqual(stable.released, []);
    assert.deepEqual([ink.x, stroke.x, hover.x], [130, 20, 7]);
    assert.ok([ink, stroke].every(tap => tap.leftPressed && tap.leftReleased && tap.clicked && !tap.left));
    assert.ok(!hover.leftPressed && !hover.leftReleased && !hover.clicked);
    assert.deepEqual([begin.x, begin.left, begin.leftPressed], [50, true, true]);
    assert.deepEqual([finish.x, finish.left, finish.leftReleased], [9, false, true]);
    assert.ok(!finish.clicked && !blurred.clicked && !blurred.leftPressed);
};
