// SPDX-License-Identifier: GPL-3.0-only
"use strict";

function tilePanel() {
    return '<dialog id="tile-panel" class="paint-panel" aria-labelledby="tile-title">' +
        '<header><h2 id="tile-title">Tile map</h2>' +
        '<button class="icon-button" id="tile-close" aria-label="Discard and close">' + icon("close") + '</button></header>' +
        '<div class="paint-top"><select id="tile-choose" aria-label="Choose or add a map"></select>' +
        '<div><button id="tile-undo" title="Undo (Ctrl or Command + Z)">' + icon("back") + 'Undo</button>' +
        '<button id="tile-redo" title="Redo (Ctrl or Command + Shift + Z)">Redo' + icon("arrow") + '</button></div></div>' +
        '<div class="paint-main"><div class="paint-left"><div class="paint-bed">' +
        '<canvas id="tile-grid" role="application" tabindex="0" aria-label="Map grid" ' +
        'aria-describedby="tile-help tile-cell"></canvas></div>' +
        '<div class="paint-readout"><span id="tile-cell" aria-live="polite"></span>' +
        '<label><input type="checkbox" id="tile-lines" checked> Grid</label></div></div>' +
        '<div class="paint-right"><div class="paint-tools" role="group" aria-label="Map tools">' +
        '<button data-tile-mode="pen">Paint</button><button data-tile-mode="fill">Fill</button>' +
        '<button data-tile-mode="erase">Erase</button></div>' +
        '<div class="paint-section"><h3>Tiles</h3><button id="tile-png">' + icon("download") + 'PNG</button></div>' +
        '<div id="tile-palette" role="group" aria-label="Tile brushes"></div>' +
        '<p id="tile-help">Drag to paint. Right-click to erase. Move with the arrow keys, ' +
        'paint with Space and erase with Delete. Pick a tile with 1–9.</p></div></div>' +
        '<div id="tile-info" role="status"></div>' +
        '<footer><button id="tile-cancel">Cancel</button><button class="button outline" id="tile-apply">Apply</button>' +
        '<button class="button primary" id="tile-run">' + icon("play") + 'Apply &amp; run</button></footer></dialog>';
}

