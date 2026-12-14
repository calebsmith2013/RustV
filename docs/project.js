// SPDX-License-Identifier: GPL-3.0-only
// Shared by the editor and its offline player. No upload or external ZIP code.
"use strict";
// write_bytes produces a download offer on web targets. Never navigate to
// generated content or fetch a URL supplied by the program. Keep the file
// extension for common data formats and present other output as binary.
function outputName(path) {
    const leaf = path.split(/[\\/]/).at(-1);
    let name = leaf.replace(/[\u0000-\u001f\u007f-\u009f\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069:*?"<>|]/g, "_")
        .replace(/^[.\s]+|[.\s]+$/g, "");
    if (!name || new TextEncoder().encode(name).length > 240) return "rustv-output.bin";
    if (/^(?:con|aux|prn|nul|com\d|lpt\d)(?:\.|$)/i.test(name)) name = "_" + name;
    return /\.(?:wav|png|gif|bmp|qoi|jpe?g|webp|ppm|pgm|rgba|bin|dat|rv|txt|csv|tsv|json|toml|zip)$/i.test(name)
        ? name : name + ".bin";
}

function offerOutput(button, file = null) {
    button.hidden = !file;
    button.onclick = null;
    if (!file) {
        button.textContent = "";
        button.removeAttribute("title");
        return;
    }
    const name = outputName(file.name);
    button.textContent = "Save " + name;
    button.title = "Save " + name + " (" + file.data.byteLength + " bytes)";
    button.onclick = () => download(name, file.data, "application/octet-stream");
}

function projectBase64(bytes) {
    if (bytes.toBase64) return bytes.toBase64();
    let binary = "";
    for (let i = 0; i < bytes.length; i += 8192) {
        binary += String.fromCharCode(...bytes.subarray(i, i + 8192));
    }
    return btoa(binary);
}

function projectFiles(assets) {
    const decoder = new TextDecoder("utf-8", {fatal: true, ignoreBOM: true});
    const bytes = value => Uint8Array.fromBase64 ? Uint8Array.fromBase64(value) :
        Uint8Array.from(atob(value), c => c.charCodeAt(0));
    return assets.map(([name, content]) => [decoder.decode(bytes(name)), bytes(content)]);
}

// Match Project::tests in bootstrap/workspace.rs. Only siblings of main
// and direct children of tests/ are automatically discovered by rustv test.
function isTestSource(name) {
    if (!name.endsWith(".rv")) return false;
    if (name.startsWith("tests/")) return !name.startsWith("tests/.") && !name.includes("/", 6);
    return !name.startsWith(".") && !name.includes("/") && /[._]test\.rv$/.test(name);
}

function applicationFiles(assets) {
    return assets.filter(([name]) => !isTestSource(name));
}

function sourceManifest(assets, explicit) {
    const sources = assets.map(([name]) => name).filter(name => name.endsWith(".rv"));
    if (!sources.length) return null;
    const helpers = explicit ? sources : sources.filter(name => !isTestSource(name));
    return "[package]\nsources = " + JSON.stringify(helpers) + "\n";
}

// The editor and offline gallery use exactly the same standalone page. Keep
// user text (including closing script tags) out of the HTML and JS syntax.
function projectPage(template, compiler, {source, args = [], stdin = "", assets = [], hint = "", replay, title, console: terminal}) {
    validateFiles(assets);
    assets = applicationFiles(assets);
    const encode = text => projectBase64(new TextEncoder().encode(text));
    if (terminal && (replay || hint)) throw Error("A console program cannot include game controls or replays.");
    if (terminal && (args.length > 256 || new TextEncoder().encode(args.join(" ") + stdin).length > 32768)) {
        throw Error("Use up to 256 arguments and 32 KiB of input.");
    }
    const options = {source: encode(source), args: args.map(encode),
        ...(terminal && {console: true}), stdin: encode(stdin), hint: encode(hint)};
    if (replay) options.replay = encode(replay);
    if (title) options.title = encode(title);
    if (assets.length) options.files = assets.map(([name, data]) => [encode(name), projectBase64(data)]);
    return template.replace(/@@(PROGRAM|OPTIONS)@@/g,
        (_, key) => key === "PROGRAM" ? compiler : JSON.stringify(options));
}

function validateFiles(files) {
    const names = new Set(["main.rv"]);
    let total = 0;
    if (files.length > 32) throw Error("Choose up to 32 assets.");
    for (const [name, data] of files) {
        // Keep extracted names portable and prevent absolute/parent paths.
        if (typeof name !== "string" || new TextEncoder().encode(name).length > 240 ||
            /[\\:"*?<>|\u0000-\u001f\u007f]/u.test(name) ||
            name.split("/").some(part => !part || /[. ]$/.test(part) ||
                /^(con|aux|nul|prn|com[1-9]|lpt[1-9])(\.|$)/i.test(part))) {
            throw Error('Use a relative name like "art/star.png" with no dots for folders or special characters.');
        }
        const key = name.normalize("NFC").toLowerCase();
        for (const other of names) {
            if (key === other || key.startsWith(other + "/") || other.startsWith(key + "/")) {
                throw Error(name + " conflicts with an existing file. Choose a different name.");
            }
        }
        names.add(key);
        if (!(data instanceof Uint8Array) || data.length > 131072) throw Error(name + " exceeds 128 KiB.");
        if (name.endsWith(".rv")) {
            if (data.length > 32768) throw Error(name + " exceeds 32 KiB of RustV source.");
            try { new TextDecoder("utf-8", {fatal: true}).decode(data); }
            catch { throw Error(name + " needs UTF-8 RustV source."); }
        }
        total += data.length;
    }
    if (total > 1048576) throw Error("Keep all attached files together under 1 MiB.");
}

// Both ZIP and PNG use the same reflected CRC-32 polynomial.
function projectCrc(...parts) {
    const table = Uint32Array.from({length: 256}, (_, n) => {
        for (let i = 0; i < 8; i++) n = (n >>> 1) ^ ((n & 1) ? 0xedb88320 : 0);
        return n;
    });
    let value = -1;
    for (const bytes of parts) {
        for (const byte of bytes) value = (value >>> 8) ^ table[(value ^ byte) & 255];
    }
    return ~value;
}

// Encode the original straight RGBA. Reading the canvas back can round
// translucent colors and loses RGB completely for a transparent pixel.
async function lanternPng({width, height, data}) {
    const word = n => {
        const view = new DataView(new ArrayBuffer(4));
        view.setUint32(0, n);
        return new Uint8Array(view.buffer);
    };
    const chunk = (tag, body) => {
        const kind = new TextEncoder().encode(tag);
        return [word(body.length), kind, body, word(projectCrc(kind, body))];
    };
    const header = Uint8Array.of(...word(width), ...word(height), 8, 6, 0, 0, 0);
    const row = width * 4;
    const bytes = new Uint8Array((row + 1) * height);
    for (let y = 0; y < height; y++) {
        // Leave each filter byte at zero (unfiltered row).
        bytes.set(data.subarray(y * row, (y + 1) * row), y * (row + 1) + 1);
    }
    let packed;
    if (typeof CompressionStream === "function") {
        const stream = new Blob([bytes]).stream().pipeThrough(new CompressionStream("deflate"));
        packed = new Uint8Array(await new Response(stream).arrayBuffer());
    } else {
        // Older offline browsers can store DEFLATE blocks without compression.
        packed = new Uint8Array(6 + bytes.length + 5 * Math.ceil(bytes.length / 65535));
        packed.set([0x78, 1]);
        let index = 2, low = 1, high = 0;
        for (let pos = 0; pos < bytes.length; pos += 65535) {
            const block = bytes.subarray(pos, pos + 65535), n = block.length;
            packed.set([pos + n === bytes.length, n, n >> 8, ~n, ~n >> 8], index);
            packed.set(block, index + 5);
            index += n + 5;
            for (const byte of block) {
                low = (low + byte) % 65521;
                high = (high + low) % 65521;
            }
        }
        packed.set(word((high << 16) | low), index);
    }
    return new Blob([Uint8Array.of(137, 80, 78, 71, 13, 10, 26, 10),
        ...chunk("IHDR", header), ...chunk("IDAT", packed), ...chunk("IEND", new Uint8Array())],
        {type: "image/png"});
}

function projectArchive(source, assets, explicit = false) {
    validateFiles(assets);
    const encode = text => new TextEncoder().encode(text);
    const entries = [["main.rv", encode(source)], ...assets];
    if (entries[0][1].length > 32768) throw Error("main.rv exceeds 32 KiB of RustV source.");
    // A project with nested helpers must also compile after extraction.
    // Only derive an explicit list. Never generate local dependency paths.
    const manifest = sourceManifest(assets, explicit);
    if (manifest && !assets.some(([name]) => /^RustV\.toml(?:\/|$)/i.test(name))) {
        entries.push(["RustV.toml", encode(manifest)]);
    }
    const parts = [], index = [];
    let offset = 0, directorySize = 0;
    for (const [name, data] of entries) {
        const path = encode(name);
        // Uncompressed ZIP entries with a UTF-8 path and a fixed DOS date.
        const local = new DataView(new ArrayBuffer(30));
        local.setUint32(0, 0x04034b50, true);
        local.setUint16(4, 20, true);
        local.setUint16(6, 0x800, true);
        local.setUint16(12, 33, true);
        local.setUint32(14, projectCrc(data), true);
        local.setUint32(18, data.length, true);
        local.setUint32(22, data.length, true);
        local.setUint16(26, path.length, true);
        parts.push(local, path, data);
        const central = new DataView(new ArrayBuffer(46));
        central.setUint32(0, 0x02014b50, true);
        central.setUint16(4, 20, true);
        new Uint8Array(central.buffer, 6).set(new Uint8Array(local.buffer, 4));
        central.setUint32(42, offset, true);
        index.push(central, path);
        directorySize += central.byteLength + path.length;
        offset += local.byteLength + path.length + data.length;
    }
    const footer = new DataView(new ArrayBuffer(22));
    footer.setUint32(0, 0x06054b50, true);
    footer.setUint16(8, entries.length, true);
    footer.setUint16(10, entries.length, true);
    footer.setUint32(12, directorySize, true);
    footer.setUint32(16, offset, true);
    return new Blob([...parts, ...index, footer], {type: "application/zip"});
}

function saveProject(source, assets, explicit = false) {
    if (assets.length) download("rustv-project.zip", projectArchive(source, assets, explicit), "application/zip");
    else download("main.rv", source);
}

if (typeof module !== "undefined") module.exports = {projectArchive, projectFiles, projectPage, isTestSource, applicationFiles};
