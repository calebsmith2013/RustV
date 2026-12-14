// SPDX-License-Identifier: GPL-3.0-only
// Edit literal arguments in place. No source is executed to discover images.
"use strict";
const spriteSource = (() => {
    const hex = value => "#" + value.toString(16).padStart(6, "0");
    const index = mark => mark === " " || mark === "." ? -1 : parseInt(mark, 16);
    const mark = ink => ink < 0 ? "." : ink.toString(16).toUpperCase();
    const scan = typeof module !== "undefined" ? require("./highlight.js").lanternSource : lanternSource;
    function read(source) {
        const {tokens, names, prefix} = scan(source);
        const entries = [];
        const word = i => tokens[i]?.text;
        if (!prefix) return {entries, names};
        // Read the same literal RGB declarations as Tune. Keep the source
        // token so changing a single palette never rewrites a shared color.
        const tune = typeof module !== "undefined" ? require("./tune.js") : tuneSource;
        const colorsByName = new Map();
        for (const field of tune.read(source)) {
            const color = field.type === "color" && !colorsByName.has(field.name) ? field.value : undefined;
            colorsByName.set(field.name, color);
        }
        // Recognize a sheet from either an adjacent pixel binding or a
        // direct call to a zero-argument image helper. Never run user code.
        function sheet(cursor, local) {
            const take = token => word(cursor) === token && ++cursor;
            const call = name => (take(prefix) || take("lantern")) && take(".") && take(name) && take("(");
            const count = () => /^\d+$/.test(word(cursor)) ? Number(word(cursor++)) : 0;
            if (local) {
                if (!take("?") || !take(";")) return;
                if (take("let")) {
                    take("mut");
                    if (!/^[A-Za-z_]\w*$/.test(word(cursor++)) || !take("=")) return;
                } else take("return");
            }
            if (!call("sheet") || !call("sprite")) return;
            const image = word(cursor++);
            if (local && image !== local) return;
            if (!local && (!take("(") || !take(")") || !take("?"))) return;
            take(",");
            if (!take(")") || !take(",")) return;
            const columns = count();
            if (!take(",")) return;
            const rows = count();
            take(",");
            if (take(")") && columns * rows > 1) return {image, columns, rows};
        }
        function layout(grid, pixels) {
            if (!grid) return;
            const {columns, rows} = grid;
            if (pixels[0].length % columns === 0 && pixels.length % rows === 0) return {columns, rows};
        }
        const images = new Map(), sheets = new Map(), calls = new Map();
        function literal(start, name, binding) {
            let cursor = start + 4;
            const take = token => word(cursor) === token && ++cursor;
            function array(format, limit, constants) {
                if (!take("[")) return;
                const items = [];
                while (cursor < tokens.length && word(cursor) !== "]") {
                    const token = tokens[cursor++], color = constants?.get(token.text);
                    if (items.length >= limit || (!color && !format.test(token.text))) return;
                    items.push(color ? {...token, color} : token);
                    if (!take(",")) break;
                }
                if (items.length && take("]")) return items;
            }
            const rowTokens = array(/^"[ .\da-fA-F]{1,64}"$/, 64);
            if (!rowTokens || !take(",")) return;
            const colorTokens = array(/^(?:0x[\da-fA-F](?:_?[\da-fA-F])*|\d(?:_?\d)*)$/, 16, colorsByName);
            if (!colorTokens) return;
            take(",");
            if (!take(")")) return;
            const rows = rowTokens.map(token => token.text.slice(1, -1));
            const colors = colorTokens.map(token => token.color ? parseInt(token.color.slice(1), 16) :
                Number(token.text.replaceAll("_", "")));
            if (colors.some(value => value > 0xffffff) ||
                rows.some(row => row.length !== rows[0].length ||
                    [...row].some(key => index(key) >= colors.length))) return;
            const geometry = binding && layout(sheet(cursor, binding), rows);
            const entry = {name, layout: geometry, line: tokens[start].line, start: tokens[start].at, end: tokens[cursor - 1].at + 1,
                rowTokens, colorTokens, rows, colors: colors.map(hex)};
            if (word(start - 2) === "{" && word(start - 1) === "return" &&
                word(cursor) === ";" && word(cursor + 1) === "}") images.set(name, entry);
            return entry;
        }
        // Single-sprite helpers are usually named for the picture. If a
        // function paints several, prefer each local binding over repeating
        // the enclosing function's name for every tab.
        let name = "Sprite", first = 0, firstLabel;
        for (let i = 0; i < tokens.length; i++) {
            if (word(i) === "fn" && word(i + 2) === "(") {
                name = word(i + 1);
                first = entries.length;
            }
            if (word(i + 1) === "(") calls.set(word(i), (calls.get(word(i)) || 0) + 1);
            if (word(i) === "return" && word(i - 1) === "{") {
                const grid = sheet(i + 1);
                if (grid) sheets.set(grid.image, {name, grid});
            }
            if (![prefix, "lantern"].includes(word(i)) || word(i + 1) !== "." ||
                word(i + 2) !== "pixel_art" || word(i + 3) !== "(" || word(i - 1) === ".") continue;
            // Tile maps often wrap pixel_art in a named sprite binding.
            const wrapped = [prefix, "lantern"].includes(word(i - 4)) && word(i - 3) === "." &&
                word(i - 2) === "sprite" && word(i - 1) === "(";
            let local = i - (wrapped ? 6 : 2);
            if (word(local - 1) === ":" && word(local) === "image") local -= 2;
            const binding = word(i - (wrapped ? 5 : 1)) === "=" && (word(local - 1) === "let" ||
                word(local - 1) === "mut" && word(local - 2) === "let");
            const label = binding ? word(local) : name;
            const entry = literal(i, name === "main" ? label : name, binding && !wrapped ? label : undefined);
            if (!entry) continue;
            if (entries.length === first) firstLabel = label;
            else {
                entries[first].name = firstLabel;
                entry.name = label;
            }
            entries.push(entry);
        }
        for (const [helper, {name, grid}] of sheets) {
            // Require a single definition and a single use, in either order.
            const entry = images.get(helper);
            if (!entry || calls.get(helper) !== 2) continue;
            const geometry = layout(grid, entry.rows);
            if (geometry) {
                entry.name = name;
                entry.layout = geometry;
            }
        }
        return {entries, prefix, names};
    }

    function create(project, size, columns = 1) {
        if (!Number.isInteger(size) || !Number.isInteger(columns) || size < 1 || columns < 1 || size * columns > 64) {
            throw new RangeError("A sprite sheet must fit in 64 × 64 pixels");
        }
        let name = "tile", i = 1;
        while (project.names.has(name)) name = "tile_" + (++i);
        project.names.add(name);
        const entry = {name, rows: Array(size).fill(".".repeat(size * columns)),
            colors: ["#372947", "#ec575d", "#ffb556", "#ffefae", "#49ab92", "#5287c0"]};
        if (columns > 1) entry.layout = {columns, rows: 1};
        project.entries.push(entry);
        return entry;
    }

    function helper(prefix, entry) {
        const type = prefix + ".Sprite", image = prefix + ".sprite(pixels)";
        const result = entry.layout ? "list<" + type + ">" : type;
        const value = entry.layout ? prefix + ".sheet(" + image + ", " + entry.layout.columns + ", " +
            entry.layout.rows + ")" : "ok(" + image + ")";
        return "fn " + entry.name + "() -> result<" + result + "> {\n" +
            "    let pixels = " + prefix + ".pixel_art([\n" +
            entry.rows.map(row => '        "' + row + '",\n').join("") +
            "    ], [" + entry.colors.map(color => "0x" + color.slice(1)).join(", ") + "])?;\n" +
            "    return " + value + ";\n}\n";
    }

    // Row-major order agrees with lantern.sheet. Edit just the selected
    // rectangle, so filling a background cannot leak into the next pose.
    function bounds(entry, frame) {
        const {columns, rows} = entry.layout || {columns: 1, rows: 1};
        const width = entry.rows[0].length / columns, height = entry.rows.length / rows;
        if (!Number.isInteger(frame) || frame < 0 || frame >= columns * rows) throw new RangeError("Unknown pose");
        return {x: frame % columns * width, y: Math.floor(frame / columns) * height, width, height};
    }
    function pose(entry, frame) {
        const {x, y, width, height} = bounds(entry, frame);
        return entry.rows.slice(y, y + height).map(row => row.slice(x, x + width));
    }
    function putPose(entry, frame, rows) {
        const {x, y, width, height} = bounds(entry, frame);
        if (rows.length !== height || rows.some(row => row.length !== width)) throw new RangeError("Wrong pose size");
        for (let i = 0; i < height; ++i) {
            const row = entry.rows[y + i];
            entry.rows[y + i] = row.slice(0, x) + rows[i] + row.slice(x + width);
        }
    }

    function write(source, {entries, prefix}) {
        const edits = [];
        let extra = "";
        function replace(token, text) {
            if (text !== token.text) edits.push({at: token.at, end: token.at + token.text.length, text});
        }
        for (const entry of entries) {
            const {rowTokens, rows, colors, colorTokens} = entry;
            if (!rowTokens) {
                extra += "\n" + helper(prefix, entry);
                continue;
            }
            rowTokens.forEach((token, i) => replace(token, '"' + rows[i] + '"'));
            colorTokens.forEach((token, i) => {
                if (token.color) {
                    if (token.color !== colors[i]) replace(token, "0x" + colors[i].slice(1));
                    return;
                }
                const rgb = parseInt(colors[i].slice(1), 16);
                if (Number(token.text.replaceAll("_", "")) === rgb) return;
                replace(token, token.text.startsWith("0x") ? "0x" + colors[i].slice(1) : String(rgb));
            });
            if (colors.length > colorTokens.length) {
                const last = colorTokens.at(-1), at = last.at + last.text.length;
                const text = colors.slice(colorTokens.length).map(color => ", 0x" + color.slice(1)).join("");
                edits.push({at, end: at, text});
            }
        }
        const parts = [];
        let offset = 0;
        for (const {at, end, text} of edits) {
            parts.push(source.slice(offset, at), text);
            offset = end;
        }
        parts.push(source.slice(offset));
        if (extra) parts.push(source.endsWith("\n") ? "" : "\n", extra);
        return parts.join("");
    }

    // Interpolate along the longer axis to keep a fast pen stroke connected.
    function stroke(rows, from, to, ink) {
        const dx = to.x - from.x, dy = to.y - from.y, steps = Math.max(Math.abs(dx), Math.abs(dy));
        for (let i = 0; i <= steps; i++) {
            const t = steps ? i / steps : 0;
            const x = from.x + Math.round(dx * t), y = from.y + Math.round(dy * t);
            const row = rows[y];
            if (index(row[x]) !== ink) rows[y] = row.slice(0, x) + mark(ink) + row.slice(x + 1);
        }
    }

    function fill(rows, point, ink) {
        const original = index(rows[point.y][point.x]);
        if (original === ink) return;
        const queue = [point];
        while (queue.length) {
            const {x, y} = queue.pop();
            if (index(rows[y]?.[x]) !== original) continue;
            stroke(rows, {x, y}, {x, y}, ink);
            queue.push({x: x - 1, y}, {x: x + 1, y}, {x, y: y - 1}, {x, y: y + 1});
        }
    }
    return {read, write, create, index, mark, stroke, fill, pose, putPose};
})();
if (typeof module !== "undefined") module.exports = spriteSource;
