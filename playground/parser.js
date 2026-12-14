// SPDX-License-Identifier: GPL-3.0-only
// The .wasm module is built from bootstrap/compiler.rs and compiler/*.rv.
// Decode its token positions directly. No second lexer or precedence table.
"use strict";

const utf8 = new TextEncoder();
const decode = new TextDecoder("utf-8", {fatal: true, ignoreBOM: true});
const MAX_INPUT = 32768;
const MAX_TEXT = 131072;
const MAX_ITEMS = 16384;
const MAX_INT = (1n << 64n) - 1n;

class Diagnostic extends Error {
    constructor(at, message) {
        super((at?.file || "main.rv") + ":" + (at?.line || 1) + ":" + (at?.column || 1) + ": " + message);
        this.at = at;
        this.detail = message;
    }
}

function frontend(binary, source, assets = [], library = false) {
    const bytes = utf8.encode(source);
    if (bytes.length > MAX_INPUT) throw new Error("The editor accepts up to 32 KiB of RustV source.");
    const files = [["main.rv", source]], sources = [bytes];
    let total = bytes.length;
    if (!Array.isArray(assets) || assets.length > 32) throw Error("Choose up to 32 attached files.");
    for (const [name, data] of assets) {
        if (typeof name !== "string" || !name.endsWith(".rv")) continue;
        if (files.some(([existing]) => existing === name)) throw Error("Duplicate source " + name);
        if (!(data instanceof Uint8Array) || data.length > MAX_INPUT || (total += data.length) > 131072) {
            throw Error("Use up to 32 KiB per .rv file and 128 KiB of source in total.");
        }
        try { files.push([name, decode.decode(data)]); }
        catch { throw Error(name + ":1:1: expected UTF-8 RustV source"); }
        sources.push(data);
    }
    const multi = files.length > 1;
    const request = multi ? utf8.encode(JSON.stringify(files)) : bytes;
    const module = binary instanceof WebAssembly.Module ? binary : new WebAssembly.Module(binary);
    const wasm = new WebAssembly.Instance(module).exports;
    const ptr = multi ? wasm.project_source(request.length) : wasm.source(bytes.length);
    if (request.length && !ptr) throw Error("This project exceeds the compiler's input limit.");
    new Uint8Array(wasm.memory.buffer, ptr, request.length).set(request);
    let size;
    try {
        size = multi ? wasm.compile_project() : library ? wasm.compile_module() : wasm.compile();
    } catch (error) {
        if (error instanceof WebAssembly.RuntimeError) {
            throw new Error("The front end reached its memory or nesting limit. Try a smaller program.");
        }
        throw error;
    }
    const output = decode.decode(new Uint8Array(wasm.memory.buffer, wasm.response(), size));
    let cursor = 0;
    function row() {
        const end = output.indexOf("\n", cursor);
        const result = output.slice(cursor, end);
        cursor = end + 1;
        return result;
    }
    const count = row();
    if (count === "error") throw new Error(output.slice(cursor));
    const tokens = [];
    let line = 1, column = 1, start = 0, file = 0;
    for (let i = 0; i < Number(count); i++) {
        let entry = row();
        if (multi) {
            const split = entry.indexOf(" "), next = Number(entry.slice(0, split));
            if (file !== next) { line = column = 1; start = 0; file = next; }
            entry = entry.slice(split + 1);
        }
        const first = entry.indexOf(" "), second = entry.indexOf(" ", first + 1);
        const offset = Number(entry.slice(0, first));
        // Columns count Unicode scalar values. Continuation bytes do not add columns.
        while (start < offset) {
            const byte = sources[file][start++];
            if (byte === 10) { line++; column = 1; }
            else if ((byte & 192) !== 128) column++;
        }
        const token = {line, column, level: Number(entry.slice(first + 1, second)), word: entry.slice(second + 1)};
        if (multi) token.file = files[file][0];
        tokens.push(token);
    }
    return {tokens, rust: output.slice(cursor), wasm};
}

