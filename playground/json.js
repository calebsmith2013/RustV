// Preserve field order and 64-bit integers when formatting typed records.
// BigInt values must never pass through the browser's JSON number parser.
function recordJson(vm, root, pretty, invoke, at, asValue = false) {
    const parts = [];
    const invalidKey = Symbol();
    let length = 0;
    function put(text) {
        length += text.length;
        checkText(length, at);
        parts.push(text);
    }
    function indent(level) {
        if (pretty) put("\n" + "  ".repeat(level));
    }
    function sdk(op, value) {
        const response = invoke(op, [value], at);
        if ("Err" in response) throw new Diagnostic(at, response.Err);
        return response.Ok;
    }
    function object(entries, depth) {
        put("{");
        let count = 0;
        for (const [key, item] of entries) {
            if (count++) put(",");
            indent(depth + 1);
            let name = key;
            while (name instanceof Variant && name.tag === "some") name = name.items[0];
            if (name instanceof PathValue) name = name.name;
            if (!["text", "int", "i64", "bool"].includes(kind(name))) throw invalidKey;
            put(JSON.stringify(String(name)));
            put(pretty ? ": " : ":");
            write(item, depth + 1);
        }
        if (count) indent(depth);
        put("}");
    }
    function write(value, depth) {
        vm.tick(at);
        if (depth > 96) throw new Diagnostic(at, "JSON nesting exceeds 96 levels");
        if (value === null) return put("null");
        if (typeof value === "bigint" || typeof value === "boolean" || value instanceof Signed) return put(String(value));
        if (typeof value === "string") return put(JSON.stringify(value));
        if (value instanceof PathValue) return put(JSON.stringify(value.name));
        if (value instanceof OrderedSet) value = value.items;
        if (value instanceof Double || typeof value === "number") {
            const n = value instanceof Double ? value.value : value;
            const s = Object.is(n, -0) ? "-0" : String(n);
            // serde_json::Value promotes an f32 to f64. Direct record
            // serialization instead uses the shortest round-tripping f32.
            return put(sdk(asValue || value instanceof Double ? "json.f64" : "json.f32", s));
        }
        if (value instanceof Uint8Array || Array.isArray(value)) {
            put("[");
            for (let i = 0; i < value.length; i++) {
                if (i) put(",");
                indent(depth + 1);
                write(value instanceof Uint8Array ? BigInt(value[i]) : value[i], depth + 1);
            }
            if (value.length) indent(depth);
            return put("]");
        }
        if (value instanceof OrderedMap) return object(value, depth);
        if (value instanceof Variant) {
            if (value.tag === "none") return put("null");
            if (value.tag === "some") return write(value.items[0], depth + 1);
            if (value.tag === "ok" || value.tag === "err") {
                return object([[value.tag === "ok" ? "Ok" : "Err", value.items[0]]], depth);
            }
        }
        if (value instanceof RecordValue && value.name === TUPLE) return write([...value.fields.values()], depth);
        if (value instanceof RecordValue && vm.program.jsonRecords.has(value.name)) {
            const sparse = vm.program.jsonRecords.get(value.name);
            const fields = vm.program.records.get(value.name);
            const entries = [];
            for (const {name, type} of fields) {
                const item = value.fields.get(name);
                if (sparse && type.name === "option" && item.tag === "none") continue;
                entries.push([name, item]);
            }
            return object(entries, depth);
        }
        if (value instanceof SdkValue && value.type === "json.Value") {
            const result = sdk(pretty ? "json.encode_pretty" : "json.encode", value);
            return put(pretty ? result.replaceAll("\n", "\n" + "  ".repeat(depth)) : result);
        }
        throw new Diagnostic(at, "use a json struct or a serializable value");
    }
    try {
        write(root, 0);
    } catch (problem) {
        if (problem === invalidKey) return err("key must be a string");
        throw problem;
    }
    vm.allocate(at, length);
    return ok(parts.join(""));
}

