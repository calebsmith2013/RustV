// SPDX-License-Identifier: GPL-3.0-only
// Treat the source as the project. Editing a literal never executes the
// initializer or replaces an expression that depends on another constant.
"use strict";
const tuneSource = (() => {
    const tokenize = typeof module !== "undefined" ? require("./highlight.js").sourceTokens : sourceTokens;
    const number = /^(-?)(\d+)(?:\.(\d+))?([eE][+-]?\d+)?$/;
    function describe(raw) {
        if (/^"(?:\\["\\]|[^"\\\x00-\x1f])*"$/.test(raw)) return {type: "text", value: JSON.parse(raw)};
        if (/^(true|false)$/.test(raw)) return {type: "bool", value: raw};
        if (/^0x(?:[a-f\d]_?){5}[a-f\d]$/i.test(raw)) {
            return {type: "color", value: "#" + raw.slice(2).replaceAll("_", "").toLowerCase()};
        }
        if (/(?:^|[^\d])_|_(?:[^\d]|$)/.test(raw)) return;
        const suffix = /(?:i64|f32|f64)$/.exec(raw)?.[0] || "";
        const value = raw.slice(0, raw.length - suffix.length).replaceAll("_", "");
        if (!number.test(value)) return;
        const type = suffix || (/[.eE]/.test(value) ? "f32" : "int");
        const field = {type, suffix, value};
        if (encode(field, value) !== undefined) return field;
    }

    function read(source, {scoreText = false} = {}) {
        const fields = [];
        if (!source.includes("const")) return fields;
        const form = /const\s+([a-zA-Z_]\w*)\s*(?::\s*(\w+)\s*)?=\s*("(?:\\[^\n]|[^"\\\n])*"|-?[a-zA-Z0-9_.+-]+)\s*;[ \t]*(?:\/\/([^\n]*))?/dy;
        let depth = 0, cursor = 0;
        for (const token of tokenize(source)) {
            // Count only braces outside comments and quoted text.
            for (; cursor < token.index; cursor++) {
                if (source[cursor] === "{") depth++;
                if (source[cursor] === "}") depth--;
            }
            cursor = token.index + token[0].length;
            if (depth || token.syntax || token[0] !== "const") continue;
            form.lastIndex = token.index;
            const match = form.exec(source);
            if (!match) continue;
            const [, name, annotation, raw, note] = match;
            // Melody can show note separators as spaces. Tune uses a
            // single-line text input that cannot preserve line breaks.
            const field = scoreText && /^"(?:\\["\\nt]|[^"\\\x00-\x1f])*"$/.test(raw) ?
                {type: "text", value: JSON.parse(raw)} : describe(raw);
            if (!field || annotation && annotation !== (field.type === "color" ? "int" : field.type)) continue;
            const [start, end] = match.indices[3];
            fields.push({...field, start, end, name, raw, note: note?.trim() || ""});
        }
        return fields;
    }

    // Validate the entire edited value and keep the original RustV type.
    function encode({type, suffix}, input) {
        if (type === "text") {
            if (!/[\x00-\x1f]/.test(input)) return JSON.stringify(input);
        } else if (type === "bool") {
            if (input === "true" || input === "false") return input;
        } else if (type === "color") {
            if (/^#?[\da-f]{6}$/i.test(input)) return "0x" + input.slice(-6).toLowerCase();
        } else if (type === "int" || type === "i64") {
            if (!/^-?\d{1,20}$/.test(input)) return;
            const value = BigInt(input);
            if (type === "int" && !input.startsWith("-") && value < 1n << 64n) return input;
            if (type === "i64" && value >= -(1n << 63n) && value < 1n << 63n) return input + "i64";
        } else if (number.test(input) && Number.isFinite(type === "f32" ? Math.fround(Number(input)) : Number(input))) {
            return input + (suffix || (/[.eE]/.test(input) ? "" : ".0"));
        }
    }

    // Step the last decimal digit without rounding a 64-bit score through a
    // JS number, or adding a long tail of fractional digits to the source.
    function step(field, input, direction) {
        if (encode(field, input) === undefined) return;
        const [, sign, whole, fraction = "", exponent = ""] = number.exec(input);
        const units = BigInt(sign + whole + fraction) + BigInt(direction);
        let digits = String(units < 0n ? -units : units).padStart(fraction.length + 1, "0");
        if (fraction) digits = digits.slice(0, -fraction.length) + "." + digits.slice(-fraction.length);
        const result = (units < 0n ? "-" : "") + digits + exponent;
        if (encode(field, result) !== undefined) return result;
    }

    function edit(source, fields, values) {
        let text = "", cursor = 0, spot;
        for (const [i, field] of fields.entries()) {
            if (field.raw !== source.slice(field.start, field.end)) throw Error("The program changed. Reopen Tune.");
            if (values[i] === field.value) continue;
            const value = encode(field, values[i]);
            if (value === undefined) throw Error("Check the value of " + field.name + ".");
            text += source.slice(cursor, field.start);
            spot ??= {start: text.length, end: text.length + value.length};
            text += value;
            cursor = field.end;
        }
        text += source.slice(cursor);
        if (new TextEncoder().encode(text).length > 32768) throw Error("Keep the program under 32 KiB.");
        if (spot) spot.line = text.slice(0, spot.start).split("\n").length;
        return {text, spot};
    }
    return {read, encode, step, edit};
})();
if (typeof module !== "undefined") module.exports = tuneSource;

