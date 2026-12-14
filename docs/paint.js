// SPDX-License-Identifier: GPL-3.0-only
"use strict";
function spritePanel() {
    return '<dialog id="sprite-panel" class="paint-panel" aria-labelledby="sprite-title">' +
        '<header><h2 id="sprite-title">Pixel editor</h2>' +
        '<button class="icon-button" id="sprite-close" aria-label="Discard and close">' + icon("close") + '</button></header>' +
        '<div class="paint-top"><select id="sprite-choose" aria-label="Choose or add a sprite"></select>' +
        '<div><button id="sprite-undo" title="Undo (Ctrl or Command + Z)">' + icon("back") + 'Undo</button>' +
        '<button id="sprite-redo" title="Redo (Ctrl or Command + Shift + Z)">Redo' + icon("arrow") + '</button></div></div>' +
        '<div class="paint-main"><div class="paint-left">' +
        '<div class="paint-bed"><canvas id="sprite-grid" role="application" tabindex="0" ' +
        'aria-label="Pixel grid" aria-describedby="paint-help sprite-cell"></canvas></div>' +
        '<div class="paint-readout"><span id="sprite-cell" aria-live="polite"></span>' +
        '<label><input type="checkbox" id="sprite-lines" checked> Grid</label></div>' +
        '<div class="pose-options" id="sprite-poses" hidden>' +
        '<select id="sprite-pose" aria-label="Edit pose"></select><button id="sprite-duplicate" title="Replace the next pose with this one. Undo restores it."></button></div></div>' +
        '<div class="paint-right"><div class="paint-tools" role="group" aria-label="Drawing tools">' +
        '<button data-paint="pen">Pen</button><button data-paint="fill">Fill</button><button data-paint="erase">Erase</button></div>' +
        '<div class="paint-section"><h3>Palette</h3><button id="sprite-add">+ Color</button></div>' +
        '<div id="sprite-palette" role="group" aria-label="Palette colors"></div>' +
        '<div class="paint-color"><input id="sprite-color" type="color" aria-label="Choose a color">' +
        '<input id="sprite-hex" type="text" aria-label="Hex color" maxlength="7" spellcheck="false" autocomplete="off">' +
        '<button id="sprite-flip" title="Flip horizontally">Flip ↔</button>' +
        '<button id="sprite-turn" title="Flip vertically">Flip ↕</button></div>' +
        '<div class="paint-sample"><div><h3>Preview</h3><button id="sprite-save">' +
        icon("download") + '<span>PNG</span></button></div><canvas id="sprite-preview" aria-label="Sprite preview"></canvas></div>' +
        '<div class="pose-options" id="sprite-animation" hidden>' +
        '<button id="sprite-play">Play poses</button><select id="sprite-rate" aria-label="Preview speed">' +
        [2, 4, 6, 8, 12, 16, 24].map(rate => '<option value="' + rate + '">' + rate + ' fps</option>').join("") +
        '</select></div>' +
        '<p id="paint-help">Drag to draw. Right-click to erase. Use arrows to move, Space to paint, Delete to clear a pixel and 0–F to pick a color.</p></div></div>' +
        '<div id="sprite-info" role="status"></div>' +
        '<footer><button id="sprite-cancel">Cancel</button><button class="button outline" id="sprite-apply">Apply</button>' +
        '<button class="button primary" id="sprite-run">' + icon("play") + 'Apply &amp; run</button></footer></dialog>';
}