function editTiles(editor, visible, apply, currentFile, currentFiles) {
    const dialog = $("#tile-panel"), grid = $("#tile-grid"), bed = grid.parentElement;
    const choice = $("#tile-choose"), palette = $("#tile-palette"), info = $("#tile-info"), cell = $("#tile-cell");
    const lines = $("#tile-lines"), png = $("#tile-png"), tools = $$("[data-tile-mode]");
    const undo = $("#tile-undo"), redo = $("#tile-redo");
    let project, source, file, files, map, point, brush, mode, drag, hover, pictures;
    const resize = new ResizeObserver(paint);
    const size = entry => entry.rows[0].length + " × " + entry.rows.length;

    function stamp({image}, i) {
        const canvas = document.createElement("canvas");
        canvas.setAttribute("aria-hidden", "true");
        canvas.width = image?.rows[0].length || 32;
        canvas.height = image?.rows.length || 32;
        const ctx = canvas.getContext("2d");
        if (image) {
            image.rows.forEach((row, y) => [...row].forEach((key, x) => {
                const index = spriteSource.index(key);
                if (index < 0) return;
                ctx.fillStyle = image.colors[index];
                ctx.fillRect(x, y, 1, 1);
            }));
        } else {
            ctx.fillStyle = "hsl(" + (i * 83 + 206) % 360 + " 47% 34%)";
            ctx.fillRect(0, 0, 32, 32);
            ctx.font = "bold 18px sans-serif";
            ctx.textAlign = "center";
            ctx.fillStyle = "#fff";
            ctx.fillText(String(i + 1), 16, 23);
        }
        return canvas;
    }

    function draw(ctx, w, h, preview) {
        ctx.imageSmoothingEnabled = false;
        map.rows.forEach((row, y) => {
            for (let x = 0; x < row.length; x++) {
                if (preview) {
                    ctx.fillStyle = (x + y) % 2 ? "#20354b" : "#253c54";
                    ctx.fillRect(x * w, y * h, w, h);
                }
                const sprite = pictures[spriteSource.index(row[x])];
                if (sprite) ctx.drawImage(sprite, x * w, y * h, w, h);
                if (preview && lines.checked) {
                    ctx.strokeStyle = "#f4ffff44";
                    ctx.strokeRect(x * w + .5, y * h + .5, w, h);
                }
            }
        });
    }

    function paint() {
        if (!dialog.open) return;
        const columns = map.rows[0].length, rows = map.rows.length;
        const aspect = map.width > 0 && map.height > 0 ? Math.min(4, Math.max(.25, map.width / map.height)) : 1;
        const scale = Math.min((bed.clientWidth - 24) / columns / aspect, (bed.clientHeight - 24) / rows);
        const w = Math.max(2, Math.round(scale * aspect * 2)), h = Math.max(2, Math.round(scale * 2));
        grid.width = columns * w;
        grid.height = rows * h;
        const ctx = grid.getContext("2d");
        draw(ctx, w, h, true);
        const {x, y} = point;
        if (hover || document.activeElement === grid) {
            ctx.lineWidth = 4;
            ctx.strokeStyle = "#18324c";
            ctx.strokeRect(x * w, y * h, w, h);
            ctx.lineWidth = 3;
            ctx.strokeStyle = "#fff2af";
            ctx.strokeRect(x * w + 2, y * h + 2, w - 4, h - 4);
        }
        const tile = tileSource.id(map.rows[y][x]);
        const description = x + ", " + y + " · " + (tile ? tile + " " + map.tiles[tile - 1].name : "empty");
        if (cell.textContent !== description) cell.textContent = description;
        undo.disabled = !map.undo.length;
        redo.disabled = !map.redo.length;
    }

    function select(tool, index = brush) {
        mode = tool;
        brush = index;
        for (const item of tools) item.setAttribute("aria-pressed", item.dataset.tileMode === mode);
        Array.from(palette.children).forEach((button, i) => button.setAttribute("aria-pressed", i === brush && mode !== "erase"));
    }

    function choose(entry) {
        map = entry;
        map.undo ??= [];
        map.redo ??= [];
        point = {x: 0, y: 0};
        hover = false;
        choice.replaceChildren();
        for (const [i, layer] of project.entries.entries()) {
            const at = layer.line ? " · line " + layer.line : " · new";
            choice.add(new Option((layer.asset || layer.name) + " · " + size(layer) + at, String(i)));
        }
        for (const dims of ["8 × 8", "12 × 6", "16 × 9", "24 × 16", "32 × 18"]) {
            choice.add(new Option("+ New map · " + dims, dims));
        }
        choice.value = String(project.entries.indexOf(map));
        pictures = map.tiles.map(stamp);
        palette.replaceChildren();
        for (const [i, tile] of map.tiles.entries()) {
            const button = document.createElement("button"), label = document.createElement("span");
            label.textContent = (i + 1) + " " + tile.name;
            button.title = label.textContent + (tile.image ? "" : " · computed sprite");
            button.append(pictures[i], label);
            button.onclick = () => select(mode === "fill" ? mode : "pen", i);
            palette.append(button);
        }
        select("pen", 0);
        const width = map.width * map.rows[0].length, height = map.height * map.rows.length;
        const missing = map.tiles.some(tile => !tile.image);
        png.disabled = missing || !(width > 0 && height > 0 && width <= 4096 && height <= 4096 && width * height <= 4194304);
        png.title = missing ? "PNG needs literal sprites." : png.disabled ?
            "PNG needs literal tile dimensions, sides up to 4096 pixels and up to 4 megapixels." :
            "Save the transparent map at " + width + " × " + height + " pixels";
        const added = project.entries.filter(layer => !layer.cells).map(layer => layer.name + "()");
        info.textContent = added.length ?
            "Apply adds " + added.join(", ") + " to " + file + ". Draw with " +
                project.prefix + ".draw_map(page, " + added.at(-1) + "?)?;" :
            "Apply changes tile IDs in " + (map.asset || file) + ". Empty tiles show the background." +
                (missing ? " Numbers stand in for computed sprites. Run to see them." : "");
        paint();
    }

    function remember(before) {
        if (before.every((row, i) => row === map.rows[i])) return;
        map.undo.push(before);
        if (map.undo.length > 100) map.undo.shift();
        map.redo.length = 0;
    }
    function finish(event) {
        if (!drag || event && event.pointerId !== drag.pointer) return;
        remember(drag.before);
        drag = undefined;
        paint();
    }
    function restore(forward) {
        finish();
        const from = forward ? map.redo : map.undo;
        if (!from.length) return;
        (forward ? map.undo : map.redo).push(map.rows);
        map.rows = from.pop();
        paint();
    }
    function dab(ink) {
        if (mode === "fill") spriteSource.fill(map.rows, point, ink);
        else spriteSource.stroke(map.rows, point, point, ink);
    }
    function position(event) {
        const {left, top, width, height} = grid.getBoundingClientRect();
        const index = (at, extent, count) => Math.max(0, Math.min(count - 1, Math.floor(at / extent * count)));
        return {x: index(event.clientX - left, width, map.rows[0].length),
            y: index(event.clientY - top, height, map.rows.length)};
    }

    grid.oncontextmenu = event => event.preventDefault();
    grid.onpointerdown = event => {
        if (drag || ![0, 2].includes(event.button)) return;
        event.preventDefault();
        grid.focus({preventScroll: true});
        point = position(event);
        const ink = mode === "erase" || event.button === 2 ? -1 : brush;
        drag = {pointer: event.pointerId, last: point, ink, before: map.rows.slice()};
        grid.setPointerCapture(event.pointerId);
        dab(ink);
        paint();
    };
    grid.onpointermove = event => {
        if (drag && drag.pointer !== event.pointerId) return;
        hover = true;
        const next = position(event);
        if (point.x === next.x && point.y === next.y) return;
        point = next;
        if (drag && mode !== "fill") {
            spriteSource.stroke(map.rows, drag.last, point, drag.ink);
            drag.last = point;
        }
        paint();
    };
    grid.onpointerup = grid.onpointercancel = grid.onlostpointercapture = finish;
    grid.onpointerleave = () => { hover = false; paint(); };
    grid.onfocus = grid.onblur = paint;
    grid.onkeydown = event => {
        if (drag || event.altKey || event.ctrlKey || event.metaKey) return;
        const moves = {ArrowUp: [0, -1], ArrowDown: [0, 1], ArrowLeft: [-1, 0], ArrowRight: [1, 0]};
        if (Object.hasOwn(moves, event.key)) {
            const [dx, dy] = moves[event.key];
            point.x = Math.max(0, Math.min(point.x + dx, map.rows[0].length - 1));
            point.y = Math.max(0, Math.min(point.y + dy, map.rows.length - 1));
        } else if ([" ", "Enter", "Delete", "Backspace"].includes(event.key)) {
            const before = map.rows.slice();
            dab(mode === "erase" || event.key === "Delete" || event.key === "Backspace" ? -1 : brush);
            remember(before);
        } else if (/^[1-9]$/.test(event.key) && Number(event.key) <= map.tiles.length) {
            select(mode === "fill" ? mode : "pen", Number(event.key) - 1);
        } else return;
        event.preventDefault();
        paint();
    };
    dialog.onkeydown = event => {
        if (!(event.ctrlKey || event.metaKey) || !["z", "y"].includes(event.key.toLowerCase())) return;
        event.preventDefault();
        restore(event.shiftKey || event.key.toLowerCase() === "y");
    };

    $("#open-tiles").onclick = () => {
        source = editor.value;
        file = currentFile();
        files = currentFiles();
        project = tileSource.read(source, files, file);
        if (!project.prefix) return notify("Import Lantern in this file to edit a tile map.");
        const current = project.entries.find(layer => editor.selectionStart >= layer.start && editor.selectionStart <= layer.end);
        visible(false);
        choose(current || project.entries[0] || tileSource.create(project, 12, 6));
        dialog.showModal();
        dialog.scrollTop = 0;
        resize.observe(bed);
    };
    choice.onchange = () => {
        finish();
        if (choice.value.includes("×")) {
            const [columns, rows] = choice.value.split(" × ").map(Number);
            if (!map.cells && !map.undo.length && !map.redo.length) {
                project.entries.splice(project.entries.indexOf(map), 1);
                project.names.delete(map.name);
                for (const tile of map.tiles) project.names.delete(tile.name);
            }
            choose(tileSource.create(project, columns, rows));
        } else choose(project.entries[Number(choice.value)]);
    };
    for (const button of tools) button.onclick = () => select(button.dataset.tileMode);
    undo.onclick = () => restore(false);
    redo.onclick = () => restore(true);
    lines.onchange = paint;
    png.onclick = () => {
        const image = document.createElement("canvas"), filename = map.name + ".png";
        image.width = map.width * map.rows[0].length;
        image.height = map.height * map.rows.length;
        draw(image.getContext("2d"), map.width, map.height, false);
        image.toBlob(blob => blob ? download(filename, blob, "image/png") : notify("Could not save this map."));
    };
    function save(run) {
        finish();
        if (file !== currentFile() || source !== editor.value || files !== currentFiles()) {
            info.textContent = "The project changed. Reopen the tile editor to load the current files.";
            return;
        }
        const text = tileSource.write(source, project);
        if (new TextEncoder().encode(text).length > 32768) {
            info.textContent = "This file would exceed 32 KiB. Save a PNG or choose a smaller map.";
            return;
        }
        const updated = tileSource.writeFiles(files, project);
        try { validateFiles(updated); }
        catch (error) { info.textContent = error.message; return; }
        dialog.close();
        apply(text, run, tileSource.read(text, updated, file).entries[project.entries.indexOf(map)], updated);
    }
    $("#tile-apply").onclick = () => save(false);
    $("#tile-run").onclick = () => save(true);
    $("#tile-close").onclick = $("#tile-cancel").onclick = () => dialog.close();
    dialog.onclose = () => {
        if (dialog.open) return;
        resize.disconnect();
        finish();
        visible(true);
    };
    return () => resize.disconnect();
}
