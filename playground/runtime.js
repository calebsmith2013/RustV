// Evaluate only known RustV operations. The worker has no host-call escape hatch.
const WORK_LIMIT = 350000, SPACE_LIMIT = 8 * 1024 * 1024;
const MUTATIONS = new Set(["push", "put", "list_sort", "list_pop", "list_extend", "list_truncate",
    "byte_replace", "list_replace", "list_insert", "list_remove", "list_swap_remove", "list_split_off", "list_swap",
    "list_reverse", "list_dedup", "list_sort_unstable", "map_set", "map_clear", "map_take",
    "set_insert", "set_remove", "set_clear", "text_append", "text_clear", "text_push_codepoint"]);

class Runtime {
    constructor(program, input, wasm) {
        this.program = program;
        this.budget = WORK_LIMIT;
        this.space = SPACE_LIMIT;
        this.checkedScalarLists = new WeakSet();
        // Empty options and collections cannot reveal their elements at run time.
        // Track declared types for this run without keeping the values alive.
        this.typeHints = program.noEquality.size ? new WeakMap() : null;
        this.depth = 0;
        this.stdout = "";
        this.stderr = "";
        this.args = input.args.map(name => new PathValue(name));
        this.stdin = input.stdin;
        this.frame = null;
        this.wasm = wasm;
        this.replay = input.replay;
        this.record = input.record === true;
        if (!this.record && this.replay == null) this.saves = input.saves;
        this.sdk = standard(this);
    }
    tick(at, cost = 1) {
        this.budget -= cost;
        if (this.budget < 0) throw new Diagnostic(at, "execution limit reached. Check the loop or try a smaller input.");
    }
    allocate(at, cost) {
        this.space -= cost;
        if (this.space < 0) throw new Diagnostic(at, "playground allocation limit reached");
    }
    argumentType(value, index = 0) {
        return this.typeHints?.get(value)?.args[index];
    }
    emptyOption(at, payload) {
        if (!this.typeHints) return none;
        // A shared SDK sentinel cannot carry different types for two callers.
        this.allocate(at, 32);
        const value = new Variant("none");
        if (payload?.name) this.typeHints.set(value, {name: "option", args: [payload]});
        return value;
    }
    track(value, at) {
        if (typeof value === "string" || value instanceof Uint8Array) {
            if (value.length > MAX_TEXT) throw new Diagnostic(at, "text or byte buffer is too large for the playground");
            this.allocate(at, value.length);
        } else if (Array.isArray(value) || value instanceof OrderedMap || value instanceof OrderedSet) {
            const size = value instanceof OrderedSet ? value.items.length : value instanceof OrderedMap ? value.size : value.length;
            if (size > MAX_ITEMS) throw new Diagnostic(at, "collection is too large for the playground");
            this.allocate(at, size * 8);
        }
        return value;
    }
    write(text, at, error = false) {
        if (this.stdout.length + this.stderr.length + text.length > 65536) {
            throw new Diagnostic(at, "output limit reached (65,536 characters)");
        }
        if (error) this.stderr += text;
        else this.stdout += text;
    }
    textPart(value, at, format) {
        const type = kind(value);
        const real = type === "f32" || type === "f64";
        const integer = type === "int" || type === "i64";
        if (!(real || integer || type === "text" || type === "bool"))
            throw new Diagnostic(at, "interpolation requires text, a number or a boolean");
        const n = type === "i64" || type === "f64" ? value.value : value;
        let rendered;
        if (format?.precision !== undefined) {
            if (!real) throw new Diagnostic(format.at, "interpolation precision needs f32 or f64");
            // Use the SDK's decimal conversion for the same rounding at halfway
            // values, very large numbers, negative zero and subnormal values.
            if (Number.isFinite(n)) {
                const op = format.style ? "text.scientific" : "text.fixed";
                const result = this.sdk.get(op)([new Double(n), BigInt(format.precision)], format.at);
                if (result.tag !== "ok") throw new Diagnostic(format.at, result.items[0]);
                rendered = result.items[0];
                if (format.style === "E") rendered = rendered.replace("e", "E");
            } else rendered = floatText(n);
        } else if (format?.style) {
            if (!integer) throw new Diagnostic(format.at, "binary, octal and hexadecimal formats need int or i64");
            const base = format.style === "b" ? 2 : format.style === "o" ? 8 : 16;
            rendered = BigInt.asUintN(64, n).toString(base);
            if (format.style === "X") rendered = rendered.toUpperCase();
        } else rendered = real ? floatText(n) : String(n);
        if (!format?.width || rendered.length >= format.width * 2) return rendered;
        // Width counts Unicode scalars, not UTF-16 code units or screen cells.
        const spaces = format.width - [...rendered].length;
        if (spaces <= 0) return rendered;
        if (format.zero && (integer || real)) {
            const zeros = "0".repeat(spaces);
            return rendered.startsWith("-") ? "-" + zeros + rendered.slice(1) : zeros + rendered;
        }
        const align = format.align || (integer || real ? ">" : "<");
        const before = align === ">" ? spaces : align === "^" ? Math.floor(spaces / 2) : 0;
        return " ".repeat(before) + rendered + " ".repeat(spaces - before);
    }
    run() {
        let status = this.invoke("main", [], this.program.functions.get("main").at);
        if (this.game) return this.game.step();
        if (status instanceof Variant) {
            if (status.tag === "err") {
                this.write("Error: " + status.items[0] + "\n", this.program.functions.get("main").at, true);
                status = 1n;
            } else status = status.items[0];
        }
        return {status: status === null ? 0 : status > 255n ? 1 : Number(status),
                stdout: this.stdout, stderr: this.stderr, frame: this.frame?.export(),
                ...(this.frame && {still: true})};
    }
    helper(name) {
        const dot = name.indexOf(".");
        if (dot < 0 || this.sdk.has(name)) return;
        const prefix = name.slice(0, dot);
        if (!this.program.modules.has(prefix) || !Object.hasOwn(RUSTV_LIBRARIES, prefix)) return;
        const library = sdkLibrary(prefix);
        const local = name.slice(dot + 1);
        if (library.variants.has(local) || library.exports.has(local) &&
            (library.functions.has(local) || library.records.has(local))) {
            return {library, local};
        }
    }
    unavailable(name, at) {
        const dot = name.indexOf(".");
        const module = dot < 0 ? "" : name.slice(0, dot);
        const member = name.slice(dot + 1);
        const prefix = module ? (at?.word || module) + "." : "";
        const names = Object.hasOwn(RUSTV_CALLS, module) ? RUSTV_CALLS[module] : [];
        if (names.includes(member)) {
            return new Diagnostic(at, prefix + member + " is unavailable in the playground. Use the native SDK.");
        }
        // Keep suggestions within this namespace. For an alias, show the
        // spelling the author typed. Do not recommend a desktop-only call.
        const choices = names.filter(item => {
            const key = module ? module + "." + item : item;
            return this.sdk.has(key) || this.helper(key) ||
                (!module && (MUTATIONS.has(item) || ["sorted_by", "sorted_with"].includes(item))) ||
                (module === "lantern" && (item === "run" || item === "sketch"));
        });
        if (!module) choices.push(...this.program.functions.keys(), ...this.program.records.keys());
        return this.unknown("function", member, at, choices, prefix);
    }
    unknown(kind, member, at, choices, prefix = "") {
        let message = "unknown " + kind + " " + prefix + member;
        const data = utf8.encode([member, ...choices].join("\n"));
        if (data.length <= MAX_INPUT) {
            const ptr = this.wasm.source(data.length);
            new Uint8Array(this.wasm.memory.buffer, ptr, data.length).set(data);
            const size = this.wasm.suggest_name();
            if (size) {
                const best = decode.decode(new Uint8Array(this.wasm.memory.buffer, this.wasm.response(), size));
                message += "\n  = did you mean `" + prefix + best + "`?";
            }
        }
        return new Diagnostic(at, message);
    }
    field(record, name, at) {
        if (!(record instanceof RecordValue)) throw new Diagnostic(at, "unknown field " + name);
        if (record.name === TUPLE && !record.fields.has(name)) {
            throw new Diagnostic(at, "tuple has " + tupleSize(record.fields.size) + ", no field ." + name);
        }
        if (!record.fields.has(name)) throw this.unknown("field", name, at, record.fields.keys());
        return record.fields.get(name);
    }
    // Build fresh generic slots for each evaluation. Inferred placeholders
    // must never leak back into the reference or the caller's type variables.
    specialize(node, scope, expected) {
        const name = node.name, owner = name.split("::")[0];
        const fn = this.program.functions.get(name);
        const params = fn?.generics || this.program.dataGenerics.get(owner);
        const args = node.typeArgs.map((type, i) => {
            const bound = params?.[i]?.bound || [];
            if (!type) return typeVariable(bound);
            const actual = scope.resolve(type);
            return {...actual, bound: [...new Set([...bound, ...(actual.bound || [])])]};
        });
        const bindings = new Scope(undefined, params, args);
        let output;
        if (fn) {
            bindings.inferResult(fn.result, expected);
            output = bindings.resolve(fn.result);
        } else if (params) {
            output = {name: owner, args};
        } else {
            const option = name === "some" || name === "none";
            if (!args[0].name && expected?.args?.[0]) args[0] = expected.args[0];
            if (!option && args.length === 1) args.push({name: "text", args: []});
            output = {name: option ? "option" : "result", args};
        }
        return {bindings, output};
    }
    invoke(name, args, at, named, expected, specialization) {
        this.tick(at);
        // A call into bundled RustV code has its own declarations and imports.
        // Keep the same budget, WebAssembly handles and live input snapshot.
        // User-defined names cannot shadow helpers, or the other way around.
        const helper = this.helper(name);
        if (helper) {
            const saved = this.program;
            this.program = helper.library;
            try {
                return this.invoke(helper.local, args, at, named, expected, specialization);
            } finally {
                this.program = saved;
            }
        }
        const fn = this.program.functions.get(name);
        if (fn) {
            if (named || fn.params.length !== args.length) throw new Diagnostic(at, "wrong arguments for " + name);
            const scope = specialization?.bindings || new Scope(undefined, fn.generics);
            fn.params.forEach(({name: parameter, type: annotation, mutable}, i) => {
                const type = scope.resolve(annotation);
                if (type.name === "fn") {
                    if (typeof args[i] !== "function") throw new Diagnostic(at, "expected callback " + parameter);
                    const checked = (...values) => {
                        if (values.length !== type.args.length) throw new Diagnostic(at, "wrong arguments for " + parameter);
                        type.args.forEach((arg, n) => typeCheck(this, values[n], arg, at));
                        const value = args[i](...values);
                        typeCheck(this, value, type.result, at);
                        return value;
                    };
                    checked.resultType = type.result;
                    scope.bind(parameter, checked, false, type);
                } else {
                    typeCheck(this, args[i], type, at);
                    scope.bind(parameter, args[i], mutable, type);
                }
            });
            if (fn.generics.length && expected) scope.inferResult(fn.result, expected);
            if (++this.depth > 96) throw new Diagnostic(at, "call depth exceeds 96");
            const trace = this.program.prefix ? null : this.trace;
            trace?.stack.push(traceLabel(name).slice(0, 96));
            let value;
            try {
                if (this.program.prefix === "grid") value = gridTraversal(this, name, args, at);
                if (value === undefined) value = this.block(fn.body, scope, fn);
            } catch (signal) {
                if (!(signal instanceof ReturnValue)) throw signal;
                value = signal.value;
            } finally {
                if (trace) {
                    if (value !== undefined) trace.record(this, fn.at, scope, "returned", value);
                    trace.stack.pop();
                }
                this.depth--;
            }
            typeCheck(this, value, scope.resolve(fn.result), fn.at);
            return value;
        }
        if (this.program.variants.has(name) || this.program.records.has(name)) {
            const record = this.program.records.has(name);
            const variant = this.program.variants.get(name);
            const fields = record ? this.program.records.get(name) : variant.fields;
            const generics = this.program.dataGenerics.get(record ? name : name.split("::")[0]);
            const bindings = specialization?.bindings || (generics && new Scope(undefined, generics));
            if ((named ? named.size : args.length) !== fields.length || (variant && variant.named !== !!named)) {
                throw new Diagnostic(at, "wrong fields for " + name);
            }
            const entries = fields.map(({name: field, type}, i) => {
                if (named && !named.has(field)) throw new Diagnostic(at, "missing field " + field);
                const item = named ? named.get(field) : args[i];
                typeCheck(this, item, bindings ? bindings.resolve(type) : type, at);
                return [field, item];
            });
            const fullName = this.program.prefix ? this.program.prefix + "." + name : name;
            const value = record ? new RecordValue(fullName, entries) :
                new Variant(fullName, args, named ? entries : []);
            if (generics) value.schema = {generics, fields};
            return value;
        }
        if (name.includes(".") && !this.program.modules.has(name.split(".")[0])) {
            const module = name.split(".")[0];
            const statement = module === "lantern" ? "use lantern;" : "use std " + module + ";";
            throw new Diagnostic(at, "missing import for " + name + "\n  = add `" + statement + "` at the top of this file");
        }
        const operation = this.sdk.get(name);
        if (!operation && name === "lantern.Window") {
            throw new Diagnostic(at, "Window has private fields. Create a mutable window with lantern.window and assign its public fields");
        }
        if (!operation && name === "lantern.Input") {
            throw new Diagnostic(at, "Input has private fields. Use the input supplied by lantern.run or lantern.sketch");
        }
        if (!operation) throw this.unavailable(name, at);
        if (named) {
            // SDK records use fast positional constructors. Evaluate field
            // expressions in source order before arranging their values.
            if (!operation.fields || operation.fields.length !== named.size)
                throw new Diagnostic(at, "wrong fields for " + name);
            args = operation.fields.map(field => {
                if (!named.has(field)) throw new Diagnostic(at, "missing field " + field);
                return named.get(field);
            });
        }
        const result = operation(args, at, expected);
        return result === none ? this.emptyOption(at) : this.track(result, at);
    }
    // A skipped callback must never run to discover its output type. Use only
    // declared returns and direct constructors that need no evaluation.
    declaredResult(name, scope) {
        const local = scope.lookup(name);
        if (local?.type?.name === "fn") return local.type.result;
        if (this.program.records.has(name)) return {name, args: []};
        if (this.program.variants.has(name)) return {name: name.split("::")[0], args: []};
        const fn = this.program.functions.get(name);
        if (fn && !fn.generics.length) return fn.result;
    }
    callback(node, arity, scope) {
        const localCallback = node.kind === "variable" && scope.lookup(node.name);
        if (localCallback?.type?.name === "fn") {
            if (localCallback.type.args.length !== arity) throw new Diagnostic(node.at, "wrong callback arity");
            return localCallback.value;
        }
        if (node.kind === "callback") {
            if (node.params.length !== arity) throw new Diagnostic(node.at, "wrong inline callback arity");
            const callback = (...args) => {
                this.tick(node.at);
                if (++this.depth > 96) throw new Diagnostic(node.at, "call depth exceeds 96");
                const inner = new Scope(scope);
                inner.tryKind = undefined;
                const trace = this.program.prefix ? null : this.trace;
                trace?.stack.push("callback");
                let value;
                try {
                    node.params.forEach((pattern, i) => {
                        if (!bindPattern(this, inner, pattern, args[i]))
                            throw new Diagnostic(pattern.at, "callback argument does not match the parameter pattern");
                    });
                    if (!node.block) trace?.record(this, node.at, inner, "callback");
                    value = node.block ? this.block(node.body, inner, node) : this.evaluate(inner, node.body);
                } catch (signal) {
                    // Both return and ? unwind only the current invocation.
                    if (!(signal instanceof ReturnValue)) throw signal;
                    value = signal.value;
                } finally {
                    if (trace) {
                        if (value !== undefined) trace.record(this, node.at, inner, "returned", value);
                        trace.stack.pop();
                    }
                    this.depth--;
                }
                if (node.result) typeCheck(this, value, inner.resolve(node.result), node.at);
                return value;
            };
            if (this.typeHints) {
                if (node.result) callback.resultType = scope.resolve(node.result);
                else if (node.body.kind === "call") callback.resultType = this.declaredResult(node.body.name, scope);
            }
            return callback;
        }
        const name = node.kind === "variable" ? node.name :
            node.kind === "field" && node.base.kind === "variable"
                ? ((this.program.fileAliases.get(node.at.file || "main.rv") ?? this.program.aliases)
                    .get(node.base.name) || node.base.name) + "." + node.name : null;
        const helper = name && this.helper(name);
        const program = helper?.library || this.program;
        const local = helper?.local || name;
        const fn = program.functions.get(local);
        if (!fn && !this.sdk.has(name) && !program.records.has(local)) {
            throw new Diagnostic(node.at, "expected an available named function");
        }
        const count = fn?.params.length ?? this.sdk.get(name)?.arity ?? program.records.get(local)?.length;
        if (count !== undefined && count !== arity) {
            throw new Diagnostic(node.at, name + " must take " + arity + (arity === 1 ? " argument" : " arguments"));
        }
        const callback = (...args) => this.invoke(name, args, node.at);
        if (this.typeHints && !helper) callback.resultType = this.declaredResult(name, scope);
        return callback;
    }
    // Evaluate each subscript once, before the right side. Resolve the
    // resulting path afterwards since the right side can edit the same list.
    destination(scope, expr) {
        const parts = [];
        let root = expr;
        while (root?.kind === "field" || root?.kind === "index") {
            parts.push(root);
            root = root.base;
        }
        if (root?.kind === "slice") throw new Diagnostic(root.at, "cannot assign to a slice");
        if (root?.kind !== "variable") throw new Diagnostic(expr.at, "expected a mutable local");
        const local = scope.get(root.name, root.at);
        if (!local.mutable) throw new Diagnostic(root.at, "cannot modify immutable binding " + root.name);
        const fields = parts.reverse().map(part => part.kind === "field" ? part :
            requireType(this.evaluate(scope, part.start), "int", part.at));
        return {local, fields, at: expr.at};
    }
    place({local, fields, at}) {
        let value = local.value;
        const parents = [];
        for (const part of fields) {
            parents.push(value);
            if (typeof part === "bigint") {
                const bytes = value instanceof Uint8Array;
                if (!bytes) requireType(value, "list", at);
                if (part >= value.length) throw new Diagnostic(at, (bytes ? "byte" : "list") + " index out of bounds");
                value = indexOfSequence(value, part);
            } else {
                value = this.field(value, part.name, part.at);
            }
        }
        return {value, binding: fields.length === 0 ? local : null, set: next => {
            requireType(next, kind(value), at);
            for (let i = fields.length - 1; i >= 0; i--) {
                if (typeof fields[i] === "bigint") {
                    const parent = parents[i];
                    if (parent instanceof Uint8Array) {
                        if (next < 0n || next > 255n) throw new Diagnostic(at, "byte value outside 0..=255");
                        next = Number(next);
                    }
                    // Only a local's outer buffer may be unique. Inner
                    // lists, fields and byte values can have other owners.
                    const copy = i === 0 && local.uniqueList ? parent : this.track(parent.slice(), at);
                    if (copy === parent) this.checkedScalarLists.delete(copy);
                    copy[Number(fields[i])] = next;
                    next = copy;
                } else next = parents[i].with(fields[i].name, next);
            }
            if (local.type) typeCheck(this, next, local.type, at);
            local.uniqueList = typeof fields[0] === "bigint";
            local.value = next;
        }};
    }
    appendList(local, items, at) {
        // A read can hand out a snapshot to another local, a record, or
        // an active for loop. Copy on the first append after such a read.
        // Consecutive appends then own the array until the next read.
        const before = requireType(local.value, "list", at);
        if (before.length + items.length > MAX_ITEMS) {
            throw new Diagnostic(at, "collection is too large for the playground");
        }
        this.tick(at, items.length);
        for (const value of items) {
            if (local.type) typeCheck(this, value, local.type.args[0], at);
            else if (before.length) requireType(value, kind(before[0]), at);
        }
        if (!items.length) return null;
        this.allocate(at, 8 * (items.length + (local.uniqueList ? 0 : before.length)));
        const next = local.uniqueList ? before : before.slice();
        if (next === before) this.checkedScalarLists.delete(next);
        for (const value of items) next.push(value);
        local.value = next;
        local.uniqueList = true;
        return null;
    }
    mutate(scope, node) {
        const {args, name, at} = node;
        const destination = this.destination(scope, args[0]);
        const values = args.slice(1).map(x => this.evaluate(scope, x));
        const target = this.place(destination);
        const [key, value] = values;
        let next = target.value, result = null;
        if (name === "byte_replace") {
            requireType(next, "bytes", at);
            requireType(key, "int", at);
            requireType(value, "int", at);
            if (key >= next.length || value < 0n || value > 255n) return none;
            const prior = indexOfSequence(next, key);
            if (value !== prior) {
                const copy = target.binding?.uniqueList ? next : this.track(next.slice(), at);
                copy[Number(key)] = Number(value);
                target.set(copy);
                if (target.binding) target.binding.uniqueList = true;
            }
            return some(prior);
        }
        if (target.binding && (name === "push" || name === "list_extend")) {
            return this.appendList(target.binding, name === "push" ? [key] : requireType(key, "list", at), at);
        }
        if (name === "text_push_codepoint") {
            requireType(next, "text", at);
            const ch = unicodeScalar(requireType(key, "int", at));
            if (ch === null) return false;
            next += ch;
            result = true;
        } else if (name === "text_append" || name === "text_clear") {
            requireType(next, "text", at);
            next = name === "text_append" ? next + requireType(key, "text", at) : "";
        } else if (name === "map_clear") {
            requireType(next, "map", at);
            next = new OrderedMap();
        } else if (name === "put" || name === "map_take" || name === "map_set") {
            const {index, found} = requireType(next, "map", at).locate(this, key, at);
            if (name === "map_take" && !found) return this.emptyOption(at, this.argumentType(next, 1));
            if (name !== "put") result = found ? some(next.entries[index][1]) : none;
            const entries = next.entries.slice();
            if (name === "map_take") entries.splice(index, 1);
            else if (found) entries[index] = [entries[index][0], value];
            else entries.splice(index, 0, [key, value]);
            next = new OrderedMap(entries);
        } else if (name.startsWith("set_")) {
            requireType(next, "set", at);
            if (name === "set_clear") next = new OrderedSet();
            else {
                checkOrdered(this, key, at);
                const {index, found} = next.locate(this, key, at);
                const insert = name === "set_insert";
                if (insert === found) return false;
                next = new OrderedSet(next.items.slice());
                if (insert) next.items.splice(index, 0, key);
                else next.items.splice(index, 1);
                result = true;
            }
        } else {
            next = requireType(next, "list", at).slice();
            const index = (n, allowEnd = false) => {
                if (requireType(n, "int", at) >= next.length + Number(allowEnd)) {
                    throw new Diagnostic(at, "list index out of bounds");
                }
                return Number(n);
            };
            switch (name) {
                case "push":
                    if (next.length) requireType(key, kind(next[0]), at);
                    next.push(key);
                    break;
                case "list_insert":
                    if (next.length) requireType(value, kind(next[0]), at);
                    next.splice(index(key, true), 0, value);
                    break;
                case "list_remove": result = next.splice(index(key), 1)[0]; break;
                case "list_swap_remove": {
                    const i = index(key);
                    result = next[i];
                    const last = next.pop();
                    if (i < next.length) next[i] = last;
                    break;
                }
                case "list_swap": {
                    const i = index(key), j = index(value);
                    [next[i], next[j]] = [next[j], next[i]];
                    break;
                }
                case "list_split_off": result = this.track(next.splice(index(key, true)), at); break;
                case "list_reverse": next.reverse(); break;
                case "list_dedup":
                    next = next.filter((v, i) => !i || !equal(this, next[i - 1], v, at));
                    break;
                case "list_sort": case "list_sort_unstable":
                    checkOrdered(this, next, at);
                    next.sort((a, b) => compare(this, a, b, at));
                    break;
                case "list_pop": result = opt(next.pop()); break;
                case "list_extend": next = next.concat(requireType(key, "list", at)); break;
                case "list_truncate":
                    if (requireType(key, "int", at) < next.length) next.length = Number(key);
                    break;
                case "list_replace":
                    requireType(key, "int", at);
                    result = opt(next[Number(key)]);
                    if (key < next.length) next[Number(key)] = requireType(value, kind(next[Number(key)]), at);
                    break;
            }
        }
        target.set(this.track(next, at));
        if (result !== none) return result;
        const index = target.value instanceof OrderedMap ? 1 : 0;
        return this.emptyOption(at, this.argumentType(target.value, index));
    }
    orderedLiteral(scope, node, expected) {
        const map = node.name === "map";
        const type = scope.resolve(node.type, expected) || (expected?.name === node.name && expected);
        const args = type?.args || Array.from({length: map ? 2 : 1}, () => typeVariable());
        checkOrderedType(args[0], node.at);
        const result = map ? new OrderedMap() : new OrderedSet();
        const entries = map ? result.entries : result.items;
        const insert = (at, key, value) => {
            typeCheck(this, key, args[0], at);
            if (map) typeCheck(this, value, args[1], at);
            else checkOrdered(this, key, at);
            const {index, found} = result.locate(this, key, at);
            if (found) {
                if (map) entries[index][1] = value;
                return;
            }
            if (entries.length === MAX_ITEMS) throw new Diagnostic(at, "collection is too large for the playground");
            // Charge for the shift in the browser's sorted array as well as
            // the search. A reverse-sorted input must still respect the budget.
            this.tick(at, 1 + Math.floor((entries.length - index) / 32));
            this.allocate(at, map ? 24 : 8);
            entries.splice(index, 0, map ? [key, value] : key);
        };
        if (node.loop) {
            const itemType = map ? {name: TUPLE, args} : args[0];
            this.forLoop(scope, node.loop, item => {
                if (!map) return insert(node.at, item);
                if (kind(item) !== TUPLE || item.fields.size !== 2) {
                    throw new Diagnostic(node.at, "a map comprehension needs a (key, value) pair");
                }
                insert(node.at, item.fields.get("0"), item.fields.get("1"));
            }, itemType);
        } else {
            for (const {at, spread, key, value} of node.items) {
                if (spread) {
                    const source = requireType(this.evaluate(scope, spread, false, type), node.name, at);
                    if (map) for (const [k, v] of source) insert(at, k, v);
                    else for (const k of source.items) insert(at, k);
                } else {
                    const k = this.evaluate(scope, key, false, args[0]);
                    insert(at, k, map ? this.evaluate(scope, value, false, args[1]) : undefined);
                }
            }
        }
        if (this.typeHints && args.some(arg => arg.name)) this.typeHints.set(result, {name: node.name, args});
        return result;
    }
    evaluate(scope, node, returning = false, expected) {
        const {kind: op, at} = node;
        this.tick(at);
        const read = expr => this.evaluate(scope, expr);
        switch (op) {
            case "literal": return node.value;
            case "tuple": return tupleValue(node.values.map((item, i) =>
                this.evaluate(scope, item, false, expected?.name === TUPLE ? expected.args[i] : undefined)));
            case "interpolation": {
                let text = "";
                for (const part of node.parts) {
                    text += this.textPart(read(part), part.at, part.format);
                    if (text.length > MAX_TEXT) throw new Diagnostic(at, "interpolated text is too large for the playground");
                }
                return this.track(text, at);
            }
            case "variable": {
                const local = scope.get(node.name, at);
                if (local.uniqueList) local.uniqueList = false;
                return local.value;
            }
            case "ordered": return this.orderedLiteral(scope, node, expected);
            case "typedList": {
                const type = scope.resolve(node.type, expected);
                const list = this.evaluate(scope, node.expr, false, type);
                typeCheck(this, list, type, at);
                return list;
            }
            case "repeat": {
                const item = this.evaluate(scope, node.value, false, expected?.name === "list" ? expected.args[0] : undefined);
                const count = requireType(read(node.count), "int", at);
                if (count > MAX_ITEMS) throw new Diagnostic(at, "collection is too large for the playground");
                this.tick(at, Number(count));
                return this.track(Array(Number(count)).fill(item), at);
            }
            case "empty": {
                const type = scope.resolve(node.type);
                if (type.name !== "list") checkOrderedType(type.args[0], at);
                const value = type.name === "list" ? [] : type.name === "set" ? new OrderedSet() : new OrderedMap();
                // Inline constructors can reach an operation without a let
                // binding. Preserve their element types even on an empty input.
                if (this.typeHints && type.args.some(arg => arg.name)) this.typeHints.set(value, type);
                return value;
            }
            case "list": {
                const hint = expected?.name === "list" ? expected.args[0] : undefined;
                const values = node.values.map(item => this.evaluate(scope, item, false, hint));
                for (const value of values) requireType(value, kind(values[0]), at);
                return this.track(values, at);
            }
            case "comprehension": {
                const type = expected?.name === "list" ? expected : {args: [typeVariable()]};
                const list = {value: [], uniqueList: true, type};
                this.forLoop(scope, node, item => this.appendList(list, [item], node.at), type.args[0]);
                return list.value;
            }
            case "spreadList": {
                // Use the same type and size checks as push and list_extend.
                const type = expected?.name === "list" ? expected : {name: "list", args: [typeVariable()]};
                const list = {value: [], uniqueList: true, type};
                for (const part of node.values) {
                    const items = part.kind === "spread" ?
                        requireType(this.evaluate(scope, part.value, false, type), "list", part.at) :
                        [this.evaluate(scope, part, false, type.args[0])];
                    this.appendList(list, items, part.at);
                }
                return list.value;
            }
            case "field": return this.field(read(node.base), node.name, at);
            case "index": {
                const seq = read(node.base), index = requireType(read(node.start), "int", at);
                if (!(seq instanceof Uint8Array || Array.isArray(seq))) throw new Diagnostic(at, "index requires a list or bytes");
                const value = indexOfSequence(seq, index);
                if (value === undefined) throw new Diagnostic(at, "index out of bounds");
                return value;
            }
            case "slice": {
                const seq = read(node.base);
                if (!["text", "bytes", "list"].includes(kind(seq))) throw new Diagnostic(at, "cannot slice " + kind(seq));
                const start = node.start ? requireType(read(node.start), "int", at) : 0n;
                const end = node.end ? requireType(read(node.end), "int", at) : null;
                const value = sliceOf(seq, start, end, node.inclusive);
                if (value === undefined) throw new Diagnostic(at, "slice out of bounds or off a UTF-8 boundary");
                return this.track(value, at);
            }
            case "call": {
                const local = scope.lookup(node.name);
                if (local?.type?.name === "fn") return local.value(...node.args.map(read));
                if (MUTATIONS.has(node.name)) return this.mutate(scope, node);
                if (node.name === "lantern.run" || node.name === "lantern.sketch") {
                    if (returning) return startGame(this, node, read, scope);
                    const call = node.name === "lantern.run" ? "lantern.run(settings, state, update)" :
                        "lantern.sketch(title, width, height, draw)";
                    throw new Diagnostic(at, "in the playground, use return " + call + "; or make it the last expression in main");
                }
                const operation = this.sdk.get(node.name);
                if (operation?.callbackArity !== undefined) {
                    const offset = operation.arity - 1;
                    if (node.args.length !== operation.arity) throw new Diagnostic(at, "wrong arguments for " + node.name);
                    const args = node.args.slice(0, offset).map(read);
                    args.push(this.callback(node.args[offset], operation.callbackArity, scope));
                    return this.invoke(node.name, args, at);
                }
                if (node.name === "sorted_with") {
                    let items = requireType(read(node.args[0]), "list", at);
                    const before = this.callback(node.args[1], 2, scope);
                    // Preserve the callback order of the native merge sort.
                    for (let width = 1; width < items.length; width *= 2) {
                        const merged = [];
                        for (let base = 0; base < items.length; base += width * 2) {
                            const mid = Math.min(base + width, items.length);
                            const end = Math.min(mid + width, items.length);
                            let i = base, j = mid;
                            while (i < mid || j < end) {
                                const first = i >= mid || (j < end && requireType(
                                    before(items[j], items[i]), "bool", at));
                                merged.push(first ? items[j++] : items[i++]);
                            }
                        }
                        items = this.track(merged, at);
                    }
                    return items;
                }
                if (node.name === "sorted_by") {
                    const list = requireType(read(node.args[0]), "list", at);
                    const key = this.callback(node.args[1], 1, scope);
                    const limit = node.args[2] ? Number(requireType(read(node.args[2]), "int", at)) : list.length;
                    const items = list.map(item => ({item, key: key(item)}));
                    for (const entry of items) checkOrdered(this, entry.key, at);
                    items.sort((a, b) => compare(this, a.key, b.key, at));
                    return this.track(items.slice(0, limit).map(x => x.item), at);
                }
                const specialized = node.typeArgs && this.specialize(node, scope, expected);
                const helper = this.helper(node.name);
                const fn = helper ? helper.library.functions.get(helper.local) : this.program.functions.get(node.name);
                const fields = this.program.records.get(node.name) || this.program.variants.get(node.name)?.fields;
                // A nested collection can consume the type of a parameter
                // before invoke sees its value. Resolve T in the callee's
                // scope, including calls into bundled RustV modules.
                let bindings = specialized?.bindings;
                if (!bindings && fn?.generics.length) {
                    bindings = new Scope(undefined, fn.generics);
                    bindings.inferResult(fn.result, expected);
                } else if (!bindings && fields) {
                    const owner = node.name.split("::")[0], params = this.program.dataGenerics.get(owner);
                    if (params?.length) bindings = new Scope(undefined, params, expected?.name === owner ? expected.args : undefined);
                }
                const hint = type => bindings ? bindings.resolve(type) : type;
                const named = node.named && new Map(node.named.fields.map(({name, value}) => {
                    const type = fields?.find(field => field.name === name)?.type;
                    return [name, this.evaluate(scope, value, false, hint(type))];
                }));
                if (node.named?.rest) {
                    const name = this.program.prefix && this.program.records.has(node.name)
                        ? this.program.prefix + "." + node.name : node.name;
                    const base = requireType(read(node.named.rest), name, at);
                    if (!(base instanceof RecordValue)) throw new Diagnostic(at, "expected a record base");
                    for (const field of node.named.fields) this.field(base, field.name, field.at);
                    for (const [field, value] of base.fields) {
                        if (!named.has(field)) named.set(field, value);
                    }
                }
                const params = fn?.params;
                const values = node.args.map((arg, index) => {
                    const i = node.order?.[index] ?? index;
                    const type = params?.[i]?.type;
                    if (type?.name !== "fn") {
                        const field = fields?.[i]?.type;
                        const context = specialized?.output || expected;
                        const inner = (node.name === "ok" || node.name === "some") ? context?.args[0] :
                            node.name === "err" ? context?.args[1] : undefined;
                        return this.evaluate(scope, arg, false, hint(type || field) || inner);
                    }
                    const callback = this.callback(arg, type.args.length, scope);
                    if (!helper) return callback;
                    // The caller's imports, records and functions are visible
                    // when an SDK routine invokes the supplied function.
                    const caller = this.program;
                    return (...values) => {
                        const library = this.program;
                        this.program = caller;
                        try { return callback(...values); }
                        finally { this.program = library; }
                    };
                });
                // All effects occur in source order. Only the evaluated
                // values move to the function's parameter positions.
                const args = node.order ? new Array(values.length) : values;
                if (node.order) values.forEach((value, i) => { args[node.order[i] ?? i] = value; });
                const result = this.invoke(node.name, args, at, named, specialized?.output || expected,
                    specialized || (bindings && {bindings}));
                if (specialized) typeCheck(this, result, specialized.output, at);
                return result;
            }
            case "unary": {
                const value = read(node.expr);
                if (node.op === "!") return !requireType(value, "bool", at);
                if (value instanceof Signed) return new Signed(node.op === "~" ? ~value.value : -value.value, at);
                if (node.op === "~") return MAX_INT ^ requireType(value, "int", at);
                if (value instanceof Double) return new Double(-value.value);
                return -requireType(value, "f32", at);
            }
            case "presence":
                return (requireType(read(node.expr), "option", at).tag === "some") === node.present;
            case "binary": {
                const left = read(node.left);
                if (node.op === "&&" && !requireType(left, "bool", at)) return false;
                if (node.op === "||" && requireType(left, "bool", at)) return true;
                return binary(this, left, node.op, read(node.right), at);
            }
            case "choose": {
                const inner = this.test(scope, node.condition);
                return inner ? this.evaluate(inner, node.yes, returning, expected) :
                    node.no ? this.evaluate(scope, node.no, returning, expected) : null;
            }
            case "block": return this.block(node.body, new Scope(scope), null, returning, expected);
            case "match": return this.match(scope, node, returning, expected);
            case "loop": {
                for (;;) {
                    this.tick(at);
                    const inner = new Scope(scope);
                    inner.breakType = expected;
                    try {
                        if (this.block(node.body, inner) !== null) {
                            throw new Diagnostic(at, "use break to supply a loop value");
                        }
                    } catch (signal) {
                        if (signal instanceof BreakValue) return signal.value;
                        if (signal !== CONTINUE) throw signal;
                    }
                }
            }
            case "tryBlock": {
                const inner = new Scope(scope);
                inner.tryKind = node.wrapper;
                const hint = expected?.name === node.wrapper ? expected.args[0] : undefined;
                try {
                    const output = this.block(node.body, inner, null, false, hint);
                    return node.wrapper === "option" ? some(output) : ok(output);
                } catch (signal) {
                    if (signal instanceof Propagated) return signal.value;
                    throw signal;
                }
            }
            case "try": {
                const value = this.evaluate(scope, node.expr, false,
                    expected && {name: scope.tryKind || "result", args: [expected]});
                if (!["result", "option"].includes(kind(value))) throw new Diagnostic(at, "? expects an option or result");
                if (scope.tryKind && kind(value) !== scope.tryKind) {
                    throw new Diagnostic(at, scope.tryKind === "option"
                        ? "try option needs an option before ?, found a result"
                        : "try result needs a result before ?, found an option");
                }
                if (value.tag === "err") throw new Propagated(err(value.items[0]));
                if (value.tag === "none") throw new Propagated(this.emptyOption(at));
                return value.items[0];
            }
            default: throw new Diagnostic(at, "unsupported expression");
        }
    }
    match(scope, node, returning, expected) {
        const value = this.evaluate(scope, node.expr);
        for (const {alternatives, guard, body} of node.arms) {
            for (const pattern of alternatives) {
                const inner = new Scope(scope);
                if (!bindPattern(this, inner, pattern, value)) continue;
                if (guard && !requireType(this.evaluate(inner, guard), "bool", guard.at)) continue;
                return this.evaluate(inner, body, returning, expected);
            }
        }
        throw new Diagnostic(node.at, "no match arm for " + kind(value));
    }
    test(scope, tests) {
        const inner = new Scope(scope);
        for (const {pattern, expr, type} of tests) {
            const hint = inner.resolve(type);
            const value = this.evaluate(inner, expr, false, hint);
            if (hint) typeCheck(this, value, hint, expr.at);
            if (!(pattern ? bindPattern(this, inner, pattern, value) : requireType(value, "bool", expr.at))) return null;
        }
        return inner;
    }
    *entries(scope, node) {
        const expr = node.expr;
        const view = !node.end && expr.kind === "call" && !this.program.functions.has(expr.name)
            && LOOP_VIEWS.get(expr.name);
        const value = this.evaluate(scope, view ? {...expr, name: view} : expr);
        if (node.end) {
            if (value instanceof Signed) {
                const end = requireType(this.evaluate(scope, node.end), "i64", node.at).value;
                for (let i = value.value; node.inclusive ? i <= end : i < end; i++) yield [null, new Signed(i, node.at)];
                return;
            }
            requireType(value, "int", node.at);
            const end = requireType(this.evaluate(scope, node.end), "int", node.at);
            for (let i = value; node.inclusive ? i <= end : i < end; i++) yield [null, i];
        } else if (value instanceof SegmentView) {
            let index = 0n;
            for (const item of value) yield [index++, this.track(item, node.at)];
        } else if (value instanceof OrderedMap) {
            if (!node.second) throw new Diagnostic(node.at, "map iteration takes two bindings");
            yield* value;
        } else if (value instanceof OrderedSet || value instanceof MapView) {
            let index = 0n;
            if (value instanceof OrderedSet) {
                for (const item of value.items) yield [index++, item];
            } else {
                for (const [key, item] of value.table) yield [index++, value.keys ? key : item];
            }
        } else {
            if (!["list", "bytes", "text"].includes(kind(value))) throw new Diagnostic(node.at, "expected a sequence");
            let offset = 0n;
            for (const item of value) {
                yield [offset, value instanceof Uint8Array ? BigInt(item) : item];
                offset += typeof value === "string" ? BigInt(utf8.encode(item).length) : 1n;
            }
        }
    }
    forLoop(scope, node, emit, expected) {
        for (const [key, value] of this.entries(scope, node)) {
            const inner = new Scope(scope);
            if (!bindPattern(this, inner, node.first, node.second ? key : value) ||
                (node.second && !bindPattern(this, inner, node.second, value))) {
                if (node.filter) continue;
                throw new Diagnostic(node.at, "for pattern did not match the loop item");
            }
            if (!this.iterate(node, inner, emit, expected)) break;
        }
    }
    iterate(node, inner, emit, expected) {
        this.tick(node.at);
        try {
            if (node.guard) {
                inner = this.test(inner, node.guard);
                if (!inner) return true;
            }
            const value = this.block(node.body, inner, null, false, expected);
            if (emit) emit(value);
        } catch (signal) {
            if (signal === BREAK) return false;
            if (signal !== CONTINUE) throw signal;
        }
        return true;
    }
    block(body, scope, callable = null, returning = callable !== null, expected) {
        if (callable) scope.returnType = scope.resolve(callable.result);
        const read = expr => this.evaluate(scope, expr);
        for (const node of body) {
            this.tick(node.at);
            this.trace?.record(this, node.at, scope, node.kind);
            switch (node.kind) {
                case "let": {
                    const hint = scope.resolve(node.type);
                    const value = this.evaluate(scope, node.expr, false, hint);
                    if (node.pattern) {
                        if (hint) typeCheck(this, value, hint, node.at);
                        if (!bindPattern(this, scope, node.pattern, value, node.mutable)) {
                            if (!node.other) throw new Diagnostic(node.at, "record pattern did not match");
                            this.block(node.other, new Scope(scope));
                            throw new Diagnostic(node.at, "let-else must exit on failure");
                        }
                    } else {
                        const type = hint || (["empty", "ordered", "typedList"].includes(node.expr.kind) && scope.resolve(node.expr.type))
                            || (node.mutable && node.expr.typeArgs && this.specialize(node.expr, scope).output)
                            || (node.mutable && (value?.schema || value?.name === TUPLE) ? typeVariable() : undefined);
                        if (type) typeCheck(this, value, type, node.at);
                        scope.bind(node.name, value, node.mutable, type);
                    }
                    break;
                }
                case "tail":
                case "return": {
                    // The host continues a game after main returns. Propagate
                    // that position through if and match, never to operands.
                    const value = node.expr ? this.evaluate(scope, node.expr, returning || node.kind === "return",
                        callable || node.kind === "return" ? scope.returnType : expected) : null;
                    // Only nested blocks must unwind across other statements.
                    if (node.kind === "tail" || callable) return value;
                    throw new ReturnValue(value);
                }
                case "break":
                    if (!node.expr) throw BREAK;
                    throw new BreakValue(this.evaluate(scope, node.expr, false, scope.breakType));
                case "continue": throw CONTINUE;
                case "evaluate": {
                    const value = read(node.expr);
                    if (node.discard && callable?.result && node === body.at(-1) && value !== null &&
                        scope.resolve(callable.result).name === kind(value)) {
                        throw new Diagnostic(node.discard, "remove this semicolon to return the value");
                    }
                    break;
                }
                case "assign": {
                    const destination = this.destination(scope, node.expr);
                    const value = read(node.value);
                    const place = this.place(destination);
                    place.set(node.op === "=" ? value : binary(this, place.value, node.op[0], value, node.at, node.op));
                    break;
                }
                case "while": {
                    let inner;
                    while ((inner = this.test(scope, node.condition))) if (!this.iterate(node, inner)) break;
                    break;
                }
                case "for": this.forLoop(scope, node); break;
                default: throw new Diagnostic(node.at, "unsupported statement");
            }
        }
        return null;
    }
}
