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
