// SPDX-License-Identifier: GPL-3.0-only
// The call menu reads the shipped API index. Looking up a name never runs a
// program, sends its source anywhere or requires a working compiler instance.
"use strict";
const rustvCalls = (() => {
    const tokens = typeof module !== "undefined" ? require("./highlight.js").sourceTokens : sourceTokens;

    // Use the editor's lexer, including its interpolation fields. Preserve
    // UTF-16 offsets so a selected span is also a valid textarea range.
    function codeAt(source, cursor) {
        let code = "", i = 0;
        for (const token of tokens(source)) {
            const raw = token[0], comment = raw.startsWith("//");
            if (!comment && token.syntax !== "string" && !raw.startsWith('"')) continue;
            const end = token.index + raw.length;
            if (token.index < cursor && (cursor < end || cursor === end &&
                (comment || (raw === '"' && !token.syntax || !raw.endsWith('"')) && source[end] !== "{"))) return;
            code += source.slice(i, token.index) + " ".repeat(raw.length);
            i = end;
        }
        return code + source.slice(i);
    }

    // A sketch can be halfway through an edit. Index complete headers even
    // when the body (or an earlier call) is unfinished. Incomplete and enum
    // declarations still shadow built-ins. The compiler checks the types.
    function declarations(code) {
        const local = new Map();
        // Callback signatures and tuples can nest inside a parameter list.
        const header = /\s*(<[\w,:+\s]+>\s*)?\(/y;
        const result = /\s*(?:->\s*([\w.,<>()\s]+))?(?=[{;])/y;
        for (const match of code.matchAll(/\b(fn|struct|enum|const|type)\s+([a-zA-Z_]\w*)/g)) {
            const [, kind, name] = match;
            const offset = match.index + match[0].length - name.length;
            local.set(name, null);
            if (kind === "type") {
                const spec = /^\s*(<[\w,\s]+>)?\s*=\s*([\w.,<>()\s]+);/.exec(code.slice(offset + name.length));
                if (spec) local.set(name, {name, offset, alias: true, generics: spec[1] || "", types: [], args: [],
                    returns: spec[2].trim(), summary: "Type alias in this program", browser: true});
                continue;
            }
            if (kind === "const") {
                const field = /^\s*(?::\s*(\w+)\s*)?=/.exec(code.slice(offset + name.length));
                if (field) local.set(name, {name, offset, constant: true, types: [], args: [],
                    returns: field[1] || "", summary: "Constant in this program", browser: true});
                continue;
            }
            if (kind === "enum") continue;
            header.lastIndex = offset + name.length;
            const parts = header.exec(code);
            if (!parts) continue;
            const generics = parts[1]?.trim().replace(/\s+/g, " ") || "";
            let close = header.lastIndex, nested = 1;
            for (; close < code.length && nested && !"{};".includes(code[close]); close++) {
                if (code[close] === "(") nested++;
                if (code[close] === ")") nested--;
            }
            if (nested) continue;
            result.lastIndex = close;
            const tail = result.exec(code);
            if (!tail) continue;
            const fields = code.slice(header.lastIndex, close - 1), args = [], types = [];
            let depth = 0, start = 0;
            for (let i = 0; i <= fields.length; i++) {
                if (fields[i] === "<" || fields[i] === "(") depth++;
                if ((fields[i] === ")" || (fields[i] === ">" && fields[i - 1] !== "-")) && --depth < 0) break;
                if (depth || (i < fields.length && fields[i] !== ",")) continue;
                const field = fields.slice(start, i).trim().replace(/\s+/g, " ");
                if (field || i < fields.length) {
                    const param = /^([a-zA-Z_(][\w.,<>() -]*) ([a-zA-Z_]\w*)$/.exec(field);
                    if (!param) break;
                    types.push(param[1].replace(/^(mut )?fn +\(/, "$1fn("));
                    args.push(param[2]);
                }
                start = i + 1;
            }
            if (start !== fields.length + 1) continue;
            const applied = generics ? "<" + typeArgs(generics).map(t => t.split(":")[0].trim()).join(", ") + ">" : "";
            const returns = kind === "struct" ? name + applied : tail[1]?.trim().replace(/\s+/g, " ") || "unit";
            const summary = kind === "struct" ? "Record in this program" : "Function in this program";
            local.set(name, {name, offset, generics, types, args, returns, summary, browser: name !== "main",
                record: kind === "struct", body: kind === "fn" ? result.lastIndex : undefined});
        }
        return local;
    }

    function argument(entry, text, index) {
        const label = entry.body && /^\s*([a-zA-Z_]\w*)\s*:(?!:)/.exec(text);
        const position = label ? entry.args.indexOf(label[1]) : -1;
        return position < 0 ? {index, skip: 0} : {index: position, skip: label[0].length};
    }

    // Count commas only at this call's depth. Skip inline callback
    // parameters, callback result types, nested records, collection literals and other calls.
    function enclosing(before, entries, imports, local) {
        const stack = [];
        const pattern = /(?<=[(,:])\s*\|[\w.,\s:()[\]{}]+\||::\s*<[\w.,()\s<>]*?>(?=\s*(?:\(|::))|->\s*[\w.]+\s*<[\w.,()\s<>]*>|(?:list|map|set)\s*<[\w.,()\s<>]+>(?=\s*[\[(])|[()[\]{},]/g;
        for (const token of before.matchAll(pattern)) {
            const value = token[0];
            if ("([{".includes(value)) stack.push({value, start: token.index, arg: 0, last: token.index});
            else if (")]}".includes(value)) stack.pop();
            else if (value === "," && stack.length) {
                stack.at(-1).arg++;
                stack.at(-1).last = token.index;
            }
        }
        const frame = stack.findLast(item => item.value === "(");
        if (!frame) return;
        const head = before.slice(0, frame.start).trimEnd().replace(/::\s*<[\w.,()\s<>]*>$/, "").trimEnd();
        const name = /(?:^|[^\w.])(?:([a-zA-Z_]\w*)\.)?([a-zA-Z_]\w*)$/.exec(head);
        if (!name || /\b(?:fn|struct)\s+\w+$/.test(head)) return;
        const key = name[1] ? (imports.get(name[1]) || name[1]) + "." + name[2] : name[2];
        const entry = local.has(key) ? local.get(key) : entries.get(key);
        if (entry && !entry.constant && !entry.alias) {
            const {index, skip} = argument(entry, before.slice(frame.last + 1), frame.arg);
            return {entry, arg: index, last: frame.last + skip, start: frame.start,
                name: name[1] ? name[1] + "." + name[2] : name[2]};
        }
    }

    // Types and simple calls may both have nested, comma-separated arguments.
    // Comments and strings were already blanked out by codeAt.
    function splitItems(text, separator = ",") {
        let depth = 0, start = 0;
        const parts = [];
        for (let i = 0; i < text.length; i++) {
            const c = text[i];
            if ("(<[{".includes(c)) depth++;
            if (")]}".includes(c) || (c === ">" && text[i - 1] !== "-" && text[i - 1] !== "=")) depth--;
            if (depth < 0 || depth > 96) return [];
            if (depth === 0 && text.startsWith(separator, i)) {
                parts.push(text.slice(start, i).trim());
                start = i + separator.length;
                i = start - 1;
            }
        }
        if (depth) return [];
        const last = text.slice(start).trim();
        if (last) parts.push(last);
        return parts;
    }
    const typeBase = type => type.split("<", 1)[0].trim();
    const typeArgs = type => type.includes("<") && type.endsWith(">")
        ? splitItems(type.slice(type.indexOf("<") + 1, -1)) : [];
    const substitute = (text, params) => text.replace(/\b\w+\b/g, token => params.get(token) || token);

    // The source under the cursor is usually incomplete. Follow only
    // visible bindings with a known type, without evaluating the program.
    function recordFields(before, receiver, entries, imports, preferred, local, fields) {
        let fn;
        for (const entry of local.values()) {
            if (entry?.body < before.length && (!fn || entry.body > fn.body)) fn = entry;
        }
        if (!fn) return;
        const qualify = (type, aliases) => type.replace(/\b(\w+)\./g, (_, name) => (aliases.get(name) || name) + ".");
        let names = new Map(fn.args.map((name, i) => [name, fn.types[i]]));
        function resolve(type) {
            for (let i = 0; type && i < 12; i++) {
                const alias = local.get(typeBase(type));
                if (!alias?.alias) return type;
                const keys = typeArgs(alias.generics), args = typeArgs(type);
                if (keys.length !== args.length || alias.returns.length > 512 || type.length > 512) return;
                type = substitute(alias.returns, new Map(keys.map((key, j) => [key, args[j]])));
            }
        }
        const tuple = type => type?.startsWith("(") && type.endsWith(")") ? splitItems(type.slice(1, -1)) : [];
        const members = type => {
            type = resolve(type);
            if (!type) return [];
            if (type.startsWith("(")) return tuple(type).map((field, i) => [String(i), field]);
            const base = typeBase(type);
            const entry = local.get(base) || entries.get(base);
            const pairs = entry?.record ? entry.args.map((arg, i) => [arg, entry.types[i]]) :
                Object.hasOwn(fields, base) ? Object.entries(fields[base]) : [];
            const actual = typeArgs(type);
            if (type.includes("<") && !actual.length) return [];
            if (!actual.length || !entry) return pairs;
            const params = new Map(typeArgs(entry.returns).map((name, i) => [name, actual[i]]));
            return pairs.map(([name, field]) => [name, substitute(field, params)]);
        };
        function follow(path) {
            const [first, ...rest] = path.split(".");
            let type = names.get(first);
            for (const field of rest) {
                if (!type) break;
                type = members(qualify(type, imports)).find(([key]) => key === field)?.[1];
            }
            return resolve(type && qualify(type, imports));
        }
        // Bind a type parameter only from a known argument. Keep a small
        // recursion limit so a partial expression stays cheap to inspect.
        function fill(shape, inferred, depth = 0) {
            if (!shape || shape === "_") return inferred || shape;
            if (!/\b_\b/.test(shape) || !inferred || depth >= 6 || shape.length > 512) return shape;
            const want = resolve(shape), got = resolve(inferred);
            if (!want || !got) return shape;
            const product = want.startsWith("(");
            if (!product && typeBase(want) !== typeBase(got)) return shape;
            const parts = product ? tuple(want) : typeArgs(want);
            const values = product ? tuple(got) : typeArgs(got);
            if (!parts.length || parts.length !== values.length) return shape;
            const inner = parts.map((part, i) => fill(part, values[i], depth + 1)).join(", ");
            return product ? "(" + inner + (parts.length === 1 ? ",)" : ")") : typeBase(want) + "<" + inner + ">";
        }
        function bindingType(annotation, expr) {
            const shape = annotation?.trim();
            return shape && !/\b_\b/.test(shape) ? shape : fill(shape, guess(expr));
        }
        function specialize(entry, inputs, output, depth, explicit) {
            const params = new Map();
            const generic = entry.generics
                ? typeArgs(entry.generics).map(t => t.split(":")[0].trim())
                : entry.module ? output.match(/\b[A-Z]\b/g) || [] : [];
            if (!generic.length || depth >= 6) return output;
            function infer(pattern, type, level = 0) {
                if (!type || !pattern || level > 6) return;
                if (generic.includes(pattern)) params.set(pattern, type);
                else if (pattern.startsWith("(")) {
                    const args = tuple(type);
                    tuple(pattern).forEach((t, i) => infer(t, args[i], level + 1));
                }
                else if (typeBase(pattern) === typeBase(type)) {
                    const args = typeArgs(type);
                    typeArgs(pattern).forEach((t, i) => infer(t, args[i], level + 1));
                }
            }
            splitItems(inputs).forEach((expr, i) => {
                const {index, skip} = argument(entry, expr, i);
                if (expr && entry.types[index]) infer(entry.types[index], guess(expr.slice(skip), depth + 1));
            });
            if (explicit) splitItems(explicit).forEach((type, i) => {
                const name = generic[i];
                if (name) params.set(name, fill(type, params.get(name)));
            });
            const result = substitute(output, params);
            return result.length <= 512 ? result : output;
        }
        function guess(expr, depth = 0) {
            expr = expr.trim();
            if (depth < 6 && expr.startsWith("(") && expr.endsWith(")")) {
                const values = splitItems(expr.slice(1, -1));
                if (values.length === 1 && !/,\s*\)$/.test(expr)) return guess(values[0], depth + 1);
                if (values.length) return "(" + values.map(value => guess(value, depth + 1) || "_").join(", ") + ")";
            }
            const literal = depth < 6 && expr.endsWith("]") &&
                /^(?:(map|set|list)\s*(<[\w.(),<>\s]+>)?\s*)?\[/.exec(expr);
            if (literal) {
                const kind = literal[1] || "list";
                const shape = literal[2] && kind + literal[2];
                if (shape && !/\b_\b/.test(shape)) return shape;
                if (literal[1] && !shape && names.has(kind)) return;
                const loop = expr.slice(literal[0].length, -1).trim();
                const collected = type => {
                    if (!type) return shape;
                    const args = kind === "map" ? tuple(type) : [type];
                    if (!args.length) return shape;
                    return fill(shape, kind + "<" + args.join(", ") + ">");
                };
                if (/^for\b/.test(loop)) {
                    // Work back from the value block. The pattern itself
                    // can have braces, e.g. a named record in a for let.
                    let start = loop.length - 1, level = 0;
                    if (loop[start] !== "}") return;
                    for (; start >= 0; start--) {
                        if (loop[start] === "}") level++;
                        if (loop[start] === "{" && --level === 0) break;
                    }
                    if (start < 0) return;
                    const outer = names;
                    names = new Map(names);
                    bindings(loop.slice(0, start).trim(), false, depth + 1);
                    const type = guess(loop.slice(start + 1, -1), depth + 1);
                    names = outer;
                    return collected(type);
                }
                for (const item of splitItems(loop)) {
                    if (item.startsWith("..")) {
                        const source = guess(item.slice(2), depth + 1);
                        if (source && typeBase(source) === kind) return fill(shape, source);
                    } else if (kind === "map") {
                        const [key, value] = splitItems(item, "=>");
                        if (value) return collected("(" + (guess(key, depth + 1) || "_") + ", " +
                            (guess(value, depth + 1) || "_") + ")");
                    } else {
                        const type = guess(item, depth + 1);
                        if (type) return collected(type);
                    }
                }
                return shape;
            }
            if (/^\d+$/.test(expr)) return "int";
            if (/^(true|false)$/.test(expr)) return "bool";
            const match = /^([\w.]+)\s*(?:::\s*<([\w.<>,()\s]+?)>\s*)?(?:(\([\s\S]*\)|::\s*\{[\s\S]*\})\s*(\?)?)?$/.exec(expr);
            if (!match) return;
            if (!match[3]) return follow(match[1]);
            const name = qualify(match[1], imports);
            const entry = local.has(name) ? local.get(name) : entries.get(name);
            if (!entry) return;
            const inputs = match[3][0] === "(" ? match[3].slice(1, -1) : "";
            const output = resolve(specialize(entry, inputs, entry.returns, depth, match[2]));
            return match[4] && output ? typeArgs(output)[0] : output;
        }

        // Follow destructuring without running a match. A pattern can hide a
        // visible outer name even when its new type is still incomplete.
        function bind(pattern, type, depth = 0) {
            if (depth > 12 || pattern === "_" || !pattern) return;
            type = resolve(type);
            const alias = /^([\s\S]+?)\s+as\s+([a-zA-Z_]\w*)$/.exec(pattern);
            if (alias) {
                names.set(alias[2], type);
                bind(alias[1], type, depth + 1);
                return;
            }
            if (/^[a-zA-Z_]\w*$/.test(pattern)) {
                names.set(pattern, type);
                return;
            }
            if (pattern.startsWith("(") && pattern.endsWith(")")) {
                const items = tuple(type);
                splitItems(pattern.slice(1, -1)).forEach((item, i) => bind(item, items[i], depth + 1));
                return;
            }
            if (pattern.startsWith("[") && pattern.endsWith("]")) {
                const list = type && typeBase(type) === "list" ? type : undefined;
                const item = list && typeArgs(list)[0];
                for (const part of splitItems(pattern.slice(1, -1))) {
                    if (part.startsWith("..")) bind(part.slice(2).trim(), list, depth + 1);
                    else bind(part, item, depth + 1);
                }
                return;
            }
            const payload = /^(some|ok|err)\s*\(([\s\S]*)\)$/.exec(pattern);
            if (payload) {
                const base = payload[1] === "some" ? "option" : "result";
                const args = type && typeBase(type) === base ? typeArgs(type) : [];
                const value = payload[1] === "err" ? args[1] || (args[0] && "text") : args[0];
                bind(splitItems(payload[2])[0], value, depth + 1);
                return;
            }
            const record = /^([\w.]+)\s*::\s*\{([\s\S]*)\}$/.exec(pattern);
            if (!record) return;
            const owner = qualify(record[1], imports);
            const fields = new Map(members(type && typeBase(type) === owner ? type : owner));
            for (const field of splitItems(record[2])) {
                const pair = /^(\w+)(?:\s*:\s*([\s\S]+))?$/.exec(field);
                if (pair) bind(pair[2] || pair[1], fields.get(pair[1]), depth + 1);
            }
        }
        function bindings(head, editing = false, depth = 0) {
            // A comprehension can be inside a call or an assignment. Only
            // consider a header while its opening bracket is still active.
            const brackets = [];
            for (const token of head.matchAll(/[\[\]]/g)) {
                if (token[0] === "[") brackets.push(token.index + 1);
                else brackets.pop();
            }
            for (let i = brackets.length - 1; i >= 0; i--) {
                const part = head.slice(brackets[i]).trimStart();
                if (/^for\b/.test(part)) { head = part; break; }
            }
            const loop = /^for\s+(?:let\s+)?([\s\S]*?)\s+in\s+([\s\S]+)$/.exec(head);
            if (loop) {
                const guard = loop[2].search(/\s+if\s+/);
                if (editing && guard < 0) return;
                const patterns = splitItems(loop[1]);
                const type = guess(guard < 0 ? loop[2] : loop[2].slice(0, guard), depth) || "";
                const [first, second] = typeArgs(type);
                const keyed = typeBase(type) === "map";
                if (patterns.length === 2) bind(patterns[0], keyed ? first : "int");
                bind(patterns.at(-1), keyed || typeBase(type) === "map_value_view" ? second : first);
                if (guard >= 0) conditionBindings(loop[2].slice(guard).trimStart(), editing, depth);
                return;
            }
            conditionBindings(head, editing, depth);
        }
        // A completed test binds names in each later test and in its
        // success block. Keep && inside a call or subscript in that value.
        function conditionBindings(head, editing, level) {
            const prefix = /^(?:else\s+|return\s+|let\s+\w+\s*=\s*)?(?:if|while)\s+/.exec(head);
            if (!prefix) return;
            let start = prefix[0].length, depth = 0;
            function clause(end) {
                const pattern = /^let\s+([^=]+)=\s*([\s\S]*)$/.exec(head.slice(start, end).trim());
                if (pattern) bind(pattern[1].trim(), guess(pattern[2], level));
            }
            for (const token of head.matchAll(/&&|[()[\]{}]/g)) {
                if (token[0] === "&&") {
                    if (!depth) {
                        clause(token.index);
                        start = token.index + 2;
                    }
                } else if ("([{".includes(token[0])) depth++;
                else depth--;
            }
            if (!editing && !depth) clause(head.length);
        }

        // Retain only active scopes. An inner binding stops shadowing its
        // parent as soon as its block ends. A named record or callback can
        // itself occur inside a let initializer, before its final semicolon.
        const stack = [{start: fn.body + 1, done: []}];
        const boundary = /[{}\[\];]/g;
        boundary.lastIndex = fn.body + 1;
        for (let token; (token = boundary.exec(before));) {
            const top = stack.at(-1);
            if (token[0] === "[") { top.brackets = (top.brackets || 0) + 1; continue; }
            if (token[0] === "]") { if (top.brackets) top.brackets--; continue; }
            if (token[0] === ";" && top.brackets) continue;
            if (token[0] === "{") {
                if (stack.length >= 96) return;
                stack.push({start: boundary.lastIndex, head: before.slice(top.start, token.index).trim(), done: []});
            } else if (token[0] === "}") {
                stack.pop();
                if (!stack.length) return;
                if (/^(if|while|loop|for|match|else)\b/.test(top.head) && !top.head.endsWith("::")) {
                    stack.at(-1).start = boundary.lastIndex;
                }
            } else {
                top.done.push(before.slice(top.start, token.index).trim());
                top.start = boundary.lastIndex;
            }
        }
        function callback(head, block) {
            const pattern = /(?:^|[(,:])\s*\|([\w.,\s:()[\]{}]+)\|\s*(?:->\s*[\w.,()<>\s]+)?/g;
            for (const match of head.matchAll(pattern)) {
                const after = head.slice(match.index + match[0].length);
                if (block && after.trim()) continue;
                let depth = 0, closed = false;
                for (const ch of after) {
                    if ("([{".includes(ch)) depth++;
                    if ((")]}".includes(ch) && --depth < 0) || (ch === "," && !depth)) { closed = true; break; }
                }
                if (closed) continue;
                const prefix = head.slice(0, match.index + match[0].indexOf("|"));
                const call = enclosing(prefix, entries, imports, local);
                const signature = call?.entry.types[call.arg];
                const raw = /^(?:mut )?fn\((.*)\)\s*->/.exec(signature)?.[1];
                const types = raw && splitItems(specialize(call.entry, prefix.slice(call.start + 1), raw, 0));
                splitItems(match[1]).forEach((pattern, i) => bind(pattern, types?.[i]));
            }
        }
        for (const block of stack) {
            if (block.head) {
                callback(block.head, true);
                bindings(block.head);
            }
            for (const line of block.done) {
                const binding = /^let\s+(?:mut\s+)?(\w+)\s*(?::\s*([\w.<>,()\s]+))?\s*=\s*([\s\S]*)$/.exec(line);
                if (binding) names.set(binding[1], bindingType(binding[2], binding[3]));
                else {
                    const unpack = /^let\s+(?:mut\s+)?([^=]+?)\s*(?::\s*([\w.<>,()\s]+))?=\s*([\s\S]*?)(?:\s+else\s*\{[\s\S]*)?$/.exec(line);
                    if (unpack) bind(unpack[1].trim(), bindingType(unpack[2], unpack[3]));
                }
            }
        }
        const current = before.slice(stack.at(-1).start).trimStart();
        bindings(current, true);
        callback(current, false);
        const owner = follow(receiver);
        if (!owner) return;
        return members(owner).map(([field, type]) => ({
            name: receiver + "." + field,
            entry: {name: typeBase(owner), offset: local.get(typeBase(owner))?.offset, field,
                returns: qualify(type, preferred), summary: "Field of " + qualify(owner, preferred)},
        }));
    }

    function context(source, cursor, entries, manual = false, fields = {}) {
        if (source.length > 32768) return;
        const code = codeAt(source, cursor);
        if (code === undefined) return;
        const imports = new Map(), preferred = new Map();
        for (const match of code.matchAll(/\buse\s+(?:std\s+)?(\w+)(?:\s+as\s+(\w+))?\s*;/g)) {
            imports.set(match[1], match[1]);
            imports.set(match[2] || match[1], match[1]);
            preferred.set(match[1], match[2] || match[1]);
        }
        const local = declarations(code);
        const before = code.slice(0, cursor);
        const call = enclosing(before, entries, imports, local);
        const prefix = /(?:^|[^\w.])(?:([a-zA-Z_]\w*(?:\.\w+)*)\.)?(\w*)$/.exec(before);
        if (!prefix || (!prefix[1] && !manual) ||
            /\b(?:use\s+(?:std\s+)?|(?:fn|struct|enum|const|type)\s+)\w*$/.test(before)) return {call};
        const qualifier = prefix[1], moduleName = imports.get(qualifier) || qualifier;
        const start = cursor - prefix[2].length - (qualifier ? qualifier.length + 1 : 0);
        const tail = /^\w*/.exec(code.slice(cursor))[0];
        const end = cursor + tail.length;
        // With the caret at the start of an existing word, look up that
        // word instead of offering to replace a declaration with a call.
        if (!prefix[2] && !qualifier && /^(use|fn|let|const|struct|enum|type|copy|eq|pub|return)$/.test(tail)) return {call};
        const query = (prefix[2] || tail).toLowerCase();
        if (qualifier && !imports.has(qualifier)) {
            const choices = recordFields(before, qualifier, entries, imports, preferred, local, fields);
            if (choices?.length) {
                const matches = choices.filter(c => c.entry.field.toLowerCase().includes(query));
                const score = c => c.entry.field === query ? 0 : c.entry.field.startsWith(query) ? 1 : 2;
                matches.sort((a, b) => score(a) - score(b));
                return {matches, start, end, call};
            }
            // Only an explicit lookup may introduce a new module import.
            if (!manual) return {call};
        }
        if (manual && !qualifier && !prefix[2] && call) return {call};
        const matches = [];
        for (const entry of [...local.values(), ...entries.values()]) {
            if (!entry?.browser || qualifier && entry.module !== moduleName) continue;
            const member = entry.name.split(".").at(-1);
            const module = entry.module;
            if (module === "core" && (qualifier || local.has(member))) continue;
            if (imports.has(module) && imports.get(module) !== module) continue;
            const using = preferred.get(module);
            const name = !module || module === "core" ? member : (qualifier || using || module) + "." + member;
            const lower = member.toLowerCase();
            const score = !query ? 2 : lower === query ? 0 : lower.startsWith(query) ? 1 :
                lower.includes(query) ? 2 : !qualifier && name.toLowerCase().startsWith(query) ? 3 : 4;
            if (score === 4) continue;
            const add = using ? "" : entry.statement;
            // For equally good name matches prefer this file, followed by
            // imports, built-ins and finally calls that need a new import.
            const priority = !module ? 0 : using ? 1 : add ? 3 : 2;
            matches.push({entry, name, add, score: score * 4 + priority});
        }
        matches.sort((a, b) => a.score - b.score || a.name.localeCompare(b.name, "en"));
        const callback = /^(?:mut )?fn\(/.test(call?.entry.types[call.arg]) && !code.slice(call.last + 1, start).trim();
        return {matches, start, end, call, callback};
    }

    function importStart(source, offset) {
        // Keep introductory license and project comments at the top.
        return /^(?:[ \t]*(?:\/\/[^\n]*)?\n)*/.exec(source.slice(0, offset))[0].length;
    }

    // One edit (including any new import) keeps the whole insertion undoable.
    // If the next token is already a call, leave its arguments untouched.
    function completion(source, site, choice) {
        let {start, end, callback} = site;
        const {entry, name, add} = choice;
        const generic = entry.module === "core" && ["list", "map", "set"].includes(entry.name);
        const keep = entry.field || entry.constant || entry.alias || callback || /^\s*\(/.test(source.slice(end));
        let value = keep ? name : generic ? entry.returns + "()" : name + "()";
        let pos = value.length, selected = 0;
        if (entry.alias && entry.generics && !/^\s*</.test(source.slice(end))) {
            value += "<>";
            pos++;
        } else if (!keep && generic) {
            pos = name.length + 1;
            selected = 1;
        } else if (!keep && entry.args.length) pos--;
        if (add) {
            const header = importStart(source, start);
            const prefix = add + "\n" + source.slice(header, start);
            value = prefix + value;
            pos += prefix.length;
            start = header;
        }
        return {start, end, value, cursor: start + pos, selected};
    }

    // RustV columns count Unicode scalars. Textarea offsets count UTF-16
    // units, including a second unit for each supplementary character.
    function offset(source, line, column) {
        const lines = source.split("\n");
        return lines.slice(0, line - 1).reduce((n, s) => n + s.length + 1, 0) +
            [...(lines[line - 1] || "")].slice(0, column - 1).join("").length;
    }
    // A fix is always a single, user-initiated identifier edit or import.
    // Check the exact diagnostic shape and source span before offering one.
    function repair(source, error) {
        const at = /^main\.rv:(\d+):(\d+): (.*)\n  = (.+)$/.exec(error);
        if (!at) return;
        const start = offset(source, Number(at[1]), Number(at[2]));
        const word = /^(?:unknown (?:value |constant |local |field |function |standard module |\w+ operation \w+\.)|missing import for )(\w+(?:\.\w+)?)$/.exec(at[3])
            || /^unknown field (\w+) in \w+(?:::\w+)?$/.exec(at[3]);
        if (!word || !source.startsWith(word[1], start)) return;
        const end = start + word[1].length;
        if (/\w/.test(source[end] || "") || /\w/.test(source[start - 1] || "")) return;
        const spelling = /^did you mean \x60(\w+(?:\.\w+)?)\x60\?$/.exec(at[4]);
        if (spelling) {
            const value = spelling[1];
            return {start, end, value, cursor: start + value.length, selected: 0, label: "Use " + value};
        }
        const missing = /^add \x60(use (?:lantern|std \w+);)\x60 at the top of this file$/.exec(at[4]);
        if (missing) {
            const point = importStart(source, start);
            const value = missing[1] + "\n";
            return {start: point, end: point, value, cursor: end + value.length, selected: 0, label: "Add " + missing[1]};
        }
    }
    return {context, completion, offset, repair};
})();

if (typeof module !== "undefined") module.exports = rustvCalls;

// Keep focus and ordinary editing in the textarea. The popup sits at the
// opposite edge of the editor from the caret, even on a narrow touch screen.
function assistCalls(editor) {
    const toggle = $("#open-calls");
    const panel = document.createElement("div");
    panel.hidden = true;
    panel.id = "call-tips";
    panel.innerHTML =
        '<div id="call-options" role="listbox" aria-label="Available calls"></div>' +
        '<div class="call-info"><div id="call-signature" role="status"></div>' +
        '<p id="call-note"></p><a id="call-guide"></a><button id="call-definition"></button></div>' +
        '<button id="close-calls" aria-label="Dismiss call help" title="Dismiss (Esc)">' + icon("close") + '</button>';
    editor.closest(".editor-stack").append(panel);
    editor.setAttribute("aria-autocomplete", "list");
    editor.setAttribute("aria-controls", "call-options");
    const options = $("#call-options"), label = $("#call-signature"), note = $("#call-note");
    const guide = $("#call-guide"), definition = $("#call-definition");
    let entries, site, selected, explicit = false, editing = false;

    function hide() {
        site = null;
        panel.hidden = true;
        explicit = false;
        editor.removeAttribute("aria-activedescendant");
        toggle.setAttribute("aria-expanded", "false");
    }
    function place() {
        if (panel.hidden) return;
        const line = editor.value.slice(0, editor.selectionStart).split("\n").length - 1;
        const metric = getComputedStyle(editor);
        const y = parseFloat(metric.paddingTop) + (line + 0.5) * parseFloat(metric.lineHeight) - editor.scrollTop;
        panel.classList.toggle("above", y > editor.clientHeight / 2);
    }
    function describe({entry, name, arg, add}) {
        if (entry.field) {
            label.innerHTML = '<b>' + html(name) + '</b> → ' + html(entry.returns);
        } else {
            describeCall(entry, name, arg, add);
        }
        note.textContent = entry.summary;
        const here = entry.offset !== undefined;
        guide.hidden = here;
        definition.hidden = !here;
        if (here) {
            const line = editor.value.slice(0, entry.offset).split("\n").length;
            definition.textContent = "Go to line " + line + " →";
            definition.onclick = () => {
                hide();
                editor.focus();
                editor.setSelectionRange(entry.offset, entry.offset + entry.name.length);
                editor.scrollTop = Math.max(0, (line - 4) * parseFloat(getComputedStyle(editor).lineHeight));
            };
        } else {
            guide.href = entry.field ? "#guide/api-types/" + MANUAL.apiTypes[entry.name] : "#api/" + entry.name;
            guide.textContent = "Read " + entry.name + " →";
        }
        label.parentElement.scrollTop = 0;
        const active = label.querySelector("mark");
        if (active) label.parentElement.scrollTop = Math.max(0, active.offsetTop - label.offsetTop - 24);
    }
    function describeCall(entry, name, arg, add) {
        // Match types to the alias in the inserted code. Keep the canonical
        // spelling for the documentation destination.
        const prefix = name.slice(0, name.indexOf(".") + 1);
        const typeName = type => prefix ? type.replaceAll(entry.module + ".", prefix) : type;
        const parameters = entry.args.map((field, i) => {
            const text = '<span>' + html(typeName(entry.types[i])) + '</span> ' + html(field);
            return arg === i ? '<mark>' + text + '</mark>' : text;
        });
        label.innerHTML = entry.alias ? '<b>type ' + html(name + entry.generics) + '</b> = ' + html(entry.returns) :
            entry.constant ? '<b>const ' + html(name) + '</b>' + (entry.returns ? ": " + html(entry.returns) : "") :
            '<b>' + html(name) + '</b>' + html(entry.generics || "") + '(' + parameters.join(", ") + ') → ' +
            html(typeName(entry.returns)) + (add ? '<div class="call-import">Adds ' + html(add) + '</div>' : "");
    }
    function select(index) {
        options.children[selected]?.setAttribute("aria-selected", "false");
        const item = options.children[index];
        item.setAttribute("aria-selected", "true");
        editor.setAttribute("aria-activedescendant", item.id);
        selected = index;
        describe(site.matches[index]);
        if (item.offsetTop < options.scrollTop) options.scrollTop = item.offsetTop;
        else if (item.offsetTop + item.offsetHeight > options.scrollTop + options.clientHeight)
            options.scrollTop = item.offsetTop + item.offsetHeight - options.clientHeight;
        if (item.offsetLeft < options.scrollLeft) options.scrollLeft = item.offsetLeft;
        else if (item.offsetLeft + item.offsetWidth > options.scrollLeft + options.clientWidth)
            options.scrollLeft = item.offsetLeft + item.offsetWidth - options.clientWidth;
    }
    function refresh(manual = false) {
        if (editing) return;
        if (editor.selectionStart !== editor.selectionEnd) return hide();
        entries ??= new Map(MANUAL.api.map(entry => [entry.name, entry]));
        explicit = manual;
        site = rustvCalls.context(editor.value, editor.selectionStart, entries, manual, MANUAL.apiFields);
        const choices = site?.matches?.length;
        if (!choices && !site?.call) return hide();
        panel.hidden = false;
        toggle.setAttribute("aria-expanded", "true");
        editor.removeAttribute("aria-activedescendant");
        options.hidden = !choices;
        options.replaceChildren();
        if (choices) {
            options.innerHTML = site.matches.map(({entry, name, add}, i) =>
                '<div id="choice-' + i + '" role="option" data-index="' + i +
                '" aria-selected="false" title="' + html(entry.field ? name + " → " + entry.returns :
                    entry.alias ? "type " + name + entry.generics + " = " + entry.returns :
                    entry.constant ? "const " + name : signature(entry)) + '">' +
                html(name) + (add ? '<span aria-label="Adds an import">+</span>' : "") + '</div>').join("");
            options.scrollLeft = options.scrollTop = 0;
            select(0);
        } else {
            describe(site.call);
        }
        place();
    }
    function insert(index) {
        const choice = site?.matches?.[index];
        if (!choice) return;
        apply(rustvCalls.completion(editor.value, site, choice));
        if (!choice.entry.field) refresh();
    }
    function apply(edit) {
        hide();
        editing = true;
        try {
            editor.focus({preventScroll: true});
            editor.setSelectionRange(edit.start, edit.end);
            // The native editing command preserves the browser's undo stack.
            if (!document.execCommand?.("insertText", false, edit.value)) {
                editor.setRangeText(edit.value, edit.start, edit.end, "end");
                editor.dispatchEvent(new Event("input", {bubbles: true}));
            }
            editor.setSelectionRange(edit.cursor, edit.cursor + edit.selected);
        } finally {
            editing = false;
        }
    }
    function key(event) {
        if (event.isComposing) return;
        if (event.ctrlKey && event.code === "Space") {
            event.preventDefault();
            refresh(true);
            return;
        }
        if (panel.hidden) return;
        if (event.key === "Escape") { event.preventDefault(); hide(); return; }
        if (event.key === "Tab" || event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) {
            hide();
            return;
        }
        const count = options.childElementCount;
        if (count && ["ArrowUp", "ArrowDown", "Enter"].includes(event.key)) {
            event.preventDefault();
            if (event.key === "Enter") insert(selected);
            else select((selected + (event.key === "ArrowDown" ? 1 : -1) + count) % count);
        } else if (/^(Arrow|Page|Home|End|Enter)/.test(event.key)) hide();
    }
    toggle.onclick = () => {
        editor.focus({preventScroll: true});
        if (!panel.hidden) hide();
        else {
            refresh(true);
            if (panel.hidden) notify("Place the cursor at a call or type the start of a field name.");
        }
    };
    options.onmousedown = toggle.onmousedown = event => event.preventDefault();
    options.onclick = event => {
        const choice = event.target.closest("[data-index]");
        if (choice) insert(Number(choice.dataset.index));
    };
    $("#close-calls").onclick = () => { hide(); editor.focus({preventScroll: true}); };
    editor.addEventListener("click", hide);
    editor.addEventListener("scroll", place);
    function input(event) {
        if (editing) return;
        if (event.isComposing || document.activeElement !== editor ||
            !/^(insertText|deleteContent)/.test(event.inputType)) return hide();
        refresh(explicit);
    }
    const source = editor.closest(".source-panel");
    source.addEventListener("focusout", event => {
        if (event.relatedTarget !== editor && event.relatedTarget !== toggle &&
            !panel.contains(event.relatedTarget)) hide();
    });
    return {key, hide, apply, input};
}