function literal(token, negative = false) {
    const word = token.word;
    if (word[0] === '"') {
        return word.slice(1, -1).replace(/\\(u\{[0-9a-f]+\}|.)/gu, (_, key) =>
            key.startsWith("u{") ? String.fromCodePoint(parseInt(key.slice(2, -1), 16)) :
                ({n: "\n", r: "\r", t: "\t", "0": "\0", '"': '"', "\\": "\\"})[key]);
    }
    if (word === "true" || word === "false") return word === "true";
    if (/^[0-9]/.test(word)) {
        const number = word.replaceAll("_", "");
        if (number.endsWith("i64")) {
            const value = BigInt(number.slice(0, -3));
            return new Signed(negative ? -value : value, token);
        }
        // The compiler has rounded decimal floats and appended their width.
        // A base-prefixed integer can end in the same three characters.
        if (!/^0[box]/.test(number)) {
            if (number.endsWith("f64")) return new Double((negative ? -1 : 1) * Number(number.slice(0, -3)));
            if (number.endsWith("f32")) return Math.fround((negative ? -1 : 1) * Number(number.slice(0, -3)));
        }
        return BigInt(number);
    }
    throw new Diagnostic(token, "expected a literal");
}

function noneLiteral(node) {
    return node.kind === "call" && node.name === "none" && !node.typeArgs && !node.args.length && !node.named;
}

