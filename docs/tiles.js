// SPDX-License-Identifier: GPL-3.0-only
"use strict";

// IDs in the source are integers. The editor reuses the pixel tools'
// strokes and flood fill, with "." for empty cells and "0" for tile 1.
const tileSource = (() => {
    const scan = typeof module !== "undefined" ? require("./highlight.js").lanternSource : lanternSource;
    const sprites = typeof module !== "undefined" ? require("./sprites.js") : spriteSource;
    const number = text => /^(?:\d(?:_?\d)*|0x[\da-fA-F](?:_?[\da-fA-F])*)$/.test(text)
        ? Number(text.replaceAll("_", "")) : NaN;
    const id = key => sprites.index(key) + 1;

    // Only read assets named by a literal embed_text. No RustV code runs
    // in the editor. Keep byte-for-byte layout around every changed ID.
    function boardAsset(asset, bytes, count) {
        if (!bytes || bytes.length > 131072) return;
        let original, matrix;
        try {
            original = new TextDecoder("utf-8", {fatal: true, ignoreBOM: true}).decode(bytes);
            if (/[^\d, \t\r\n\[\]]/.test(original)) return;
            matrix = JSON.parse(original);
        } catch { return; }
        if (!Array.isArray(matrix) || !matrix.length || matrix.length > 64) return;
        const rows = [];
        for (const row of matrix) {
            if (!Array.isArray(row) || !row.length || row.length > 64 || row.length !== matrix[0].length ||
                !row.every(n => Number.isInteger(n) && n >= 0 && n <= count)) return;
            rows.push(row.map(n => sprites.mark(n - 1)).join(""));
        }
        const cells = Array.from(original.matchAll(/\d+/g), m => ({at: m.index, text: m[0]}));
        return {asset, original, rows, cells};
    }

    function read(source, files = [], file = "main.rv") {
        const {tokens, names, prefix} = scan(source);
        const entries = [];
        if (!prefix) return {entries, names};
        const word = i => tokens[i]?.text;
        const call = (i, name) => [prefix, "lantern"].includes(word(i)) && word(i + 1) === "." &&
            word(i + 2) === name && word(i + 3) === "(" && word(i - 1) !== ".";
        const images = new Map(sprites.read(source).entries.map(entry => [entry.start, entry]));
        const pairs = new Map(), stack = [], close = new Map([["(", ")"], ["[", "]"], ["{", "}"]]);
        for (let i = 0; i < tokens.length; ++i) {
            if (close.has(word(i))) stack.push(i);
            else if (stack.length && word(i) === close.get(word(stack.at(-1)))) pairs.set(stack.pop(), i);
        }

        // Preview immutable local stamps. Computed sprites can still be
        // painted by ID, without evaluating any of the user's code.
        const scopes = [new Map()], assets = new Map(files);
        const directory = file.slice(0, file.lastIndexOf("/") + 1);
        function binding(name) {
            for (let i = scopes.length - 1; i >= 0; --i) {
                if (scopes[i].has(name)) return scopes[i].get(name);
            }
        }
        function embedded(i) {
            const kind = [":", "list", "<", "list", "<", "int", ">", ">", "=", "json", ".", "decode", "(", "embed_text", "("];
            if (!kind.every((text, j) => word(i + j) === text)) return;
            i += kind.length;
            const match = /^"([^"\\]+\.json)"$/.exec(word(i++));
            if (!match || ![")", ")", "?", ";"].every((text, j) => word(i + j) === text)) return;
            return directory + match[1];
        }
        function stamp(i) {
            if (!call(i, "sprite") || !call(i + 4, "pixel_art")) return;
            const end = pairs.get(i + 7);
            if (word(end + 1) === "?" && word(end + 2) === ")" && word(end + 3) === ";") {
                return images.get(tokens[i + 4].at);
            }
        }
        function literal(i, name) {
            let cursor = i + 4;
            const take = text => word(cursor) === text && ++cursor;
            function argument() {
                const start = cursor;
                while (cursor < tokens.length && word(cursor) !== ",") {
                    if ([")", "]", "}", ";"].includes(word(cursor))) return;
                    cursor = (pairs.get(cursor) ?? cursor) + 1;
                }
                if (start < cursor && take(",")) return cursor === start + 2 ? number(word(start)) : NaN;
            }
            if (argument() === undefined) return;
            const width = argument(), height = argument();
            if (width === undefined || height === undefined || !take("[")) return;
            const tiles = [];
            while (cursor < tokens.length && word(cursor) !== "]") {
                const key = word(cursor++);
                if (tiles.length === 16 || !/^[A-Za-z_]\w*$/.test(key)) return;
                tiles.push({name: key, image: binding(key)?.picture});
                if (!take(",")) break;
            }
            if (!tiles.length || !take("]") || !take(",")) return;
            if (word(cursor) !== "[") {
                const asset = binding(word(cursor++))?.asset;
                if (!asset || entries.some(entry => entry.asset === asset)) return;
                take(",");
                if (!take(")")) return;
                const data = boardAsset(asset, assets.get(asset), tiles.length);
                if (!data) return;
                return {name, line: tokens[i].line, start: tokens[i].at, end: tokens[cursor - 1].at + 1,
                    width, height, tiles, ...data};
            }
            take("[");
            const rows = [], cells = [];
            while (take("[")) {
                let row = "";
                while (cursor < tokens.length && word(cursor) !== "]") {
                    const cell = tokens[cursor++], value = number(cell.text);
                    if (!Number.isInteger(value) || value > tiles.length || row.length === 64) return;
                    row += sprites.mark(value - 1);
                    cells.push(cell);
                    if (!take(",")) break;
                }
                if (!row || rows.length === 64 || (rows.length && rows[0].length !== row.length) || !take("]")) return;
                rows.push(row);
                if (!take(",")) break;
            }
            if (!rows.length || !take("]")) return;
            take(",");
            if (!take(")")) return;
            return {name, line: tokens[i].line, start: tokens[i].at, end: tokens[cursor - 1].at + 1,
                width, height, rows, cells, tiles};
        }

        let owner = "Map";
        for (let i = 0; i < tokens.length; ++i) {
            if (word(i) === "fn" && word(i + 2) === "(") owner = word(i + 1);
            if (word(i) === "{") scopes.push(new Map());
            if (word(i) === "}" && scopes.length > 1) scopes.pop();
            if (word(i) === "let") {
                const key = i + (word(i + 1) === "mut" ? 2 : 1);
                scopes.at(-1).set(word(key), key === i + 1 ? {
                    picture: word(key + 1) === "=" ? stamp(key + 2) : undefined,
                    asset: embedded(key + 1)
                } : undefined);
            }
            if (!call(i, "tile_map")) continue;
            const bound = word(i - 1) === "=" &&
                (word(i - 3) === "let" || word(i - 3) === "mut" && word(i - 4) === "let");
            const entry = literal(i, bound ? word(i - 2) : owner);
            if (entry) entries.push(entry);
        }
        return {entries, names, prefix};
    }

    // A new map is an ordinary function. It can be reused by any scene.
    function create(project, columns, rows) {
        if (![rows, columns].every(n => Number.isInteger(n) && n > 0 && n <= 64)) throw new RangeError("Invalid map size");
        function unique(base) {
            let name = base, i = 1;
            while (project.names.has(name)) name = base + "_" + ++i;
            project.names.add(name);
            return name;
        }
        const tiles = [
            ["meadow", ["0000", "0100", "0000", "0001"], ["#88c870", "#b6df82"]],
            ["stream", ["0000", "0110", "0000", "1000"], ["#32a5bf", "#88e4da"]],
            ["trail", ["0000", "0010", "0000", "0100"], ["#f3cb82", "#dba56e"]],
            ["pine", ["00200", "02220", "02120", "01110", "00300"], ["#88c870", "#21605d", "#399464", "#814545"]],
        ].map(([name, rows, colors]) => ({name: unique(name), image: {rows, colors}}));
        const entry = {name: unique("landscape"), rows: Array(rows).fill("0".repeat(columns)), width: 16, height: 16, tiles};
        project.entries.push(entry);
        return entry;
    }

    function helper(art, entry) {
        const lines = [`fn ${entry.name}() -> result<${art}.TileMap> {`];
        for (const {name, image} of entry.tiles) {
            lines.push(`    let ${name} = ${art}.sprite(${art}.pixel_art(`,
                `        [${image.rows.map(row => '"' + row + '"').join(", ")}], ` +
                `[${image.colors.map(color => "0x" + color.slice(1)).join(", ")}])?);`);
        }
        lines.push(`    ${art}.tile_map(${art}.Vec2(0.0, 0.0), ${entry.width}, ${entry.height}, ` +
            `[${entry.tiles.map(tile => tile.name).join(", ")}], [`);
        for (const row of entry.rows) lines.push(`        [${Array.from(row, id).join(", ")}],`);
        return lines.concat("    ])", "}", "").join("\n");
    }

    // Only replace changed number tokens. Preserve comments, whitespace,
    // spelling and offsets even for several boards with identical rows.
    function write(source, {entries, prefix}) {
        const parts = [], helpers = [];
        let offset = 0;
        for (const entry of entries) {
            if (entry.asset) continue;
            if (!entry.cells) { helpers.push(helper(prefix, entry)); continue; }
            const keys = entry.rows.join("");
            entry.cells.forEach((token, i) => {
                const next = id(keys[i]);
                if (next === number(token.text)) return;
                parts.push(source.slice(offset, token.at), token.text.startsWith("0x") ? "0x" + next.toString(16) : String(next));
                offset = token.at + token.text.length;
            });
        }
        parts.push(source.slice(offset));
        if (helpers.length) {
            const newline = source.includes("\r\n") ? "\r\n" : "\n";
            if (!source.endsWith("\n")) parts.push(newline);
            parts.push(newline, helpers.join("\n").replaceAll("\n", newline));
        }
        return parts.join("");
    }
    function writeFiles(files, {entries}) {
        const edits = new Map();
        for (const entry of entries) {
            if (!entry.asset) continue;
            const text = write(entry.original, {entries: [{...entry, asset: null}]});
            if (text !== entry.original) edits.set(entry.asset, new TextEncoder().encode(text));
        }
        if (!edits.size) return files;
        return files.map(pair => edits.has(pair[0]) ? [pair[0], edits.get(pair[0])] : pair);
    }
    return {read, create, write, writeFiles, id};
})();
if (typeof module !== "undefined") module.exports = tileSource;
