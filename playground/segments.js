// SPDX-License-Identifier: GPL-3.0-only
// A view retains a snapshot and a generator, never an iterator or an execution
// context. A second loop starts at the beginning, even after an early break.
class SegmentView {
    constructor(type, generate, ...args) {
        this.type = type;
        this.generate = generate;
        this.args = args;
    }
    [Symbol.iterator]() { return this.generate(...this.args); }
}

// A call used as a complete loop source can stream its items. A stored list
// and an indexed or sliced result still materialize as usual.
const LOOP_VIEWS = new Map([
    ["text.lines", "text.iter_lines"], ["text.codepoints", "text.iter_codepoints"],
    ["text_words", "text.iter_words"], ["text_split", "text.iter_split"],
    ["bytes.line_range", "bytes.iter_line_range"], ["bytes.first_lines", "bytes.iter_first_lines"]
]);

function* codepoints(text) {
    for (const ch of text) yield BigInt(ch.codePointAt(0));
}

function* mappedCodepoints(text, upper) {
    for (const ch of text) yield* codepoints(upper ? ch.toUpperCase() : ch.toLowerCase());
}

function* wordParts(text) {
    for (const match of text.matchAll(/[^\p{White_Space}]+/gu)) yield match[0];
}

function* splitParts(text, separator) {
    if (!separator) {
        yield "";
        yield* text;
        yield "";
        return;
    }
    let start = 0;
    for (;;) {
        const end = text.indexOf(separator, start);
        if (end < 0) break;
        yield text.slice(start, end);
        start = end + separator.length;
    }
    yield text.slice(start);
}

// Select a one-based inclusive range. Only strip CR when it is part of
// CRLF. A final LF terminates the last line and adds no trailing empty one.
function* lineParts(data, first = 1n, last = MAX_INT, keep = false) {
    if (first < 1n || first > last || first > data.length) return;
    const text = typeof data === "string";
    let start = 0;
    for (let n = 1n; start < data.length && n <= last; n++) {
        const end = data.indexOf(text ? "\n" : 10, start);
        if (end < 0) {
            if (n >= first) yield data.slice(start);
            return;
        }
        if (n >= first) {
            const cr = end > start && data[end - 1] === (text ? "\r" : 13);
            yield data.slice(start, keep ? end + 1 : end - Number(cr));
        }
        start = end + 1;
    }
}

function* trimmedLines(text) {
    for (const line of lineParts(text)) {
        const item = line.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, "");
        if (item) yield item;
    }
}

function* blocks(data, width, step, end) {
    for (let i = 0; i < end; i += step) yield data.slice(i, i + width);
}

function segmentBindings(vm, def) {
    def("text.iter_trimmed_lines", "text", s => new SegmentView("text.TrimmedLines", trimmedLines, s));
    def("text.iter_lines", "text", s => new SegmentView("text.Lines", lineParts, s));
    def("text.iter_words", "text", s => new SegmentView("text.Words", wordParts, s));
    def("text.iter_split", "text text", (s, sep) => new SegmentView("text.Split", splitParts, s, sep));
    def("text.iter_codepoints", "text", s => new SegmentView("text.Codepoints", codepoints, s));
    def("text.iter_lowercase", "text", s => new SegmentView("text.Lowercase", mappedCodepoints, s, false));
    def("text.iter_uppercase", "text", s => new SegmentView("text.Uppercase", mappedCodepoints, s, true));
    for (const mode of ["chunks", "chunks_exact", "windows"]) {
        def("bytes." + mode, "bytes int", (data, size, at) => {
            if (!size) throw new Diagnostic(at, "byte segment width must be non-zero");
            // Sizes larger than the buffer have the same behavior on every target.
            const width = Math.min(Number(size), data.length + 1);
            if (mode === "windows")
                return new SegmentView("bytes.Windows", blocks, data, width, 1, data.length - width + 1);
            const stop = mode === "chunks" ? data.length : data.length - data.length % width;
            return new SegmentView("bytes.Chunks", blocks, data, width, width, stop);
        });
    }
    def("bytes.iter_first_lines", "bytes int", (data, count) =>
        new SegmentView("bytes.Lines", lineParts, data, 1n, count, true));
    def("bytes.iter_line_range", "bytes int int", (data, first, last) =>
        new SegmentView("bytes.Lines", lineParts, data, first, last));
    function collect(parts, at) {
        const items = [];
        for (const part of parts) {
            if (items.length === MAX_ITEMS) throw new Diagnostic(at, "collection is too large for the playground");
            items.push(vm.track(part, at));
        }
        return items;
    }
    def("text_split", "text text", (s, sep, at) => collect(splitParts(s, sep), at));
    def("text_words", "text", (s, at) => collect(wordParts(s), at));
    def("text.lines", "text", (s, at) => collect(lineParts(s), at));
    def("text.codepoints", "text", (s, at) => collect(codepoints(s), at));
    def("bytes.first_lines", "bytes int", (data, count, at) =>
        collect(lineParts(data, 1n, count, true), at));
    def("bytes.line_range", "bytes int int", (data, first, last, at) =>
        collect(lineParts(data, first, last), at));
}