function tunePanel() {
    return '<dialog id="tune-panel" aria-labelledby="tune-title" aria-describedby="tune-help">' +
        '<header><h2 id="tune-title">Tune your program</h2><button class="icon-button" id="tune-close" aria-label="Close without applying">' +
        icon("close") + '</button></header><p id="tune-help">Edit constants in <span id="tune-file"></span>. Values calculated from these settings update when you run.</p>' +
        '<div id="tune-list"></div><p id="tune-status" role="status"></p>' +
        '<footer><button id="tune-cancel">Cancel</button><button class="button outline" id="tune-apply">Apply</button>' +
        '<button class="button primary" id="tune-run">' + icon("play") + 'Apply &amp; run</button></footer></dialog>';
}

function tuneProgram(editor, visible, apply, currentFile) {
    const dialog = $("#tune-panel"), list = $("#tune-list"), status = $("#tune-status");
    const open = $("#open-tune"), save = $("#tune-apply"), run = $("#tune-run");
    let file, source, fields, values;
    function update() {
        const changed = fields.filter((field, i) => values[i] !== field.value);
        const bad = fields.find((field, i) => tuneSource.encode(field, values[i]) === undefined);
        const message = {
            int: "Enter a whole number from 0 to 18446744073709551615.",
            i64: "Enter a signed 64-bit whole number.",
            color: "Use six hex digits, such as #ff8855.",
            text: "Use one line of text."
        };
        status.textContent = bad ? bad.name + " · " + (message[bad.type] || "Enter a finite " + bad.type + " number.") :
            changed.length === 0 ? "No changes yet" : changed.length === 1 ? "1 change" : changed.length + " changes";
        save.disabled = !changed.length || !!bad;
        run.disabled = !!bad;
    }
    function row(field, i) {
        const add = (parent, tag, text) => {
            const element = document.createElement(tag);
            if (text !== undefined) element.textContent = text;
            parent.append(element);
            return element;
        };
        const item = add(list, "div");
        item.className = "tune-row";
        const label = add(item, "label");
        add(label, "b", field.name);
        add(label, "small", field.type === "color" ? "RGB" : field.type);
        const controls = add(item, "div");
        controls.className = "tune-value";
        const input = document.createElement("input");
        input.id = "tune-" + i;
        input.setAttribute("aria-label", field.name);
        input.setAttribute("aria-describedby", "tune-status");
        input.autocomplete = "off";
        input.spellcheck = false;
        label.htmlFor = input.id;
        if (field.note) {
            const hint = add(label, "span", field.note);
            hint.id = "tune-hint-" + i;
            input.setAttribute("aria-describedby", hint.id + " tune-status");
        }
        let picker, down, up;
        function change() {
            const value = values[i] = field.type === "bool" ? String(input.checked) : input.value;
            const literal = tuneSource.encode(field, value);
            input.setAttribute("aria-invalid", String(literal === undefined));
            if (picker && literal) picker.value = "#" + literal.slice(2);
            if (down) {
                item.classList.toggle("long-number", value.length > 11);
                down.disabled = tuneSource.step(field, value, -1) === undefined;
                up.disabled = tuneSource.step(field, value, 1) === undefined;
            }
            item.classList.toggle("edited", field.value !== value);
        }
        function step(direction) {
            const button = add(controls, "button", direction < 0 ? "−" : "+");
            button.setAttribute("aria-label", (direction < 0 ? "Decrease " : "Increase ") + field.name);
            button.onclick = () => {
                input.value = tuneSource.step(field, input.value, direction);
                input.oninput();
            };
            return button;
        }
        if (field.type === "color") {
            picker = add(controls, "input");
            picker.type = "color";
            picker.setAttribute("aria-label", "Choose " + field.name);
            picker.oninput = () => { input.value = picker.value; input.oninput(); };
        } else if (field.type === "bool") {
            input.type = "checkbox";
            input.checked = field.value === "true";
        } else if (field.type !== "text") {
            input.maxLength = Math.max(64, field.value.length);
            if (field.type === "int") input.inputMode = "numeric";
            down = step(-1);
        }
        controls.append(input);
        if (down) up = step(1);
        input.value = field.value;
        input.oninput = () => { change(); update(); };
        change();
    }
    open.onclick = () => {
        source = editor.value;
        file = currentFile();
        $("#tune-file").textContent = file;
        fields = tuneSource.read(source);
        if (!fields.length) return;
        visible(false);
        values = [];
        list.replaceChildren();
        fields.forEach(row);
        update();
        dialog.showModal();
        list.scrollTop = 0;
    };
    function finish(play) {
        try {
            if (currentFile() !== file || editor.value !== source) throw Error("The program changed. Reopen Tune.");
            const {text, spot} = tuneSource.edit(source, fields, values);
            dialog.close();
            apply(text, play, spot);
        } catch (error) {
            status.textContent = error.message;
        }
    }
    dialog.onclose = () => visible(true);
    $("#tune-close").onclick = $("#tune-cancel").onclick = () => dialog.close();
    save.onclick = () => finish(false);
    run.onclick = () => finish(true);
    dialog.onkeydown = event => {
        if (event.key === "Enter" && (event.ctrlKey || event.metaKey) && !run.disabled) {
            event.preventDefault();
            event.stopPropagation();
            finish(true);
        }
    };
}
