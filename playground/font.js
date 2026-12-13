// The checked-in glyph coverage comes from tools/lantern_fonts.rv. Render
// against the game surface, independent of the browser and monitor scale.
const fonts = new Map(Object.entries(LANTERN_FONTS).map(([name, sheet]) => [
    name, {...sheet, alpha: sheet.alpha.map(data => Uint8Array.from(atob(data), c => c.charCodeAt(0)))},
]));

function fontBindings(vm, def) {
    const typeface = (font, scale) => new RecordValue("lantern.TextStyle", Object.entries({
        font, scale, letter_spacing: font === "pixel" ? 1n : 0n,
        line_spacing: 1n, align: "left", shadow: none, width: 0n,
    }));
    const pixel = scale => typeface("pixel", scale);
    const round = n => Math.sign(n) * Math.round(Math.abs(n));
    const glyph = ch => {
        const i = ch.codePointAt(0);
        if (i >= 32 && i <= 126) return i - 32;
        if (ch === "•") return 95;
        if (ch === "✓") return 96;
        if (ch === "◻") return 97;
        return 31; // ?
    };

    function layout(text, style, at, page, x, y, ink) {
        const s = Object.fromEntries(style.fields);
        for (const key of ["width", "scale", "letter_spacing", "line_spacing"]) requireType(s[key], "int", at);
        requireType(s.align, "text", at);
        requireType(s.font, "text", at);
        requireType(s.shadow, "option", at);
        const shadow = s.shadow.tag === "some" ? requireType(s.shadow.items[0], "int", at) : null;
        if (s.scale < 1n || s.scale > 32n || utf8.encode(text).length > 65536) {
            return err("Lantern text requires scale 1..=32 and at most 65536 bytes");
        }
        if (s.width > 8192n || s.letter_spacing > 64n || s.line_spacing > 64n) {
            return err("Lantern text requires a width of at most 8192 and spacing of at most 64");
        }
        const face = fonts.get(s.font);
        if (!face) return err("unknown Lantern font '" + s.font + "'");
        if (!["left", "center", "right"].includes(s.align)) return err("unknown Lantern text alignment '" + s.align + "'");
        if (page && !(Math.abs(x) <= 16384 && Math.abs(y) <= 16384)) {
            return err("Lantern coordinates must be finite and within ±16384 pixels");
        }
        vm.tick(at, text.length + 1);
        vm.allocate(at, (text.length + 1) * 12);
        const scale = Number(s.scale), width = Number(s.width);
        const cell = (face.width + Number(s.letter_spacing)) * scale;
        const line = (face.height + Number(s.line_spacing)) * scale;
        const gap = Number(s.letter_spacing) * scale;
        const columns = Math.floor((width + gap) / cell);
        let widest = 0, count = 0;

        function draw(alpha, left, top, rgb) {
            if (left >= page.width || top >= page.height || left + face.width * scale <= 0 ||
                top + face.height * scale <= 0) return;
            const color = Number(rgb & 0xffffffn);
            vm.tick(at, 1 + Math.ceil(alpha.length * scale * scale / 16));
            for (let row = 0, k = 0; row < face.height; row++) {
                for (let col = 0; col < face.width; col++, k++) {
                    if (alpha[k]) page.rect(left + col * scale, top + row * scale, scale, scale, color, alpha[k]);
                }
            }
        }
        function render(chars) {
            const size = Math.max(0, chars.length * cell - gap);
            widest = Math.max(size, widest);
            const row = count++;
            if (!page) return;
            const top = round(y) + row * line;
            if (top >= page.height || top + line + scale <= 0) return;
            const spare = Math.max(0, width - size);
            const offset = s.align === "left" ? 0 : s.align === "right" ? spare : Math.floor(spare / 2);
            let left = round(x) + offset;
            for (const ch of chars) {
                if (left >= page.width) break;
                const alpha = face.alpha[glyph(ch)];
                if (shadow !== null) draw(alpha, left + scale, top + scale, shadow);
                draw(alpha, left, top, ink);
                left += cell;
            }
        }
        for (const paragraph of text.split("\n")) {
            if (!width) {
                render(Array.from(paragraph));
                continue;
            }
            let current = [];
            for (const word of paragraph.split(/[ \t\r\f]+/)) {
                if (!word) continue;
                const chars = Array.from(word);
                if (current.length) {
                    if (current.length + 1 + chars.length <= columns) current.push(" ");
                    else { render(current); current = []; }
                }
                // If a single glyph cannot fit, preserve the whole word.
                let i = 0;
                while (columns && chars.length - i > columns) {
                    render(chars.slice(i, i + columns));
                    i += columns;
                }
                for (; i < chars.length; i++) current.push(chars[i]);
            }
            render(current);
        }
        return ok(page ? null : vector2(widest, count * line));
    }
    def("lantern.typeface", "text int", typeface);
    def("lantern.measure", "text int", (value, scale, at) => layout(value, pixel(scale), at));
    def("lantern.measure_label", "text lantern.TextStyle", (value, style, at) => layout(value, style, at));
    def("lantern.text", "lantern.Frame f32 f32 int text int",
        (page, x, y, scale, value, color, at) => layout(value, pixel(scale), at, page, x, y, color));
    def("lantern.label", "lantern.Frame f32 f32 text int lantern.TextStyle",
        (page, x, y, value, color, style, at) => layout(value, style, at, page, x, y, color));
}
