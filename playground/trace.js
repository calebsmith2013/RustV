// SPDX-License-Identifier: GPL-3.0-only
// Local module symbols use the ASCII length prefix in bootstrap/modules.rs.
function traceLabel(name) {
    const parts = /^__rv_local_([0-9]+)_/.exec(name);
    if (!parts) return name;
    const start = parts[0].length, end = start + Number(parts[1]);
    return name[end] === "_" ? name.slice(start, end) + "." + name.slice(end + 1) : name;
}

// Opt-in, per-run execution history. Keep text previews, never references to
// interpreter values, live devices, SDK handles or WebAssembly memory.
class ExecutionTrace {
    constructor(from) {
        if (from !== undefined) {
            if (!from || typeof from.file !== "string" || !from.file ||
                !Number.isSafeInteger(from.line) || from.line < 1 ||
                !Number.isSafeInteger(from.visit) || from.visit < 1) {
                throw Error("Trace from a source file, line and positive visit number.");
            }
            this.from = {file: from.file, line: from.line, visit: from.visit, hits: 0};
        }
        this.stack = [];
        this.steps = [];
        this.lines = new Map();
        this.statements = 0;
        this.limited = false;
        this.remaining = 384 * 1024;
        this.truncated = false;
    }
    preview(item) {
        let budget = 24;
        function clip(text, limit = 80) {
            if (text.length <= limit) return text;
            const last = text.charCodeAt(limit - 2);
            return text.slice(0, limit - (last >= 0xd800 && last <= 0xdbff ? 2 : 1)) + "…";
        }
        function render(value, depth) {
            if (--budget < 0 || depth > 2) return "…";
            if (value === null) return "()";
            if (typeof value === "function") return "fn";
            if (typeof value === "string") return JSON.stringify(clip(value));
            if (value instanceof Signed || value instanceof Double) return String(value.value);
            if (value instanceof PathValue) return JSON.stringify(clip(value.name));
            if (typeof value !== "object") return String(value);
            if (value instanceof Uint8Array) {
                const hex = Array.from(value.subarray(0, 12), b => b.toString(16).padStart(2, "0")).join("");
                return 'hex"' + hex + (value.length > 12 ? '…"' : '"') + " · " + value.length + " bytes";
            }
            if (value instanceof CanvasFrame || value instanceof Sprite) return value.width + " × " + value.height;
            const nested = x => render(x, depth + 1);
            function entries(items, size, format) {
                const parts = [];
                for (const part of items) {
                    if (parts.length >= 5 || budget <= 0) break;
                    parts.push(format(part));
                }
                if (size > parts.length) parts.push("… +" + (size - parts.length));
                return parts.join(", ");
            }
            if (Array.isArray(value)) return "[" + entries(value, value.length, nested) + "]";
            if (value instanceof OrderedSet) {
                return "{" + entries(value.items, value.items.length, nested) + "}";
            }
            if (value instanceof OrderedMap) {
                return "{" + entries(value.entries, value.size, ([k, v]) => nested(k) + ": " + nested(v)) + "}";
            }
            if (value instanceof RecordValue && value.name === TUPLE) {
                const size = value.fields.size;
                return "(" + entries(value.fields.values(), size, nested) + (size === 1 ? "," : "") + ")";
            }
            if (value instanceof RecordValue || value instanceof Variant) {
                const args = value.fields.size
                    ? entries(value.fields, value.fields.size, ([k, v]) => clip(k) + " = " + nested(v))
                    : value.items ? entries(value.items, value.items.length, nested) : "";
                return clip(traceLabel(value.name || value.tag)) + "(" + args + ")";
            }
            return "<" + kind(value) + ">";
        }
        try {
            const type = typeof item === "function" ? "fn" : kind(item);
            return {type: clip(traceLabel(type)), value: clip(render(item, 0), 192)};
        } catch {
            // An opaque value must never change the result of a traced run.
            return {type: "value", value: "…"};
        }
    }
    record(vm, at, scope, action, returned) {
        if (!at || vm.program.prefix) return;
        const file = at.file || "main.rv";
        if (action !== "returned") {
            this.statements++;
            if (this.from && file === this.from.file && at.line === this.from.line) this.from.hits++;
            const key = file + ":" + at.line;
            const line = this.lines.get(key);
            if (line) line.hits++;
            else if (this.lines.size < 2048) this.lines.set(key, {file, line: at.line, hits: 1});
            else this.limited = true;
        }
        // The stack and profile cover the entire run. Only charge the
        // snapshot budget from the requested statement onward.
        if (this.truncated || this.from && this.from.hits < this.from.visit) return;
        if (this.steps.length >= 512) { this.truncated = true; return; }
        const seen = new Set(), locals = [];
        for (let env = scope; env && seen.size <= 16; env = env.parent) {
            for (const [name, variable] of env.locals) {
                if (seen.has(name)) continue;
                seen.add(name);
                if (seen.size > 16) break;
                locals.push({name: name.slice(0, 96), mutable: variable.mutable, ...this.preview(variable.value)});
            }
        }
        const step = {
            file, line: at.line, column: at.column, action,
            stack: this.stack.slice(-12), depth: this.stack.length, locals, more: seen.size > 16,
            stdout: vm.stdout.length, stderr: vm.stderr.length,
        };
        if (action === "returned") step.result = this.preview(returned);
        this.remaining -= utf8.encode(JSON.stringify(step)).length;
        if (this.remaining < 0) { this.truncated = true; return; }
        this.steps.push(step);
    }
    finish(vm) {
        // Count visits even after the locals buffer fills. Work and space
        // are interpreter limits, reset when Lantern starts each frame.
        const profile = {
            statements: this.statements, limited: this.limited, frame: !!vm.game,
            lines: [...this.lines.values()].sort((a, b) => b.hits - a.hits).slice(0, 5),
            work: WORK_LIMIT - vm.budget, workLimit: WORK_LIMIT,
            space: SPACE_LIMIT - vm.space, spaceLimit: SPACE_LIMIT
        };
        return {steps: this.steps, truncated: this.truncated, stdout: vm.stdout, stderr: vm.stderr, profile,
            ...(this.from && {from: this.from})};
    }
}