// Parse the validated tokens into a small tree for the isolated interpreter.
// Unsupported native constructs fail explicitly, even inside an uncalled function.
class Parser {
    constructor(tokens, assets = []) {
        this.assets = new Map();
        this.textAssets = new Map();
        let total = 0;
        if (!Array.isArray(assets) || assets.length > 32) throw Error("Choose up to 32 attached files.");
        for (const [name, data] of assets) {
            if (typeof name !== "string" || this.assets.has(name) || !(data instanceof Uint8Array) ||
                data.length > MAX_TEXT || (total += data.length) > 1048576) {
                throw Error("Use unique asset names with at most 128 KiB each and 1 MiB in total.");
            }
            this.assets.set(name, data);
        }
        // The front end folds constant expressions. Read all names before
        // parsing the first function, including later pattern bounds.
        this.constants = new Map();
        this.tokens = [];
        for (let i = 0; i < tokens.length; i++) {
            if (tokens[i].word !== "@constant") {
                this.tokens.push(tokens[i]);
                continue;
            }
            const name = tokens[++i].word, token = tokens[++i];
            this.constants.set(name, token.word.startsWith("-")
                ? literal({...token, word: token.word.slice(1)}, true) : literal(token));
        }
        this.pos = 0;
        this.modules = new Set();
        this.aliases = new Map();
        this.fileAliases = new Map();
        this.typeAliases = new Map();
        this.aliasUses = [];
        this.functions = new Map();
        this.records = new Map();
        this.dataGenerics = new Map();
        this.noEquality = new Set();
        this.jsonRecords = new Map();
        this.variants = new Map();
    }
    peek(n = 0) { return this.tokens[this.pos + n]?.word; }
    at() { return this.tokens[this.pos] || this.tokens.at(-1); }
    take(expected) {
        const token = this.tokens[this.pos++];
        if (!token || (expected && expected !== token.word)) {
            throw new Diagnostic(token || this.at(), "expected " + (expected || "a token"));
        }
        return token.word;
    }
    eat(expected) {
        if (this.peek() !== expected) return false;
        this.pos++;
        return true;
    }
    items(end, read) {
        const items = [];
        while (this.peek() !== end) {
            items.push(read());
            if (!this.eat(",")) break;
        }
        this.take(end);
        return items;
    }
    parenthesized(read, tuple) {
        if (this.eat(")")) return tuple([]);
        const first = read();
        if (this.eat(")")) return first;
        this.take(",");
        return tuple([first, ...this.items(")", read)]);
    }
    annotation(name, args) {
        const type = {name, args, prefix: this.prefix};
        if (name === "_" || args.some(arg => arg.partial)) type.partial = true;
        return type;
    }
    type() {
        if (this.eat("(")) return this.parenthesized(() => this.type(),
            args => this.annotation(args.length ? TUPLE : "unit", args));
        const at = this.at();
        let name = this.take();
        if (this.eat(".")) name = (this.aliases.get(name) || name) + "." + this.take();
        const args = this.eat("<") ? this.items(">", () => this.type()) : [];
        // Record fields can be checked by a caller outside their library.
        const type = this.annotation(name, args);
        if (!this.definingAlias && !this.parameters?.some(param => param.name === name)) {
            this.aliasUses.push({type, at});
        }
        return type;
    }
    // Definitions can follow a use or live in a later source file. Resolve
    // after parsing and keep each instantiation independent of the template.
    resolveTypeAliases() {
        let remaining = MAX_ITEMS;
        const expand = (type, params, at) => {
            if (--remaining < 0) throw new Diagnostic(at, "type alias expansion is too large for the playground");
            if (params?.has(type.name)) return params.get(type.name);
            const args = params ? type.args.map(arg => expand(arg, params, at)) : type.args;
            const alias = this.typeAliases.get(type.name);
            if (!alias) return this.annotation(type.name, args);
            if (args.length !== alias.parameters.length) {
                const n = alias.parameters.length;
                throw new Diagnostic(at, traceLabel(type.name) + " expects " + n +
                    " type argument" + (n === 1 ? "" : "s") + ", got " + args.length);
            }
            const slots = new Map(alias.parameters.map(({name}, i) => [name, args[i]]));
            return expand(alias.target, slots, at);
        };
        // Each nested argument precedes its parent in aliasUses. A template
        // parameter can shadow another alias without changing that alias.
        if (this.typeAliases.size) {
            for (const {type, at} of this.aliasUses) {
                if (this.typeAliases.has(type.name)) Object.assign(type, expand(type, null, at));
            }
        }
        this.aliasUses = [];
    }
    startsCollection() {
        if (this.peek() !== "<") return false;
        let depth = 0;
        for (let i = 0; this.peek(i); i++) {
            const word = this.peek(i);
            if (word === "<") depth++;
            else if (word === ">") {
                if (--depth === 0) return this.peek(i + 1) === "(" && this.peek(i + 2) === ")";
            } else if (![".", ",", "(", ")"].includes(word) && !/^[a-zA-Z_]/.test(word)) break;
        }
        return false;
    }
    fields(end) {
        return this.items(end, () => ({type: this.type(), name: this.take()}));
    }
    parameter() {
        const mutable = this.eat("mut");
        if (this.eat("fn")) {
            this.take("(");
            const args = this.items(")", () => this.type());
            this.take("-");
            this.take(">");
            const result = this.type();
            return {type: {name: "fn", args, result, mutable}, name: this.take()};
        }
        return {type: this.type(), name: this.take(), mutable};
    }
    declare(table, name, value, at) {
        if (table.has(name)) throw new Diagnostic(at, "duplicate declaration " + name);
        table.set(name, value);
    }
    typeParameters() {
        this.parameters = this.eat("<") ? this.items(">", () => {
            const name = this.take(), bound = [];
            if (this.eat(":")) {
                do { bound.push(this.take()); } while (this.eat("+"));
            }
            return {name, bound};
        }) : [];
        return this.parameters;
    }
    parse(library = false) {
        let current;
        while (this.peek()) {
            const file = this.at().file || "main.rv";
            if (current !== file) {
                current = file;
                this.aliases = new Map();
                this.fileAliases.set(file, this.aliases);
                while ((this.at().file || "main.rv") === file && this.eat("use")) {
                    this.eat("std");
                    const module = this.take();
                    this.modules.add(module);
                    if (this.eat("as")) this.aliases.set(this.take(), module);
                    this.take(";");
                }
                if (!this.peek() || (this.at().file || "main.rv") !== file) continue;
            }
            const at = this.at();
            this.parameters = undefined;
            const modifier = ["copy", "eq"].includes(this.peek()) ? this.take() : null;
            if (modifier && !["struct", "enum"].includes(this.peek())) {
                throw new Diagnostic(at, modifier + " requires a struct or enum declaration");
            }
            if (this.eat("type")) {
                const name = this.take();
                const parameters = this.typeParameters();
                this.take("=");
                this.definingAlias = true;
                const target = this.type();
                this.definingAlias = false;
                this.take(";");
                this.declare(this.typeAliases, name, {parameters, target}, at);
            } else if (this.eat("fn")) {
                const name = this.take();
                const generics = this.typeParameters();
                this.take("(");
                const params = this.items(")", () => this.parameter());
                let result = {name: "unit", args: []};
                if (this.eat("-")) { this.take(">"); result = this.type(); }
                this.declare(this.functions, name, {at, generics, params, result, body: this.block()}, at);
            } else if (this.peek() === "struct" || this.peek() === "json") {
                const json = this.eat("json");
                const sparse = json && this.eat("sparse");
                this.take("struct");
                const name = this.take();
                if (this.peek() === "<") this.dataGenerics.set(name, this.typeParameters());
                if (!modifier) this.noEquality.add(name);
                if (json) this.jsonRecords.set(name, sparse);
                this.take("(");
                this.declare(this.records, name, this.fields(")"), at);
                this.take(";");
            } else if (this.eat("enum")) {
                const name = this.take();
                if (this.peek() === "<") this.dataGenerics.set(name, this.typeParameters());
                if (!modifier) this.noEquality.add(name);
                this.take("{");
                this.items("}", () => {
                    const variant = name + "::" + this.take();
                    const named = this.peek() === "{";
                    let fields = [];
                    if (this.eat("(")) fields = this.items(")", () => ({type: this.type()}));
                    else if (this.eat("{")) fields = this.fields("}");
                    this.declare(this.variants, variant, {named, fields}, at);
                });
            } else {
                throw new Diagnostic(at, "this declaration needs the native SDK");
            }
        }
        this.resolveTypeAliases();
        if (!library && !this.functions.has("main")) throw new Diagnostic(this.at(), "define fn main() to run a program");
        return this;
    }
    block() {
        this.take("{");
        const body = [];
        while (!this.eat("}")) body.push(this.statement());
        return body;
    }
    reference(name, at) {
        if (this.constants.has(name)) return {kind: "literal", value: this.constants.get(name), at};
        return {kind: "variable", name, at};
    }
    named(pattern) {
        this.take("{");
        const fields = [];
        let rest = null;
        while (this.peek() !== "}") {
            if (this.eat("..")) {
                rest = pattern ? true : this.expr();
                break;
            }
            const at = this.at();
            const name = this.take();
            const value = this.eat(":") ? (pattern ? this.pattern(true) : this.expr()) :
                !pattern ? this.reference(name, at) :
                this.constants.has(name) ? {literal: this.constants.get(name), at} : {binding: name, at};
            fields.push({name, at, value});
            if (!this.eat(",")) break;
        }
        this.take("}");
        return {fields, rest};
    }
    bound(at, negative = false) {
        if (!this.constants.has(at.word)) return literal(at, negative);
        const value = this.constants.get(at.word);
        return negative ? new Signed(-value.value, at) : value;
    }
    pattern(nested = false) {
        const pattern = this.patternAtom(nested);
        if (this.eat("as")) pattern.capture = this.take();
        return pattern;
    }
    patternAtom(nested) {
        const at = this.at();
        let tag = this.take();
        if (tag === "_") return {any: true, at};
        if (tag === "(") return this.parenthesized(() => this.pattern(true),
            tuple => tuple.length ? {tuple, at} : {literal: null, at});
        if (tag === "[") {
            const before = [], after = [];
            let rest = null;
            while (this.peek() !== "]") {
                if (this.eat("..")) {
                    if (rest !== null) throw new Diagnostic(this.at(), "a list pattern can have only one ..");
                    rest = [",", "]"].includes(this.peek()) ? "_" : this.take();
                } else (rest === null ? before : after).push(this.pattern(true));
                if (!this.eat(",")) break;
            }
            this.take("]");
            return {before, after, rest, at};
        }
        if (this.peek() === "." && this.peek(2) === ":") {
            this.take(".");
            tag = (this.aliases.get(tag) || tag) + "." + this.take();
        }
        if (tag === "-" || /^[0-9]/.test(tag) ||
            (this.constants.has(tag) && !["(", ":"].includes(this.peek()))) {
            const start = tag === "-" ? this.bound(this.at(), true) : this.bound(at);
            if (tag === "-") this.take();
            if (!["..", "..="].includes(this.peek())) return {literal: start, at};
            const inclusive = this.take() === "..=";
            const negative = this.eat("-");
            const end = this.bound(this.at(), negative);
            this.take();
            return {start, end, inclusive, at};
        }
        if (tag.startsWith('"') || tag === "true" || tag === "false") return {literal: literal(at), at};
        if (this.eat(":")) {
            this.take(":");
            if (this.peek() === "{") return {record: true, tag, ...this.named(true), at};
            tag += "::" + this.take();
        } else if (nested && this.peek() !== "(") {
            return {binding: tag, at};
        }
        const items = this.eat("(") ? this.items(")", () => this.pattern(true)) : [];
        if (this.peek() === ":" && this.peek(1) === ":") {
            this.take(":");
            this.take(":");
            return {tag, items, ...this.named(true), at};
        }
        return {tag, items, fields: [], at};
    }
    bindingPattern() {
        const first = this.pattern();
        if (this.peek() !== "|") return first;
        const choices = [first];
        while (this.eat("|")) choices.push(this.pattern());
        return {choices, at: first.at};
    }
    condition() {
        const tests = [];
        do {
            let pattern, type;
            if (this.eat("let")) {
                pattern = this.bindingPattern();
                if (this.eat(":")) type = this.type();
                this.take("=");
            }
            const guarded = pattern && !pattern.any && typeof pattern.literal !== "boolean";
            tests.push({pattern, type, expr: this.expr(1, false, guarded)});
        } while (this.eat("&&"));
        return tests;
    }
    match(at) {
        const expr = this.expr();
        this.take("{");
        const arms = [];
        while (!this.eat("}")) {
            const alternatives = [this.pattern()];
            while (this.eat("|")) alternatives.push(this.pattern());
            const guard = this.eat("if") ? this.expr() : null;
            const body = this.valueBlock();
            arms.push({alternatives, guard, body});
        }
        return {kind: "match", at, expr, arms};
    }
    forLoop(kind, at) {
        this.take("for");
        const node = {kind, at, filter: this.eat("let"), first: this.pattern(true)};
        if (this.eat(",")) node.second = this.pattern(true);
        this.take("in");
        node.expr = this.expr();
        if (["..", "..="].includes(this.peek())) {
            node.inclusive = this.take() === "..=";
            node.end = this.expr();
        }
        if (this.eat("if")) node.guard = this.condition();
        node.body = this.block();
        return node;
    }
    statement() {
        const at = this.at();
        let node = {at, kind: this.peek()};
        if (this.eat("while")) {
            node.condition = this.condition();
            node.body = this.block();
            return node;
        }
        if (this.peek() === "for") return this.forLoop("for", at);
        if (this.eat("let")) {
            node.mutable = this.eat("mut");
            if (this.constants.has(this.peek()) || ["true", "false", "-", "[", "("].includes(this.peek()) || /^["0-9]/.test(this.peek()) ||
                (this.peek() === "_" && ["=", "as"].includes(this.peek(1))) || this.peek(1) === "(" ||
                (this.peek(1) === "." && this.peek(3) === ":") ||
                (this.peek(1) === ":" && this.peek(2) === ":")) {
                node.pattern = this.bindingPattern();
            } else {
                node.name = this.take();
            }
            if (this.eat(":")) node.type = this.type();
            this.take("=");
            node.expr = this.expr();
            if (node.pattern && this.eat("else")) node.other = this.block();
        } else if (this.eat("return") || this.eat("break")) {
            if (this.peek() !== ";") node.expr = this.expr();
        } else if (this.eat("spawn")) {
            throw new Diagnostic(at, "spawn requires the native scheduler");
        } else if (!this.eat("continue")) {
            node.kind = "evaluate";
            node.expr = this.expr(1, true);
            if (["=", "+=", "-=", "*=", "/=", "%="].includes(this.peek())) {
                node.kind = "assign";
                node.op = this.take();
                node.value = this.expr();
            } else if (this.peek() === "}") {
                node.kind = "tail";
                return node;
            } else if (["choose", "match", "loop"].includes(node.expr.kind) && this.peek() !== ";") {
                return node;
            }
        }
        if (node.kind === "evaluate") node.discard = this.at();
        this.take(";");
        return node;
    }
    valueBlock() {
        const at = this.at(), body = this.block();
        // Most branches are just one expression. Keep the compact form
        // for these, especially inside a per-pixel drawing callback.
        if (body.length === 1 && body[0].kind === "tail") return body[0].expr;
        return {kind: "block", at, body};
    }
    expr(minimum = 1, statement = false, beforeGuard = false) {
        let left = this.primary(statement);
        while ((this.at()?.level || 0) >= minimum && this.peek()) {
            if (beforeGuard && this.peek() === "&&") break;
            const at = this.at();
            let op = this.take();
            if ((op === "<" || op === ">") && this.eat(op)) op += op;
            else if (op === ">" && this.eat("=")) op = ">=";
            const right = this.expr(at.level + 1);
            // Only a literal is a presence check. A variable whose current
            // value happens to be none() is still a value comparison.
            if ((op === "==" || op === "!=") && (noneLiteral(left) || noneLiteral(right))) {
                left = {kind: "presence", at, present: op === "!=", expr: noneLiteral(left) ? right : left};
            } else left = {kind: "binary", at, left, op, right};
        }
        return left;
    }
    listLiteral(at) {
        if (this.peek() === "for") {
            const node = this.forLoop("comprehension", at);
            this.take("]");
            return node;
        }
        const values = [];
        while (this.peek() !== "]") {
            const start = this.at();
            if (this.eat("..")) values.push({kind: "spread", at: start, value: this.expr()});
            else values.push(this.expr());
            if (!this.eat(",")) break;
        }
        const kind = values.some(v => v.kind === "spread") ? "spreadList" : "list";
        const node = this.eat(";") ? {kind: "repeat", at, value: values[0], count: this.expr()} :
            {kind, at, values};
        this.take("]");
        return node;
    }
    primary(statement = false) {
        const at = this.at(), word = this.take();
        let node;
        if (word === "|" || word === "||") {
            // The front end restricts callbacks to the appropriate argument
            // slot and checks names, parameter count and capture mutability.
            const params = word === "||" ? [] : this.items("|", () => this.pattern(true));
            let result;
            if (this.peek() === "-" && this.peek(1) === ">") {
                this.take("-");
                this.take(">");
                result = this.type();
            }
            const block = this.peek() === "{";
            node = {kind: "callback", at, params, result, block, body: block ? this.block() : this.expr()};
        } else if (word === "@text") {
            const parts = [];
            while (!this.eat("@end")) {
                if (this.eat("@{")) {
                    const part = this.expr();
                    if (this.peek()?.startsWith("@:")) {
                        const spec = this.at();
                        // The front end canonicalizes and bounds both numbers.
                        const match = /^@:([<>^]?)(0?)(\d*)(?:\.(\d+))?([eExXbo]?)$/.exec(this.take());
                        if (!match) throw new Diagnostic(spec, "invalid interpolation format");
                        const [, align, zero, width, precision, style] = match;
                        part.format = {at: spec, align, zero, width: Number(width), precision, style};
                    }
                    parts.push(part);
                    this.take("@}");
                } else {
                    parts.push({kind: "literal", at: this.at(), value: literal(this.at())});
                    this.take();
                }
            }
            node = {kind: "interpolation", at, parts};
        } else if (word === "if") {
            // Parse the chain before any postfix operator on the whole value.
            node = {kind: "choose", at};
            let branch = node;
            for (;;) {
                branch.condition = this.condition();
                branch.yes = this.valueBlock();
                if (statement && this.peek() !== "else") {
                    if (this.peek() === "[") return node;
                    break;
                }
                this.take("else");
                if (this.peek() !== "if") {
                    branch.no = this.valueBlock();
                    break;
                }
                branch.no = {kind: "choose", at: this.at()};
                branch = branch.no;
                this.take("if");
            }
        } else if (word === "loop" && this.peek() === "{") {
            node = {kind: "loop", at, body: this.block()};
        } else if (word === "try" && ["option", "result"].includes(this.peek())) {
            node = {kind: "tryBlock", at, wrapper: this.take(), body: this.block()};
        } else if (word === "match") {
            node = this.match(at);
        } else if (word === "(") {
            node = this.parenthesized(() => this.expr(), values => values.length
                ? {kind: "tuple", at, values} : {kind: "literal", at, value: null});
        } else if (word === "[") {
            node = this.listLiteral(at);
        } else if (word === "@list" || word === "@map" || word === "@set") {
            // The compiler distinguishes a literal from a local's subscript.
            const name = word.slice(1);
            const type = this.eat("<") ? this.annotation(name, this.items(">", () => this.type())) : null;
            this.take("[");
            if (name === "list") {
                node = {kind: "typedList", at, type, expr: this.listLiteral(at)};
            } else {
                node = {kind: "ordered", name, at, type};
                if (this.peek() === "for") {
                    node.loop = this.forLoop("comprehension", at);
                    this.take("]");
                } else {
                    node.items = this.items("]", () => {
                        const at = this.at();
                        if (this.eat("..")) return {at, spread: this.expr()};
                        const key = this.expr();
                        if (name === "set") return {at, key};
                        this.take("=");
                        this.take(">");
                        return {at, key, value: this.expr()};
                    });
                }
            }
        } else if (word === "-" && /^[0-9].*i64$/.test(this.peek())) {
            node = {kind: "literal", at, value: literal(this.at(), true)};
            this.take();
        } else if (word === "!" || word === "~" || word === "-") {
            node = {kind: "unary", at, op: word, expr: this.primary()};
        } else if (/^["0-9]/.test(word) || word === "true" || word === "false") {
            node = {kind: "literal", at, value: literal(at)};
        } else if ((word === "embed_bytes" || word === "embed_text") && this.eat("(")) {
            // The Rust front end already validated the literal path. Look
            // only in this run's in-memory attachments, even for dead code.
            const file = at.file || "main.rv";
            const name = file.slice(0, file.lastIndexOf("/") + 1) + literal(this.at());
            this.take();
            this.eat(",");
            this.take(")");
            let value = this.assets.get(name);
            if (!value) throw new Diagnostic(at, 'Open Files and attach "' + name + '" before running.');
            if (word === "embed_text") {
                if (!this.textAssets.has(name)) {
                    try { this.textAssets.set(name, decode.decode(value)); }
                    catch { throw new Diagnostic(at, 'embed_text requires UTF-8 in "' + name + '"'); }
                }
                value = this.textAssets.get(name);
            }
            node = {kind: "literal", at, value};
        } else if ((word === "b" || word === "hex") && this.peek()?.startsWith('"')) {
            const string = literal(this.at());
            this.take();
            const bytes = word === "b" ? utf8.encode(string) :
                Uint8Array.from(string.match(/../g) || [], pair => parseInt(pair, 16));
            node = {kind: "literal", at, value: bytes};
        } else if (["list", "map", "set"].includes(word) && this.startsCollection()) {
            this.pos--;
            const type = this.type();
            this.take("(");
            this.take(")");
            node = {kind: "empty", at, type};
        } else {
            let name = word, named, typeArgs;
            if (this.peek() === "." && ["(", ":"].includes(this.peek(2))) {
                this.take(".");
                name = (this.aliases.get(name) || name) + "." + this.take();
            }
            if (this.peek() === ":" && this.peek(1) === ":" && this.peek(2) === "<") {
                this.pos += 3;
                typeArgs = this.items(">", () => this.eat("_") ? null : this.type());
            }
            if (this.eat(":")) {
                this.take(":");
                if (this.peek() !== "{") {
                    name += "::" + this.take();
                    if (this.eat(":")) this.take(":");
                    else if (this.peek() !== "(") node = {kind: "call", at, name, typeArgs, args: []};
                }
                if (!node && this.peek() === "{") named = this.named(false);
            }
            if (named || this.eat("(")) {
                let order, index = 0;
                const args = named ? [] : this.items(")", () => {
                    // The RustV frontend already checked the parameter names.
                    if (this.peek()?.startsWith("@arg")) {
                        order ||= [];
                        order[index] = Number(this.take().slice(4));
                        this.take(":");
                    }
                    index++;
                    return this.expr();
                });
                node = {kind: "call", at, name, typeArgs, args, named, order};
            } else if (!node) node = this.reference(name, at);
        }
        if (statement && (word === "if" || word === "match" || node.kind === "loop") && this.peek() === "[" && this.peek(1) === "for") return node;
        for (;;) {
            const pos = this.at();
            if (this.eat(".")) node = {kind: "field", at: this.at(), base: node, name: this.take()};
            else if (this.eat("?")) node = {kind: "try", at: pos, expr: node};
            else if (this.eat("[")) {
                const range = () => ["..", "..="].includes(this.peek());
                const start = range() ? null : this.expr();
                if (range()) {
                    const inclusive = this.take() === "..=";
                    const end = this.peek() === "]" ? null : this.expr();
                    node = {kind: "slice", at: pos, base: node, start, end, inclusive};
                } else node = {kind: "index", at: pos, base: node, start};
                this.take("]");
            } else return node;
        }
    }
}