// Serde validates the text in the frontend. The wire format distinguishes a
// JSON number from a quoted string, and keeps repeated fields until we know
// whether the requested RustV type is a map, a record or a dynamic value.
function decodeJson(vm, root, target, invoke, at) {
    class InvalidJson extends Error {}
    function fail(path, message) { throw new InvalidJson(path + ": " + message); }
    function dynamic(item) {
        if (Array.isArray(item)) return "[" + item.map(dynamic).join(",") + "]";
        if (item?.fields) return "{" + item.fields.map(([key, child]) =>
            JSON.stringify(key) + ":" + dynamic(child)).join(",") + "}";
        if (item?.integer !== undefined) return item.integer;
        if (item?.real !== undefined) {
            const number = Object.is(item.real, -0) ? "-0" : String(item.real);
            return /[.e]/.test(number) ? number : number + ".0";
        }
        return JSON.stringify(item);
    }
    function read(item, type, path, depth, key = false) {
        vm.tick(at);
        if (depth > 96) fail(path, "JSON nesting exceeds 96 levels");
        if (!type?.name) throw new Diagnostic(at, "expected a concrete JSON destination type");
        const {name, args} = type;
        const child = (value, annotation, suffix, asKey) =>
            read(value, annotation, path + suffix, depth + 1, asKey);
        const invalid = () => fail(path, "expected " + traceLabel(name));
        if (name === "option") return item === null ? vm.emptyOption(at, args[0]) :
            some(child(item, args[0], "", key));
        if (name === "unit") return item === null ? null : invalid();
        if (name === TUPLE) {
            if (!Array.isArray(item) || item.length !== args.length) fail(path, "expected a tuple with " + tupleSize(args.length));
            return tupleValue(args.map((field, i) => child(item[i], field, "[" + i + "]")));
        }
        if (name === "json.Value") {
            const value = invoke("json.parse", [dynamic(item)], at);
            if ("Err" in value) fail(path, value.Err);
            return new SdkValue(name, value.Ok);
        }
        if (name === "text" || name === "path") {
            if (typeof item !== "string") invalid();
            return name === "text" ? item : new PathValue(item);
        }
        if (name === "bool") {
            if (key && (item === "true" || item === "false")) return item === "true";
            return typeof item === "boolean" ? item : invalid();
        }
        if (name === "int" || name === "i64") {
            const digits = key ? item : item?.integer;
            if (typeof digits !== "string" || digits.length > 20 || !/^-?(0|[1-9]\d*)$/.test(digits)) invalid();
            const n = BigInt(digits);
            if (name === "int") return n >= 0n && n <= MAX_INT ? n : invalid();
            return n >= MIN_I64 && n <= MAX_I64 ? new Signed(n, at) : invalid();
        }
        if (name === "f32" || name === "f64") {
            const n = item?.integer ?? item?.real;
            if (n === undefined) invalid();
            return name === "f32" ? Math.fround(Number(n)) : new Double(Number(n));
        }
        if (name === "list" || name === "set" || name === "bytes") {
            if (!Array.isArray(item)) invalid();
            vm.track(item, at);
            if (name === "bytes") return Uint8Array.from(item, (v, i) => {
                if (v?.integer === undefined || Number(v.integer) < 0 || Number(v.integer) > 255)
                    fail(path + "[" + i + "]", "expected a byte");
                return Number(v.integer);
            });
            const values = item.map((v, i) => child(v, args[0], "[" + i + "]"));
            if (name === "list") return values;
            checkOrderedType(args[0], at);
            const order = (a, b) => compare(vm, a, b, at);
            values.sort(order);
            return new OrderedSet(values.filter((v, i) => !i || order(values[i - 1], v)));
        }
        if (name === "map") {
            const sequence = Array.isArray(item);
            const pairs = sequence ? item : item?.fields;
            if (!pairs) invalid();
            checkOrderedType(args[0], at);
            vm.track(pairs, at);
            const entries = pairs.map((pair, i) => {
                if (!Array.isArray(pair) || pair.length !== 2) fail(path + "[" + i + "]", "expected a key/value pair");
                return [child(pair[0], args[0], "[" + i + "].key", !sequence),
                        child(pair[1], args[1], "[" + i + "].value")];
            });
            const order = (a, b) => compare(vm, a[0], b[0], at);
            entries.sort(order);
            return new OrderedMap(entries.filter((v, i) => {
                if (i + 1 === entries.length || order(v, entries[i + 1])) return true;
                if (sequence) fail(path, "duplicate key in map entry sequence");
                return false;
            }));
        }
        if (name === "result") {
            if (item?.fields?.length !== 1) invalid();
            const [[tag, data]] = item.fields;
            if (tag === "Ok") return ok(child(data, args[0], ".Ok"));
            if (tag === "Err") return err(child(data, args[1] || {name: "text", args: []}, ".Err"));
            invalid();
        }
        if (!vm.program.jsonRecords.has(name))
            throw new Diagnostic(at, "declare " + traceLabel(name) + " with json struct to decode it");
        const fields = vm.program.records.get(name);
        const generics = vm.program.dataGenerics.get(name);
        const scope = generics && new Scope(undefined, generics, args);
        const values = new Map();
        const tuple = Array.isArray(item);
        if (tuple) {
            if (item.length !== fields.length) invalid();
            fields.forEach(({name}, i) => values.set(name, item[i]));
        } else {
            if (!item?.fields) invalid();
            const known = new Set(fields.map(field => field.name));
            for (const [name, value] of item.fields) {
                if (!known.has(name)) continue;
                if (values.has(name)) fail(path + "." + name, "duplicate field");
                values.set(name, value);
            }
        }
        vm.allocate(at, 32 * fields.length);
        const record = new RecordValue(name, fields.map(({name, type}) => {
            const field = scope ? scope.resolve(type) : type;
            if (!values.has(name) && field.name !== "option") fail(path + "." + name, "missing field");
            return [name, child(values.get(name) ?? null, field, "." + name)];
        }));
        if (generics) record.schema = {generics, fields};
        return record;
    }
    try {
        return ok(read(root, target, "$", 0));
    } catch (problem) {
        if (problem instanceof InvalidJson) return err(problem.message);
        throw problem;
    }
}
