// SPDX-License-Identifier: GPL-3.0-only
// The editor and the script-free reader share the same escaped markup.
"use strict";
const html = value => String(value).replaceAll("&", "&amp;").replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;").replaceAll('"', "&quot;").replaceAll("'", "&#39;");

// Keep an f-string in one token until its expressions are scanned. Only
// hide strings within fields, retaining UTF-16 positions in the editor.
function outerStrings(source) {
    if (!source.includes('f"')) return source;
    const pieces = [];
    let start = 0;
    function endOfString(quote, level) {
        const interpolated = source[quote - 1] === "f" && !/\w/.test(source[quote - 2] || "");
        let braces = 0, legacy = false;
        for (let i = quote + 1; i < source.length && source[i] !== "\n"; i++) {
            const ch = source[i];
            if (ch === "\\") {
                if (braces && source[i + 1] === '"') legacy = !legacy;
                if (legacy && source.startsWith('\\\\\\"', i)) i += 3;
                else if (source.startsWith("\\u{", i)) {
                    const escape = /^\\u\{[\da-fA-F_]*\}/.exec(source.slice(i));
                    i += escape ? escape[0].length - 1 : 1;
                } else i++;
            } else if (ch === '"') {
                if (!braces || legacy) return i + 1;
                if (level >= 24) return -1;
                const end = endOfString(i, level + 1);
                if (end < 0) return -1;
                if (level === 0) {
                    pieces.push(source.slice(start, i), " ".repeat(end - i));
                    start = end;
                }
                i = end - 1;
            } else if (interpolated && !legacy) {
                if (ch === "{" && !braces && source[i + 1] === "{") i++;
                else if (ch === "{") braces++;
                else if (ch === "}" && braces) braces--;
            }
        }
        return -1;
    }
    const pattern = /\/\/[^\n]*|"/g;
    for (let found; (found = pattern.exec(source));) {
        if (found[0] !== '"') continue;
        const end = endOfString(found.index, 0);
        if (end < 0) break;
        pattern.lastIndex = end;
    }
    return pieces.length ? pieces.join("") + source.slice(start) : source;
}

// Ignore strings and comments in declarations. Leave offsets in UTF-16 so
// an import or call can be selected directly in the source textarea.
function sourceDeclarations(source) {
    const program = outerStrings(source).replace(/\/\/[^\n]*|"(?:\\.|[^"\\\n])*"?/g, raw => " ".repeat(raw.length));
    const local = new Set(Array.from(program.matchAll(/\b(?:fn|struct|enum|const|type)\s+(\w+)/g), m => m[1]));
    const imports = [];
    const pattern = /\buse\s+(?:(std|sdk|rust|local|lantern)\s+)?(\w+)(?:\s+as\s+(\w+))?\s*;/g;
    for (const match of program.matchAll(pattern)) {
        const [, kind, name, alias] = match;
        imports.push({kind: kind || name, name, alias, start: match.index, end: match.index + match[0].length});
    }
    return {program, local, imports};
}