function paintSprites(editor, visible, apply, currentFile) {
    const dialog = $("#sprite-panel"), canvas = $("#sprite-grid"), preview = $("#sprite-preview");
    const choice = $("#sprite-choose"), picker = $("#sprite-color"), hex = $("#sprite-hex");
    const palette = $("#sprite-palette"), cell = $("#sprite-cell"), info = $("#sprite-info");
    const tools = $$("[data-paint]");
    const frames = $("#sprite-pose"), duplicate = $("#sprite-duplicate");
    const rate = $("#sprite-rate"), play = $("#sprite-play");
    let source, file, project, sheet, point, ink, mode, drag, hover;
    let timer, playingFrame;
    // Use a whole number of display pixels per cell. Resizing a bitmap with
    // nearest-neighbor filtering can otherwise drop individual grid lines.
    const resize = new ResizeObserver(([{contentRect: {width, height}}]) => {
        if (!dialog.open) return;
        const unit = Math.max(1, Math.floor(Math.min(width / preview.width, height / preview.height)));
        canvas.width = preview.width * unit;
        canvas.height = preview.height * unit;
        paint();
    });
    function hint() {
        const token = sheet.colorTokens?.[ink];
        if (token?.color) {
            info.textContent = (token.color === sheet.colors[ink] ? "This color uses " : "Apply will replace ") +
                token.text + " in this palette. To change the shared color in " + file + ", use Tune.";
            return;
        }
        if (sheet.layout && !sheet.rowTokens) {
            info.textContent = "Apply adds " + sheet.name + "() to " + file + ". Load the poses once with let poses = " +
                sheet.name + "()?; then call " + project.prefix + ".animate(poses, e.elapsed, 6.0)? each frame.";
            return;
        }
        info.textContent = sheet.layout ? "Apply updates the sheet in " + file + ". The speed here only changes the preview." :
            sheet.rowTokens ? "Apply updates the literal rows and colors in " + file + "." :
            "Apply adds a helper to " + file + ". Draw it with " + project.prefix + ".stamp(page, " +
            sheet.name + "()?, 10.0, 10.0, 3)?;";
    }
    function snapshot() {
        return {rows: sheet.rows.slice(), colors: sheet.colors.slice(), frame: sheet.frame};
    }
    function remember(before) {
        if (before.rows.every((row, i) => row === sheet.rows[i]) &&
            before.colors.length === sheet.colors.length && before.colors.every((c, i) => c === sheet.colors[i])) return;
        sheet.undo.push(before);
        if (sheet.undo.length > 64) sheet.undo.shift();
        sheet.redo.length = 0;
        historyButtons();
    }
    function historyButtons() {
        $("#sprite-undo").disabled = !sheet.undo.length;
        $("#sprite-redo").disabled = !sheet.redo.length;
    }
    function restore(from, to) {
        if (drag || !from.length) return;
        stop();
        to.push(snapshot());
        Object.assign(sheet, from.pop());
        ink = Math.min(ink, sheet.colors.length - 1);
        swatches();
        historyButtons();
        paint();
    }
    function modify(action) {
        if (drag) return;
        const before = snapshot();
        action();
        remember(before);
        paint();
    }
    function editPose(action) {
        const rows = spriteSource.pose(sheet, sheet.frame);
        action(rows);
        spriteSource.putPose(sheet, sheet.frame, rows);
    }
    function select(modeName, selected = ink) {
        mode = modeName;
        ink = selected;
        for (const button of tools) button.setAttribute("aria-pressed", button.dataset.paint === mode);
        for (const button of palette.children) {
            button.setAttribute("aria-pressed", mode !== "erase" && Number(button.dataset.ink) === ink);
        }
        hex.value = picker.value = sheet.colors[ink];
        hint();
    }
    function swatches() {
        palette.replaceChildren(...sheet.colors.map((color, i) => {
            const button = document.createElement("button"), sample = document.createElement("span");
            const key = spriteSource.mark(i);
            button.dataset.ink = i;
            const token = sheet.colorTokens?.[i];
            const name = token?.color === color ? token.text + " · " : "";
            button.title = key + " · " + name + color;
            button.setAttribute("aria-label", "Color " + key + ", " + name + color);
            sample.style.backgroundColor = color;
            button.append(sample, key);
            button.onclick = () => select(mode === "erase" ? "pen" : mode, i);
            return button;
        }));
        $("#sprite-add").disabled = sheet.colors.length === 16;
        select(mode);
    }
    function recolor(value) {
        if (!/^#?[\da-f]{6}$/i.test(value)) {
            hex.value = sheet.colors[ink];
            info.textContent = "Use six hexadecimal digits, for example #ffd378.";
            return;
        }
        modify(() => {
            sheet.colors[ink] = "#" + value.slice(-6).toLowerCase();
            swatches();
        });
    }
    function announce(rows) {
        const key = rows[point.y][point.x];
        const label = "x " + (point.x + 1) + ", y " + (point.y + 1) + " · " +
            (spriteSource.index(key) < 0 ? "clear" : key.toUpperCase() + " " + sheet.colors[spriteSource.index(key)]);
        if (cell.textContent !== label) cell.textContent = label;
    }
    function pixels(target, rows) {
        const ctx = target.getContext("2d");
        ctx.clearRect(0, 0, target.width, target.height);
        for (const [y, row] of rows.entries()) {
            for (let x = 0; x < row.length; x++) {
                const color = sheet.colors[spriteSource.index(row[x])];
                if (!color) continue;
                ctx.fillStyle = color;
                ctx.fillRect(x, y, 1, 1);
            }
        }
    }
    function sample() {
        const frame = timer ? playingFrame : sheet.frame;
        pixels(preview, spriteSource.pose(sheet, frame));
        preview.dataset.pose = String(frame);
    }
    function stop() {
        clearInterval(timer);
        timer = undefined;
        play.textContent = "Play poses";
    }
    function start() {
        stop();
        playingFrame = sheet.frame;
        play.textContent = "Pause";
        timer = setInterval(() => {
            if (!dialog.open || !dialog.isConnected) return stop();
            playingFrame = (playingFrame + 1) % frames.length;
            sample();
        }, 1000 / Number(rate.value));
        sample();
    }
    function paint() {
        const ctx = canvas.getContext("2d");
        const unit = canvas.width / preview.width, lines = $("#sprite-lines").checked;
        const rows = spriteSource.pose(sheet, sheet.frame);
        for (const [y, row] of rows.entries()) {
            for (let x = 0; x < row.length; x++) {
                const color = sheet.colors[spriteSource.index(row[x])];
                ctx.fillStyle = color || ((x + y) % 2 ? "#e2e6ed" : "#f8f9fb");
                ctx.fillRect(x * unit, y * unit, unit, unit);
            }
        }
        if (lines && unit >= 5) {
            ctx.fillStyle = "#23304640";
            for (let x = unit; x < canvas.width; x += unit) ctx.fillRect(x, 0, 1, canvas.height);
            for (let y = unit; y < canvas.height; y += unit) ctx.fillRect(0, y, canvas.width, 1);
        }
        if (hover || document.activeElement === canvas) {
            const thin = unit >= 14 ? 2 : 1;
            ctx.lineWidth = thin;
            ctx.strokeStyle = "#172439";
            ctx.strokeRect(point.x * unit + thin / 2, point.y * unit + thin / 2, unit - thin, unit - thin);
            ctx.strokeStyle = "#fff";
            if (unit > thin * 3) ctx.strokeRect(point.x * unit + 1.5 * thin, point.y * unit + 1.5 * thin,
                unit - 3 * thin, unit - 3 * thin);
        }
        if (sheet.layout) {
            frames.selectedIndex = sheet.frame;
            duplicate.textContent = "Copy to pose " + ((sheet.frame + 1) % frames.length + 1);
        }
        sample();
        announce(rows);
    }
    function choose(entry) {
        stop();
        sheet = entry;
        sheet.frame ??= 0;
        sheet.undo ??= [];
        sheet.redo ??= [];
        hover = false;
        point = {x: 0, y: 0};
        mode = "pen";
        ink = 0;
        const pose = spriteSource.pose(entry, sheet.frame);
        const w = preview.width = pose[0].length, h = preview.height = pose.length;
        $("#sprite-poses").hidden = $("#sprite-animation").hidden = !sheet.layout;
        $("#sprite-save span").textContent = sheet.layout ? "Sheet PNG" : "PNG";
        $("#sprite-save").title = sheet.layout ? "Save all poses in one PNG" : "Save this sprite as a PNG";
        frames.replaceChildren();
        if (sheet.layout) {
            const count = sheet.layout.rows * sheet.layout.columns;
            frames.replaceChildren(...Array.from({length: count}, (_, i) =>
                new Option("Pose " + (i + 1) + " of " + count, String(i))));
            rate.value = "6";
        }
        canvas.width = w;
        canvas.height = h;
        resize.disconnect();
        resize.observe(canvas.parentElement);
        choice.replaceChildren(...project.entries.map((item, i) => {
            const {columns, rows} = item.layout || {columns: 1, rows: 1};
            const poses = item.layout ? columns * rows + " poses of " : "";
            const size = item.rows[0].length / columns + " × " + item.rows.length / rows;
            return new Option(item.name + " · " + poses + size +
                (item.line ? " · line " + item.line : " · new"), String(i));
        }));
        for (const n of [8, 16, 24, 32]) choice.add(new Option("+ New " + n + " × " + n, "new-" + n));
        for (const [n, count] of [[8, 2], [16, 2], [16, 4]]) {
            choice.add(new Option("+ New " + n + " × " + n + " · " + count + " poses", "new-" + n + "-" + count));
        }
        choice.value = String(project.entries.indexOf(entry));
        swatches();
        historyButtons();
        paint();
    }

    $("#open-sprites").onclick = () => {
        source = editor.value;
        file = currentFile();
        project = spriteSource.read(source);
        if (!project.prefix) {
            notify("Add use lantern; to edit a sprite.");
            return;
        }
        const current = project.entries.find(entry =>
            editor.selectionStart >= entry.start && editor.selectionStart <= entry.end);
        choose(current || project.entries[0] || spriteSource.create(project, 8));
        visible(false);
        dialog.showModal();
        dialog.scrollTop = 0;
    };
    choice.onchange = () => {
        endStroke();
        if (choice.value.startsWith("new-")) {
            if (!sheet.rowTokens && !sheet.undo.length && !sheet.redo.length) {
                project.entries.splice(project.entries.indexOf(sheet), 1);
                project.names.delete(sheet.name);
            }
            const [size, count] = choice.value.slice(4).split("-").map(Number);
            choose(spriteSource.create(project, size, count));
        } else choose(project.entries[Number(choice.value)]);
    };
    for (const button of tools) button.onclick = () => select(button.dataset.paint);
    $("#sprite-undo").onclick = () => restore(sheet.undo, sheet.redo);
    $("#sprite-redo").onclick = () => restore(sheet.redo, sheet.undo);
    $("#sprite-lines").onchange = paint;
    frames.onchange = () => {
        endStroke();
        stop();
        sheet.frame = frames.selectedIndex;
        paint();
    };
    duplicate.onclick = () => modify(() => {
        stop();
        const next = (sheet.frame + 1) % frames.length;
        spriteSource.putPose(sheet, next, spriteSource.pose(sheet, sheet.frame));
        sheet.frame = next;
    });
    play.onclick = () => {
        if (timer) { stop(); sample(); }
        else start();
    };
    rate.onchange = () => { if (timer) start(); };
    $("#sprite-flip").onclick = () => modify(() => editPose(rows => {
        for (let i = 0; i < rows.length; ++i) rows[i] = [...rows[i]].reverse().join("");
    }));
    $("#sprite-turn").onclick = () => modify(() => editPose(rows => rows.reverse()));
    $("#sprite-add").onclick = () => modify(() => {
        if (sheet.colors.length === 16) return;
        ink = sheet.colors.push("#ef8455") - 1;
        mode = "pen";
        swatches();
        hex.focus();
        hex.select();
    });
    picker.onchange = () => recolor(picker.value);
    hex.onchange = () => recolor(hex.value);
    hex.onkeydown = event => {
        if (event.key === "Enter") { event.preventDefault(); hex.blur(); canvas.focus(); }
    };
    $("#sprite-save").onclick = () => {
        const name = sheet.name + ".png";
        const image = document.createElement("canvas");
        image.width = sheet.rows[0].length;
        image.height = sheet.rows.length;
        pixels(image, sheet.rows);
        image.toBlob(blob => {
            if (blob) download(name, blob, "image/png");
            else info.textContent = "Could not encode this sprite.";
        });
    };
    function hit(event) {
        const rect = canvas.getBoundingClientRect();
        const x = Math.floor((event.clientX - rect.left) / rect.width * preview.width);
        const y = Math.floor((event.clientY - rect.top) / rect.height * preview.height);
        return x >= 0 && x < preview.width && y >= 0 && y < preview.height ? {x, y} : null;
    }
    function dab(target) {
        editPose(rows => {
            if (mode === "fill" && target !== -1) spriteSource.fill(rows, point, target);
            else spriteSource.stroke(rows, point, point, target);
        });
    }
    function endStroke(event) {
        if (!drag || (event && drag.id !== event.pointerId)) return;
        const {before, id} = drag;
        drag = null;
        if (canvas.hasPointerCapture(id)) canvas.releasePointerCapture(id);
        remember(before);
    }
    canvas.oncontextmenu = event => event.preventDefault();
    canvas.onpointerdown = event => {
        const pos = hit(event);
        if (drag || !pos || ![0, 2].includes(event.button)) return;
        event.preventDefault();
        canvas.focus({preventScroll: true});
        point = pos;
        canvas.setPointerCapture(event.pointerId);
        const target = mode === "erase" || event.button === 2 ? -1 : ink;
        drag = {id: event.pointerId, before: snapshot(), last: pos, target, fill: mode === "fill" && target >= 0};
        dab(target);
        paint();
    };
    canvas.onpointermove = event => {
        if (drag && drag.id !== event.pointerId) return;
        const pos = hit(event);
        hover = !!pos;
        if (!pos) {
            if (drag) drag.last = null;
            return;
        }
        if (point.x === pos.x && point.y === pos.y && drag?.last) return;
        point = pos;
        if (drag && !drag.fill) {
            editPose(rows => spriteSource.stroke(rows, drag.last || pos, pos, drag.target));
            drag.last = pos;
        }
        paint();
    };
    canvas.onpointerup = canvas.onpointercancel = canvas.onlostpointercapture = endStroke;
    canvas.onpointerleave = () => { hover = false; paint(); };
    canvas.onfocus = canvas.onblur = paint;
    canvas.onkeydown = event => {
        if (drag || event.altKey || event.ctrlKey || event.metaKey) return;
        const moves = {ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0]};
        if (Object.hasOwn(moves, event.key)) {
            const [dx, dy] = moves[event.key];
            point.x = Math.min(preview.width - 1, Math.max(0, point.x + dx));
            point.y = Math.min(preview.height - 1, Math.max(0, point.y + dy));
            paint();
        } else if (event.key === " " || event.key === "Enter") {
            modify(() => dab(mode === "erase" ? -1 : ink));
        } else if (event.key === "Delete" || event.key === "Backspace") {
            modify(() => dab(-1));
        } else if (/^[0-9a-f]$/i.test(event.key) && spriteSource.index(event.key) < sheet.colors.length) {
            select(mode === "erase" ? "pen" : mode, spriteSource.index(event.key));
        } else return;
        event.preventDefault();
    };
    dialog.onkeydown = event => {
        if (event.target === hex || !(event.ctrlKey || event.metaKey)) return;
        if (!["z", "y"].includes(event.key.toLowerCase())) return;
        event.preventDefault();
        if (event.shiftKey || event.key.toLowerCase() === "y") restore(sheet.redo, sheet.undo);
        else restore(sheet.undo, sheet.redo);
    };
    function save(run) {
        endStroke();
        if (file !== currentFile() || source !== editor.value) {
            info.textContent = "The source changed. Close the pixel editor and reopen it to load the current code.";
            return;
        }
        const text = spriteSource.write(source, project);
        if (new TextEncoder().encode(text).length > 32768) {
            info.textContent = "The edited program exceeds 32 KiB. Download a PNG or reduce the source size first.";
            return;
        }
        dialog.close();
        apply(text, run, project.entries.indexOf(sheet));
    }
    $("#sprite-apply").onclick = () => save(false);
    $("#sprite-run").onclick = () => save(true);
    $("#sprite-close").onclick = $("#sprite-cancel").onclick = () => dialog.close();
    dialog.onclose = () => {
        if (dialog.open) return;
        stop();
        resize.disconnect();
        endStroke();
        visible(true);
    };
    return () => { stop(); resize.disconnect(); };
}