// Resolve qualified calls in documentation, including renamed imports.
// Keep the editor's plain highlighting path free of links and tab stops.
function callResolver(source, entries, declarations = sourceDeclarations(source)) {
    const {program, local, imports} = declarations;
    const aliases = new Map();
    for (const {kind, name, alias} of imports) {
        const prefix = kind === "local" || kind === "rust" ? "@" + kind : name;
        aliases.set(name, prefix);
        if (alias) aliases.set(alias, prefix);
    }
    const qualified = (prefix, name) => (aliases.get(prefix) || prefix) + "." + name;
    // Link calls with explicit type arguments, including nested containers
    // and function types. The > in a return arrow closes no type list.
    function typedCall(end, container) {
        const prefix = container ? /^\s*(?:::\s*)?</ : /^\s*::\s*</;
        const opening = prefix.exec(source.slice(end));
        if (!opening) return false;
        let depth = 1;
        for (let i = end + opening[0].length; i < source.length; i++) {
            const c = source[i];
            if (c === "<") depth++;
            else if (c === ">" && source[i - 1] !== "-" && --depth === 0) {
                return /^\s*(?:\(|::\s*\{)/.test(source.slice(i + 1));
            } else if (";{}[]\"".includes(c)) break;
        }
        return false;
    }
    // In seq.map(values, text.lower) the callback has no parentheses of
    // its own. Count arguments in its enclosing call, skipping nested lists
    // and expressions. Check the signature so ordinary values stay plain.
    function callback(start, end) {
        if (!/^\s*[,)]/.test(program.slice(end)) || !/,\s*$/.test(program.slice(0, start))) return false;
        let depth = 0, arg = 0;
        for (let i = start - 1; i >= 0; i--) {
            const c = program[i];
            if (")]}".includes(c)) depth++;
            else if ("([{".includes(c)) {
                if (depth) { depth--; continue; }
                if (c !== "(") break;
                const owner = /(?:\b(\w+)\.)?(\w+)\s*$/.exec(program.slice(0, i));
                if (!owner) break;
                const name = owner[1] ? qualified(owner[1], owner[2]) : owner[2];
                return /^(?:mut )?fn\(/.test(entries.get(name)?.types?.[arg]);
            } else if (!depth && c === ",") arg++;
        }
        return false;
    }
    return (token, previous) => {
        if (token.syntax) return;
        const word = token[0], end = token.index + word.length;
        if (!/^[A-Za-z_]/.test(word)) return;
        let name = word, start = token.index;
        if (previous && source.slice(previous.index + previous[0].length, token.index).trim() === ".") {
            if (source[previous.index - 1] === ".") return;
            name = qualified(previous[0], word);
            start = previous.index;
        } else if (source[token.index - 1] === "." || local.has(word)) return;
        // Named record construction, updates and patterns use Type::{...}.
        if (/^\s*(?:\(|::\s*\{)/.test(source.slice(end)) ||
            typedCall(end, /^(list|map|set)$/.test(name))) return name;
        if (entries?.get?.(name) && callback(start, end)) return name;
    };
}

// Highlight ordinary expressions inside f-strings and index their calls.
// Leave the raw escapes and doubled braces untouched in the source mirror.
function* interpolationTokens(token, source) {
    const raw = source.slice(token.index, token.index + token[0].length);
    const part = (start, end, syntax) => ({0: raw.slice(start, end), index: token.index + start, syntax});
    const expression = function* (start, end) {
        for (const item of sourceTokens(raw.slice(start, end))) {
            item.index += token.index + start;
            yield item;
        }
    };
    yield part(0, 1, "keyword");
    let start = 1, depth = 0, quoted = false;
    const symbols = /\\u\{[\da-fA-F_]*\}|\\\\\\"|\\.|[{}]/g;
    for (const item of token[0].matchAll(symbols)) {
        const i = item.index, ch = item[0];
        if (i < start) continue;
        if (!depth) {
            if (ch !== "{") continue;
            if (raw[i + 1] === "{") {
                yield part(start, i + 2, "string");
                start = i + 2;
                continue;
            }
            yield part(start, i, "string");
            yield part(i, i + 1, "keyword");
            depth = 1;
            start = i + 1;
        } else if (ch === '\\"') {
            if (quoted) {
                yield part(start, i + 2, "string");
                start = i + 2;
            } else {
                yield* expression(start, i);
                start = i;
            }
            quoted = !quoted;
        } else if (!quoted) {
            if (ch === "{") depth++;
            if (ch === "}" && --depth === 0) {
                const format = /:(?:[<>^]?\d+)?(?:\.\d+[feE]?|[boxX])?$/.exec(raw.slice(start, i));
                const end = format ? start + format.index : i;
                yield* expression(start, end);
                if (format) yield part(end, i, "number");
                yield part(i, i + 1, "keyword");
                start = i + 1;
            }
        }
    }
    if (start < raw.length) yield part(start, raw.length, "string");
}

function* sourceTokens(source) {
    const code = /(?:\bf)?"(?:\\.|[^"\\\n])*"?|\/\/[^\n]*|\b(?:(?:0x[0-9a-fA-F_]+|0o[0-7_]+|0b[01_]+)(?:i64)?|\d[\d_]*i64|\d[\d_]*(?:\.\d[\d_]*)?(?:[eE][+-]?\d[\d_]*)?(?:f32|f64)?)\b|\b[A-Za-z_]\w*\b/g;
    for (const token of outerStrings(source).matchAll(code)) {
        if (token[0].startsWith('f"')) yield* interpolationTokens(token, source);
        else yield token;
    }
}

// The sprite and melody editors need punctuation and exact source ranges.
// They skip comments and leave the contents of quotes opaque.
function lanternSource(source) {
    // A token's offset is in UTF-16 code units, just like textarea selections.
    const pattern = /\/\/[^\n]*|"(?:\\[^\n]|[^"\\\n])*"?|\n|\w+|\S/g;
    const tokens = [], names = new Set();
    let line = 1, prefix;
    for (const part of source.matchAll(pattern)) {
        const text = part[0];
        if (text === "\n") line++;
        else if (!text.startsWith("//")) {
            tokens.push({text, line, at: part.index});
            if (/^[A-Za-z_]/.test(text)) names.add(text);
        }
    }
    const word = i => tokens[i]?.text;
    for (let i = 0; i < tokens.length; i++) {
        if (word(i) !== "use" || word(i + 1) !== "lantern") continue;
        if (word(i + 2) === ";") prefix ??= "lantern";
        if (word(i + 2) === "as" && /^[a-zA-Z_]\w*$/.test(word(i + 3)) && word(i + 4) === ";") {
            prefix = word(i + 3);
        }
    }
    return {tokens, names, prefix};
}

// Keep the reverse index, project target hints and code links in agreement.
function* callSites(source, names, declarations) {
    const resolve = callResolver(source, names, declarations);
    let previous;
    for (const token of sourceTokens(source)) {
        const name = resolve(token, previous);
        if (names.has(name)) {
            const start = name.includes(".") ? previous.index : token.index;
            yield {name, start, end: token.index + token[0].length};
        }
        previous = token;
    }
}

function usedCalls(source, names) {
    return Array.from(new Set(Array.from(callSites(source, names), site => site.name)));
}

function highlight(source, selected, links) {
    const resolve = (selected || links) && callResolver(source, links);
    const seen = links && new Set();
    let result = "", i = 0, previous;
    for (const token of sourceTokens(source)) {
        const text = token[0], end = token.index + text.length;
        result += html(source.slice(i, token.index));
        let css;
        if (token.syntax) css = token.syntax;
        else if (text.startsWith("//")) css = "comment";
        else if (text.startsWith('"')) css = "string";
        else if (/^\d/.test(text) || /^(true|false)$/.test(text)) css = "number";
        else if (/^(fn|return|let|const|mut|if|else|match|copy|eq|struct|type|impl|trait|self|Self|module|use|local|as|std|for|in|break|continue|spawn|while|loop|try|enum|pub|async|await)$/.test(text)) css = "keyword";
        else if (/^(int|i64|f32|f64|path|bytes|unit|bool|list|set|map|map_key_view|map_value_view|text|option|result|image)$/.test(text) || /^[A-Z]/.test(text)) css = "type";
        else if (source[end] === "(") css = "method";
        const name = resolve && resolve(token, previous);
        if (selected && selected === name) {
            result += '<span class="api-highlight">' + html(text) + '</span>';
        } else {
            const markup = css ? '<span class="tok-' + css + '">' + html(text) + "</span>" : html(text);
            const ref = name && links?.get(name);
            if (!ref) result += markup;
            else {
                // Only the first occurrence of each call needs a keyboard stop.
                const tab = seen.has(name) ? ' tabindex="-1"' : "";
                seen.add(name);
                result += '<a class="code-ref" href="' + html(ref.href) + '" title="' + html(ref.title) + '"' +
                    tab + '>' + markup + '</a>';
            }
        }
        previous = token;
        i = end;
    }
    return result + html(source.slice(i));
}

if (typeof module !== "undefined") module.exports = {highlight, usedCalls, sourceTokens, lanternSource, callSites, sourceDeclarations};
