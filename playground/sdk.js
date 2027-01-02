// SDK values live in the current program's WebAssembly instance. Handles
// have a runtime type and no user-accessible fields or callable properties.
class SdkValue {
    constructor(type, id) { this.type = type; this.id = id; }
}

class Sprite {
    constructor(width, height, rgba) {
        this.width = width;
        this.height = height;
        this.rgba = rgba;
        // Sprites are immutable. A background needs this check only once.
        this.opaque = true;
        for (let i = 3; i < rgba.length; i += 4) {
            if (rgba[i] !== 255) { this.opaque = false; break; }
        }
    }
}

const octets = Array.from({length: 256}, (_, i) => i.toString(16).padStart(2, "0"));
function toHex(input) {
    let output = "";
    for (const byte of input) output += octets[byte];
    return output;
}

function fromHex(input) {
    const data = new Uint8Array(input.length / 2);
    for (let i = 0; i < data.length; i++) data[i] = parseInt(input.slice(2 * i, 2 * i + 2), 16);
    return data;
}

function sdkBindings(vm, def) {
    const dateFields = ["year", "month", "day", "hour", "minute", "second", "nanosecond", "utc_offset"];
    const signedField = name => name === "year" || name === "utc_offset";
    function argument(value, at, nested = false) {
        if (value instanceof SdkValue) return value.id;
        if (value instanceof Signed) return value.value.toString();
        if (value instanceof Double) return Object.is(value.value, -0) ? "-0" : String(value.value);
        if (typeof value === "number" || value instanceof SingleNaN) return Object.is(value, -0) ? "-0" : String(value);
        if (value instanceof Variant && value.tag === "none") return null;
        if (value instanceof Variant && value.tag === "some") {
            return requireType(value.items[0], "color.Value", at).id;
        }
        if (value instanceof PathValue) return value.name;
        if (value instanceof RecordValue) {
            const field = (key, type) => argument(requireType(value.fields.get(key), type, at), at, true);
            if (value.name === "url.Ip") {
                return [field("text", "text"), field("version", "int"),
                    toHex(requireType(value.fields.get("octets"), "bytes", at))];
            }
            if (value.name === "url.Network") {
                return [field("text", "text"), field("address", "url.Ip"), field("prefix", "int"),
                    field("first", "url.Ip"), field("last", "url.Ip")];
            }
            if (value.name === "lantern.Sound" && !nested && value.device) {
                vm.tick(at, Math.ceil(value.device.frames / 32));
                return value.device.id;
            }
            if (value.name === "sdl.DateTime" && !nested) {
                return dateFields.map(name => field(name, signedField(name) ? "i64" : "int"));
            }
            if (value.name === "sdl.AudioSpec" && !nested) {
                return [field("format", "text"), field("channels", "int"), field("rate", "int")];
            }
            if (value.name === "sdl.IndexSpec" && !nested) {
                return [field("bits", "int"), field("order", "text")];
            }
            if (value.name === "sdl.PixelSpec" && !nested) {
                return [field("format", "text"), field("space", "text")];
            }
            const xy = () => [field("x", "f32"), field("y", "f32")];
            if (value.name === "sdl.Point") return xy();
            if (value.name === "sdl.Rect") return [...xy(), field("width", "int"), field("height", "int")];
            if (value.name === "sdl.Vertex") return [...xy(), field("u", "f32"), field("v", "f32"), field("rgba", "int")];
        }
        if (typeof value === "boolean" || typeof value === "string") return value;
        if (typeof value === "bigint") return String(value);
        if (value instanceof Uint8Array && !nested) return toHex(value);
        if (Array.isArray(value) && !nested) {
            let size = 0;
            return value.map(item => {
                const part = argument(item, at, true);
                size += typeof part === "string" ? part.length : 8;
                checkText(size, at);
                return part;
            });
        }
        throw new Diagnostic(at, "unsupported value for this SDK operation");
    }

    function invoke(name, args, at) {
        const payload = [];
        let length = 0;
        const values = args.map(item => {
            if (!(item instanceof Uint8Array)) return argument(item, at);
            const start = length;
            length += item.length;
            payload.push(item);
            return [start, length];
        });
        return request(name, values, at, payload, length);
    }

    // The SDK stores the result in the same transfer buffer. Copy now so
    // later calls and WebAssembly memory growth leave this value intact.
    function byteReply(size, at) {
        const ptr = vm.wasm.sdk_octets(size);
        if (!ptr || !Number.isInteger(size) || size < 0 || size > MAX_TEXT)
            throw new Diagnostic(at, "invalid SDK byte count");
        vm.tick(at, 1 + Math.ceil(size / 64));
        vm.allocate(at, size);
        return new Uint8Array(vm.wasm.memory.buffer, ptr, size).slice();
    }

    function request(name, values, at, payload = [], length = 0) {
        vm.tick(at, 16 + Math.ceil(length / 64));
        const bytes = utf8.encode(JSON.stringify([name, ...values]));
        if (bytes.length + length > 3 * 1024 * 1024) throw new Diagnostic(at, "SDK request is too large");
        vm.allocate(at, bytes.length + length);
        const wasm = vm.wasm;
        try {
            const ptr = wasm.sdk_request(bytes.length);
            if (ptr === 0) throw new Diagnostic(at, "SDK request is too large");
            new Uint8Array(wasm.memory.buffer, ptr, bytes.length).set(bytes);
            if (length) {
                const base = wasm.sdk_octets(length);
                if (!base) throw new Diagnostic(at, "SDK byte payload is too large");
                const raw = new Uint8Array(wasm.memory.buffer, base, length);
                let start = 0;
                for (const part of payload) {
                    raw.set(part, start);
                    start += part.length;
                }
            }
            const count = wasm.sdk_run();
            vm.allocate(at, count);
            const response = new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), count);
            return JSON.parse(decode.decode(response));
        } catch (error) {
            if (error instanceof WebAssembly.RuntimeError) {
                throw new Diagnostic(at, "SDK execution exceeded the WebAssembly limit. Try less input.");
            }
            throw error;
        }
    }

    const identity = value => value;
    const optional = (convert = identity) => value => value === null ? none : some(convert(value));
    const handle = type => id => new SdkValue(type, id);
    const path = name => new PathValue(name);
    function bind(names, signature, convert = identity, result = false) {
        for (const name of names.split(" ")) {
            def(name, signature, (...values) => {
                const at = values.pop();
                const answer = invoke(name, values, at);
                if ("Err" in answer) {
                    if (result) return err(answer.Err);
                    throw new Diagnostic(at, answer.Err);
                }
                const item = convert(answer.Ok, at);
                if (!result) return item;
                return ok(vm.track(item, at));
            });
        }
    }
    const fallible = (names, sig, convert = identity) => bind(names, sig, convert, true);
    // Only standalone players supply a snapshot. The editor starts
    // each program with fresh memory, including between two runs.
    if (typeof vm.saves === "string") {
        vm.invalidSaves = !request("restore-saves", [vm.saves], null).Ok;
        vm.refreshSaves = raw => request("refresh-saves", [raw], null).Ok;
        vm.takeSaves = () => request("take-saves", [], null).Ok;
    }
    // Only the selected filename and size cross the RustV bridge. Keep
    // the same copy and work accounting as the legacy write_bytes call.
    def("io.save_file", "path bytes", (file, data, at) => {
        const answer = request("io.save_file", [file.name, String(data.length)], at);
        if ("Err" in answer) return err(answer.Err);
        vm.tick(at, Math.ceil(data.length / 64));
        vm.allocate(at, data.length);
        vm.outputFile = {name: answer.Ok, data: data.slice()};
        return ok(null);
    });
    const changed = convert => value => {
        vm.checkSaves = true;
        return convert(value);
    };
    bind("storage.persistent", "");
    fallible("storage.load", "text text", optional());
    const savedRecord = optional(([version, data]) =>
        new RecordValue("storage.Save", [["version", BigInt(version)], ["data", data]]));
    fallible("storage.load_versioned", "text text int", savedRecord);
    fallible("storage.backup", "text");
    fallible("storage.pack_versioned", "text text int text");
    fallible("storage.backup_keys", "text text");
    fallible("storage.backup_value", "text text text", optional());
    fallible("storage.backup_versioned", "text text text int", savedRecord);
    fallible("storage.save_versioned", "text text int text", changed(identity));
    def("storage.replace_versioned", "text text option int text", (app, key, before, version, data, at) => {
        let expected = null;
        if (before.tag === "some") {
            const fields = requireType(before.items[0], "storage.Save", at).fields;
            expected = [String(requireType(fields.get("version"), "int", at)),
                requireType(fields.get("data"), "text", at)];
        }
        const answer = request("storage.replace_versioned", [app, key, expected, String(version), data], at);
        if ("Err" in answer) return err(answer.Err);
        if (answer.Ok) vm.checkSaves = true;
        return ok(answer.Ok);
    });
    fallible("storage.keys", "text");
    fallible("storage.save", "text text text", changed(identity));
    fallible("storage.remove", "text text", changed(identity));
    fallible("storage.best", "text text int", changed(BigInt));
    const bits = n => BigInt.asUintN(64, n);
    def("random.int_at", "int int", (seed, index) => bits(vm.wasm.random_bits(seed, index)));
    def("random.unit_at", "int int", (seed, index) => vm.wasm.random_unit(seed, index));
    def("random.below_at", "int int int", (seed, index, limit) =>
        limit ? some(bits(vm.wasm.random_below(seed, index, limit))) : none);
    def("random.pick", "list int int", (items, seed, index) =>
        items.length ? some(items[Number(vm.wasm.random_below(seed, index, BigInt(items.length)))]) : none);
    function sample(items, count, seed, at) {
        // Only the permutation crosses the bridge. List items can include
        // arbitrarily nested RustV values, frames, sprites or other handles.
        const reply = invoke("random.order", [BigInt(items.length), count, seed], at);
        if ("Err" in reply) throw new Diagnostic(at, reply.Err);
        vm.tick(at, reply.Ok.length);
        return reply.Ok.map(i => items[i]);
    }
    def("random.sample", "list int int", sample);
    def("random.shuffled", "list int", (items, seed, at) => sample(items, BigInt(items.length), seed, at));
    fallible("random.weighted_index", "list<int> int int", BigInt);
    def("random.noise", "int f32 f32", (seed, x, y) => vm.wasm.random_noise(seed, x, y));
    fallible("random.tile_noise", "int f32 f32 int int", Math.fround);
    fallible("random.fractal_noise", "int f32 f32 int", Math.fround);
    bind("encoding.sha1 encoding.sha256 encoding.base64 encoding.hex encoding.hex_upper", "bytes");
    bind("encoding.hex_int", "int");
    fallible("encoding.unhex", "text", byteReply);
    fallible("encoding.decode64", "text", byteReply);
    bind("encoding.decode_utf16", "bytes bool int", (text, at) =>
        text === null ? none : some(vm.track(text, at)));
    bind("encoding.u64_le", "int", byteReply);
    fallible("encoding.uint_le encoding.uint_be", "int int", byteReply);
    bind("encoding.read_uint_le encoding.read_uint_be", "bytes int int", optional(BigInt));
    bind("crypto.hmac_sha256", "bytes bytes", fromHex);
    bind("crypto.verify_hmac_sha256", "bytes bytes bytes");
    fallible("crypto.hkdf_sha256", "bytes bytes bytes int", fromHex);
    const hasher = handle("hash.Blake3");
    fallible("compression.deflate compression.gzip compression.zstd", "bytes int", byteReply);
    fallible("compression.gunzip compression.inflate compression.unsnappy compression.unxz compression.unzstd", "bytes int", byteReply);
    fallible("compression.snappy compression.xz", "bytes", byteReply);
    fallible("compression.snappy_size", "bytes", BigInt);
    fallible("compression.zstd_frame_size", "bytes", optional(BigInt));
    bind("hash.crc32 hash.adler32", "bytes", BigInt);
    bind("hash.crc32_append hash.adler32_append", "int bytes", BigInt);
    bind("hash.blake3", "", hasher);
    bind("hash.derive_key", "text", hasher);
    fallible("hash.keyed", "bytes", hasher);
    bind("hash.update", "hash.Blake3 bytes", hasher);
    bind("hash.digest", "hash.Blake3", fromHex);
    fallible("hash.output", "hash.Blake3 int int", fromHex);
    bind("hash.equal", "bytes bytes");

    const uuid = handle("uuid.Value");
    fallible("uuid.parse uuid.namespace", "text", uuid);
    fallible("uuid.from_bytes", "bytes", uuid);
    bind("uuid.nil uuid.max", "", uuid);
    bind("uuid.v3 uuid.v5", "uuid.Value bytes", uuid);
    bind("uuid.bytes", "uuid.Value", fromHex);
    bind("uuid.hyphenated uuid.simple uuid.urn uuid.braced uuid.variant", "uuid.Value");
    bind("uuid.version", "uuid.Value", BigInt);
    bind("uuid.version_name", "uuid.Value", optional());
    bind("uuid.node", "uuid.Value", optional(fromHex));
    bind("uuid.unix_ms", "uuid.Value", optional(BigInt));
    bind("uuid.timestamp", "uuid.Value", optional(([seconds, nanos]) =>
        new RecordValue("uuid.Timestamp", [["seconds", BigInt(seconds)], ["nanos", BigInt(nanos)]])));
    vm.identical = (left, right, at) =>
        invoke(left.type.split(".")[0] + ".equal", [left, right], at).Ok;

    const decimal = x => new Double(Number(x));
    const optionalText = (value, at) => value === null ? none : some(vm.track(value, at));
    const textPair = optional(([first, second]) =>
        new RecordValue("text.SplitPair", [["first", first], ["second", second]]));
    bind("text.alnum_count text.char_count text.nonspace_count", "text", BigInt);
    bind("text.lower text.upper", "text");
    bind("text.trim text.trim_end text.ascii_lower text.has_control text.ascii_digits text.ascii_hex", "text");
    bind("text.has_control_except text.first_segment text.last_segment", "text text");
    bind("text.strip_prefix text.strip_suffix", "text text", optionalText);
    fallible("text.strip_edges", "text text text");
    fallible("text.split_once", "text text");
    bind("text.rsplit_once", "text text", textPair);
    bind("text.find text.rfind", "text text", optional(BigInt));
    bind("text.parse_u64 text.codepoint", "text", optional(BigInt));
    bind("text.parse_radix text.char_index text.char_offset", "text int", optional(BigInt));
    fallible("text.radix", "int int int bool");
    bind("text.from_codepoint", "int", optionalText);
    bind("text.from_codepoints", "list<int>", optionalText);
    bind("text.char_at", "text int", optionalText);
    bind("text.slice_chars", "text int int", optionalText);
    bind("text.replace_chars", "text int int text", optionalText);
    bind("text.split_at_char", "text int", textPair);
    bind("text.drop_chars text.take_chars", "text int");
    bind("text.ellipsize", "text int text");
    bind("text.codepoints", "text", values => values.map(BigInt));
    bind("text.lines", "text");
    def("text.is_alphanumeric", "int", n => Boolean(vm.wasm.text_is_alphanumeric(n)));
    def("text.is_whitespace", "int", n => Boolean(vm.wasm.text_is_whitespace(n)));
    bind("text.alphanumeric text.debug_literal text.identifier_words text.portable_name " +
        "text.strip_extension text.trim_end_slashes", "text");
    bind("text.trim_start text.dedent", "text");
    fallible("text.wrap", "text int");
    bind("text.clean_lines text.truncate_utf8", "text int");
    bind("text.split_delimiters text.trim_ascii_identifier", "text text");
    bind("text.contains_any", "text list<int>");
    bind("text.char_windows", "text int int");
    bind("bytes.plain_utf8 bytes.valid_utf8 bytes.utf8_lossy", "bytes");
    bind("bytes.utf8_prefix", "bytes", BigInt);
    fallible("bytes.utf8_range", "bytes int int");
    bind("bytes.histogram", "bytes", values => values.map(BigInt));
    bind("bytes.contains_any bytes.all_in_set", "bytes bytes");
    bind("bytes.contains_window", "bytes int bytes");
    bind("bytes.find bytes.rfind", "bytes bytes", optional(BigInt));
    bind("bytes.strip_prefix bytes.strip_suffix", "bytes bytes", optional(fromHex));
    bind("bytes.split_once bytes.rsplit_once", "bytes bytes", optional(([first, second]) =>
        new RecordValue("bytes.SplitPair", [["first", fromHex(first)], ["second", fromHex(second)]])));
    fallible("bytes.ascii_runs", "bytes text int int int int bool", ([total, rows], at) => {
        vm.allocate(at, rows.length * 96);
        const entries = rows.map(([offset, length, text]) => new RecordValue("bytes.AsciiRun",
            [["offset", BigInt(offset)], ["length", BigInt(length)], ["text", text]]));
        return new RecordValue("bytes.AsciiRuns", [["total", BigInt(total)], ["entries", entries]]);
    });
    const address = handle("url.Value");
    fallible("url.parse", "text", address);
    fallible("url.resolve", "url.Value text", address);
    bind("url.text", "url.Value");
    bind("url.host", "url.Value", optional());
    fallible("url.scoped", "text text text");
    bind("url.segment", "text");
    fallible("url.decode_segment", "text");
    const ipAddress = ([text, version, octets]) =>
        new RecordValue("url.Ip", [["text", text], ["version", BigInt(version)], ["octets", fromHex(octets)]]);
    bind("url.ip", "text", optional(ipAddress));
    bind("url.network", "text", optional(([text, address, prefix, first, last]) =>
        new RecordValue("url.Network", [["text", text], ["address", ipAddress(address)],
            ["prefix", BigInt(prefix)], ["first", ipAddress(first)], ["last", ipAddress(last)]])));
    bind("url.contains_ip", "url.Network url.Ip");
    bind("url.contains_network", "url.Network url.Network");
    bind("math.fixed64", "f64 int", optional());
    bind("text.escape_html", "text");
    bind("text.parse_f32", "text", optional(Number));
    bind("text.parse_f64", "text", optional(decimal));
    bind("text.decimal", "f64");
    bind("text.decimal32", "f32");
    fallible("text.fixed", "f64 int");
    fallible("text.scientific", "f64 int");
    const series = handle("stats.Series");
    const summary = parts => new RecordValue("stats.Summary",
        ["count", "minimum", "maximum", "mean", "variance", "stddev"].map(
            (name, i) => [name, i === 0 ? BigInt(parts[i]) : decimal(parts[i])]));
    bind("stats.series", "", series);
    fallible("stats.add", "stats.Series f64", series);
    fallible("stats.combine", "stats.Series stats.Series", series);
    bind("stats.summary", "stats.Series", optional(summary));
    fallible("stats.summarize", "list<f64>", summary);
    fallible("stats.median", "list<f64>", decimal);
    const color = handle("color.Value");
    const named = entries => entries.map(([name, id]) =>
        new RecordValue("color.Named", [["name", name], ["value", color(id)]]));
    fallible("color.parse", "text", color);
    bind("color.rgb", "int int int", color);
    bind("color.gray", "f64", color);
    bind("color.from_rgb color.from_rgba", "int", color);
    bind("color.packed color.packed_rgba color.ansi_index", "color.Value", BigInt);
    bind("color.hex", "color.Value");
    fallible("color.make", "text f64 f64 f64 f64", color);
    fallible("color.components", "color.Value text", parts =>
        new RecordValue("color.Components", ["first", "second", "third", "alpha"].map(
            (name, i) => [name, decimal(parts[i])])));
    fallible("color.format", "color.Value text bool");
    bind("color.luminance color.brightness", "color.Value", decimal);
    bind("color.contrast", "color.Value color.Value", decimal);
    fallible("color.distance", "color.Value color.Value text", decimal);
    bind("color.text_color color.complement color.grayscale", "color.Value", color);
    bind("color.composite", "color.Value color.Value", color);
    bind("color.rotate color.lighten color.darken color.saturate color.desaturate", "color.Value f64", color);
    fallible("color.simulate", "color.Value text", color);
    bind("color.named", "", named);
    bind("color.nearest", "color.Value int", named);
    fallible("color.mix", "color.Value color.Value f64 text", color);
    fallible("color.gradient", "list<color.Value> text", handle("color.Gradient"));
    fallible("color.sample", "color.Gradient f64", color);
    bind("color.ansi", "color.Value bool");
    fallible("color.paint", "text option option text bool bool bool");

    const doc = handle("toml.Document"), query = handle("toml.Query"), json = handle("json.Value");
    fallible("toml.document", "text", doc);
    fallible("toml.is_table_at", "text list<text>");
    fallible("toml.edit_table", "text list<text> text list<text> list<json.Value> bool");
    fallible("toml.restore_entry", "text text text text");
    fallible("toml.query", "text", query);
    fallible("toml.key", "toml.Query text", query);
    fallible("toml.index", "toml.Query int", query);
    bind("toml.render", "toml.Document");
    bind("toml.get_text toml.fragment", "toml.Document toml.Query", optional());
    fallible("toml.get_json", "toml.Document toml.Query", optional());
    fallible("toml.remove", "toml.Document toml.Query", doc);
    fallible("toml.set_json", "toml.Document toml.Query json.Value", doc);
    fallible("toml.set_text", "toml.Document toml.Query text", doc);
    for (const [name, input] of [["json.decode", "text"], ["json.from_value", "json.Value"]]) {
        def(name, input, (item, at, expected) => {
            const type = expected?.name === "result" && expected.args[0];
            if (!type?.name) throw new Diagnostic(at, "give " + name + " a type, for example let level: Level = " + name + "(data)?;");
            const parsed = invoke(name, [item], at);
            return "Err" in parsed ? err(parsed.Err) : decodeJson(vm, parsed.Ok, type, invoke, at);
        }, undefined, true);
    }
    fallible("json.parse toml.parse", "text", json);
    fallible("json.parse_bytes", "bytes", json);
    fallible("json.raw_field", "text text");
    fallible("json.raw_array", "text");
    bind("json.encode json.is_null", "json.Value");
    def("json.encode_record_pretty", "*",
        (item, at) => recordJson(vm, item, true, invoke, at));
    def("json.encode_record", "*", (item, at) => recordJson(vm, item, false, invoke, at));
    function asJson(item, at) {
        if (item instanceof SdkValue && item.type === "json.Value") return ok(item);
        const encoded = recordJson(vm, item, false, invoke, at, true);
        if (encoded.tag === "err") return encoded;
        const result = invoke("json.parse", [encoded.items[0]], at);
        return "Err" in result ? err(result.Err) : ok(json(result.Ok));
    }
    def("json.value", "*", asJson);
    def("json.encode_pretty", "*", (item, at) => {
        const value = asJson(item, at);
        if (value.tag === "err") return value;
        const answer = invoke("json.encode_pretty", [value.items[0]], at);
        return "Err" in answer ? err(answer.Err) : ok(vm.track(answer.Ok, at));
    });
    bind("json.get json.pointer", "json.Value text", optional(json));
    bind("json.at", "json.Value int", optional(json));
    bind("json.text json.bool json.keys", "json.Value", optional());
    bind("json.int", "json.Value", optional(BigInt));
    fallible("json.with_field", "json.Value text json.Value", json);
    fallible("json.array", "json.Value", items => items.map(json));
    bind("csv.row", "list<text>");
    fallible("csv.parse", "text");
    const controls = ["delimiter", "quote"];
    const optionalControls = ["escape", "record_end"];
    const switches = ["headers", "flexible", "quoting", "double_quote", "crlf"];
    bind("csv.dialect", "", spec => new RecordValue("csv.Dialect", [
        ...controls.map(key => [key, BigInt(spec["p_" + key])]),
        ...optionalControls.map(key => [key, optional(BigInt)(spec["p_" + key])]),
        ...switches.map(key => [key, spec["p_" + key]]),
        ["quote_style", spec.p_quote_style]
    ]));
    function wireDialect(spec, at) {
        const fields = spec.fields;
        const data = {p_quote_style: requireType(fields.get("quote_style"), "text", at)};
        function octet(n) {
            return Number(requireType(n, "int", at) > 255n ? 256n : n);
        }
        for (const key of controls) data["p_" + key] = octet(fields.get(key));
        for (const key of optionalControls) {
            const value = requireType(fields.get(key), "option", at);
            data["p_" + key] = value.tag === "none" ? null : octet(value.items[0]);
        }
        for (const key of switches) data["p_" + key] = requireType(fields.get(key), "bool", at);
        return data;
    }
    def("csv.encode_rows", "list csv.Dialect", (rows, spec, at) => {
        let size = 0, count = 0;
        const encoded = rows.map(row => requireType(row, "list", at).map(field => {
            requireType(field, "bytes", at);
            if (++count > MAX_ITEMS) throw new Diagnostic(at, "CSV input exceeds the playground limit");
            size += field.length;
            checkText(size, at);
            return toHex(field);
        }));
        const answer = request("csv.encode_rows", [encoded, wireDialect(spec, at)], at);
        return "Err" in answer ? err(answer.Err) : ok(vm.track(fromHex(answer.Ok), at));
    });
    def("csv.decode_rows", "bytes csv.Dialect", (data, spec, at) => {
        const answer = request("csv.decode_rows", [toHex(data), wireDialect(spec, at)], at);
        return "Err" in answer ? err(answer.Err) : ok(vm.track(answer.Ok.map(row =>
            vm.track(row.map(value => vm.track(fromHex(value), at)), at)), at));
    });
    fallible("csv.align_tabs", "bytes int int", fromHex);
    fallible("regex.compile_bytes", "text bool bool bool", handle("regex.BytePattern"));
    bind("regex.matches_bytes", "regex.BytePattern bytes");
    bind("regex.replace_bytes", "regex.BytePattern bytes bytes int bool", fromHex);
    bind("regex.escape", "text");
    fallible("regex.compile", "text", handle("regex.Pattern"));
    bind("regex.is_match", "regex.Pattern text");
    bind("regex.find", "regex.Pattern text", optional());
    bind("regex.captures", "regex.Pattern text", optional(group => group.map(optional())));
    bind("regex.replace", "regex.Pattern text text int bool");
    bind("regex.find_all", "regex.Pattern text", items => items.map(([s, start, end]) =>
        new RecordValue("regex.Match", [["text", s], ["start", BigInt(start)], ["end", BigInt(end)]])));

    const arg = handle("cli.Argument"), cmd = handle("cli.Command"), matches = handle("cli.Matches");
    bind("cli.positional cli.operand cli.flag cli.count", "text text text", arg);
    bind("cli.value cli.file cli.number", "text text text text", arg);
    bind("cli.required cli.nonzero cli.repeat cli.allow_hyphen cli.hidden cli.short_only cli.path_hint cli.ignore_case cli.hide_choices cli.hide_default",
        "cli.Argument", arg);
    bind("cli.range", "cli.Argument int int", arg);
    bind("cli.default_value cli.summary cli.overrides cli.requires", "cli.Argument text", arg);
    bind("cli.choices cli.describe_choices cli.required_unless cli.conflicts", "cli.Argument list<text>", arg);
    bind("cli.alias cli.visible_alias cli.choice_alias", "cli.Argument text text", arg);
    bind("cli.command", "text text text list<cli.Argument>", cmd);
    bind("cli.subcommand", "cli.Command cli.Command", cmd);
    bind("cli.after_help cli.author cli.display_name cli.help_template cli.command_alias cli.long_about", "cli.Command text", cmd);
    bind("cli.help_width cli.fixed_width", "cli.Command int", cmd);
    bind("cli.require_command cli.hidden_command cli.alphabetical", "cli.Command", cmd);
    fallible("cli.manpage", "cli.Command");
    fallible("cli.completion", "cli.Command text");
    function parseResponse(answer, wrap, at) {
        if ("Err" in answer) throw new Diagnostic(at, answer.Err);
        const value = answer.Ok;
        if (typeof value === "number") return ok(wrap(value));
        return err(new RecordValue("cli.Diagnostic", [["status", BigInt(value.status)],
            ["message", value.message], ["stderr", value.stderr]]));
    }
    function parse(command, argv, at) {
        for (const item of argv) requireType(item, "path", at);
        return parseResponse(invoke("cli.parse", [command, argv], at), matches, at);
    }
    def("docopt.parse", "text list bool option", (usage, argv, first, version, at) => {
        for (const item of argv) requireType(item, "text", at);
        const v = version.tag === "some" ? requireType(version.items[0], "text", at) : null;
        return parseResponse(request("docopt.parse", [usage, argument(argv, at), first, v], at),
            handle("docopt.Matches"), at);
    });
    bind("docopt.flag docopt.values", "docopt.Matches text");
    bind("docopt.count", "docopt.Matches text", BigInt);
    bind("docopt.value", "docopt.Matches text", optional());
    fallible("docopt.number", "docopt.Matches text", optional(BigInt));
    def("cli.parse", "cli.Command list", parse);
    def("cli.parse_args", "cli.Command", (command, at) => parse(command, vm.args, at));
    def("cli.report", "cli.Diagnostic", (problem, at) => {
        vm.write(problem.fields.get("message"), at, problem.fields.get("stderr"));
        return problem.fields.get("status");
    });
    bind("cli.has cli.values", "cli.Matches text");
    bind("cli.get", "cli.Matches text", optional());
    bind("cli.get_path", "cli.Matches text", optional(path));
    bind("cli.get_int", "cli.Matches text", optional(BigInt));
    bind("cli.occurrences", "cli.Matches text", BigInt);
    bind("cli.numbers", "cli.Matches text", items => items.map(BigInt));
    bind("cli.paths", "cli.Matches text", items => items.map(path));
    bind("cli.selected", "cli.Matches", optional());
    bind("cli.child", "cli.Matches text", optional(matches));

    const image = handle("image");
    const stream = handle("sdl.Stream");
    fallible("sdl.memory", "bytes text", stream);
    bind("sdl.writer", "", stream);
    bind("sdl.tell sdl.stream_size", "sdl.Stream", BigInt);
    fallible("sdl.seek", "sdl.Stream i64 text", BigInt);
    bind("sdl.contents", "sdl.Stream", byteReply);
    bind("sdl.read_bytes", "sdl.Stream int", byteReply);
    fallible("sdl.read_exact", "sdl.Stream int", byteReply);
    fallible("sdl.write_bytes", "sdl.Stream bytes", BigInt);
    fallible("sdl.read_uint", "sdl.Stream text", BigInt);
    fallible("sdl.read_int", "sdl.Stream text", value => new Signed(BigInt(value)));
    fallible("sdl.write_uint", "sdl.Stream text int");
    fallible("sdl.write_int", "sdl.Stream text i64");
    const signed = value => new Signed(BigInt(value));
    const date = parts => new RecordValue("sdl.DateTime",
        dateFields.map((name, i) => [name, signedField(name) ? signed(parts[i]) : BigInt(parts[i])]));
    fallible("sdl.date", "i64 int int", date);
    bind("sdl.utc", "i64", date);
    fallible("sdl.day_info", "sdl.DateTime", ([days, weekday, ordinal, length]) =>
        new RecordValue("sdl.DayInfo", [
            ["days_since_epoch", signed(days)], ["weekday", BigInt(weekday)],
            ["day_of_year", BigInt(ordinal)], ["days_in_month", BigInt(length)],
        ]));
    fallible("sdl.timestamp", "sdl.DateTime", signed);
    bind("sdl.to_filetime", "i64", BigInt);
    bind("sdl.from_filetime", "int", signed);
    fallible("sdl.ticks_ns sdl.ticks_ms", "int int int", BigInt);
    fallible("sdl.gamepad_label", "text text");
    fallible("sdl.gamepad_value", "text text i64", value => new Signed(BigInt(value)));
    fallible("sdl.roll", "int int", ([state, value]) =>
        new RecordValue("sdl.Roll", [["state", BigInt(state)], ["value", BigInt(value)]]));
    bind("sdl.crc16 sdl.crc32", "int bytes", BigInt);
    bind("sdl.murmur3", "bytes int", BigInt);
    fallible("sdl.resize", "image int int text", image);
    fallible("sdl.nine_slice", "image int int int int int int", image);
    fallible("sdl.rotate", "image f32 text", image);
    def("sdl.point", "f32 f32", (x, y) => new RecordValue("sdl.Point", [["x", x], ["y", y]]));
    def("sdl.rect", "f32 f32 int int", (x, y, width, height) =>
        new RecordValue("sdl.Rect", [["x", x], ["y", y], ["width", width], ["height", height]]));
    fallible("sdl.surface", "int int int", image);
    fallible("sdl.draw_points sdl.draw_lines", "image list<sdl.Point> int text", image);
    fallible("sdl.fill_rects", "image list<sdl.Rect> int text", image);
    fallible("sdl.blit", "image image sdl.Rect int text", image);
    fallible("sdl.blit_region", "image image sdl.Rect sdl.Rect int text", image);
    def("sdl.vertex", "f32 f32 f32 f32 int", (x, y, u, v, rgba) =>
        new RecordValue("sdl.Vertex", [["x", x], ["y", y], ["u", u], ["v", v], ["rgba", rgba]]));
    fallible("sdl.geometry", "image image list<sdl.Vertex> list<int>", image);
    fallible("sdl.flip", "image bool bool", image);
    fallible("sdl.closest", "list<int> int", BigInt);
    fallible("sdl.quantize", "image list<int>", image);
    fallible("sdl.pack sdl.unpack", "text int", BigInt);
    fallible("sdl.index_spec", "int text", ([bits, order]) =>
        new RecordValue("sdl.IndexSpec", [["bits", BigInt(bits)], ["order", order]]));
    fallible("sdl.index_bytes", "int int sdl.IndexSpec", BigInt);
    fallible("sdl.pack_indices sdl.unpack_indices", "bytes int int sdl.IndexSpec", byteReply);
    fallible("sdl.encode_indexed", "image sdl.IndexSpec list<int>", byteReply);
    fallible("sdl.indexed_image", "bytes int int sdl.IndexSpec list<int>", image);
    fallible("sdl.pixel_spec", "text text", ([format, space]) =>
        new RecordValue("sdl.PixelSpec", [["format", format], ["space", space]]));
    fallible("sdl.pixel_bytes", "int int sdl.PixelSpec", BigInt);
    fallible("sdl.pixel_pitch", "int sdl.PixelSpec", BigInt);
    fallible("sdl.pack_rows", "bytes int int int sdl.PixelSpec", byteReply);
    fallible("sdl.update_pixels", "bytes int int sdl.PixelSpec sdl.Rect bytes int", byteReply);
    fallible("sdl.encode_pixels", "image sdl.PixelSpec", byteReply);
    fallible("sdl.decode_pixels", "bytes int int sdl.PixelSpec", image);
    fallible("sdl.convert_pixels", "bytes int int sdl.PixelSpec sdl.PixelSpec", byteReply);
    fallible("sdl.mix", "bytes bytes text f32", byteReply);
    const audioSpec = ([format, channels, rate]) => new RecordValue("sdl.AudioSpec", [
        ["format", format], ["channels", BigInt(channels)], ["rate", BigInt(rate)]
    ]);
    fallible("sdl.audio_spec", "text int int", audioSpec);
    fallible("sdl.load_wav", "bytes", ([spec, frames, encoding, bits, size], at) => new RecordValue("sdl.Wave", [
        ["spec", audioSpec(spec)], ["frames", BigInt(frames)], ["encoding", encoding],
        ["bits", BigInt(bits)], ["samples", byteReply(size, at)]
    ]));
    fallible("sdl.save_wav", "bytes sdl.AudioSpec", byteReply);
    fallible("sdl.audio_frames", "bytes sdl.AudioSpec", BigInt);
    fallible("sdl.convert_audio", "bytes sdl.AudioSpec sdl.AudioSpec", byteReply);
    fallible("sdl.audio_stream", "sdl.AudioSpec sdl.AudioSpec", handle("sdl.AudioStream"));
    fallible("sdl.push_audio", "sdl.AudioStream bytes", byteReply);
    fallible("sdl.finish_audio", "sdl.AudioStream", byteReply);
    fallible("sdl.remap_audio", "bytes sdl.AudioSpec list<i64>", byteReply);
    bind("sdl.srgb_to_linear sdl.srgb_from_linear sdl.pq_to_nits sdl.pq_from_nits", "f32",
        value => Math.fround(Number(value)));
    fallible("qr.encode", "bytes text", handle("qr.Code"));
    bind("qr.size qr.version", "qr.Code", BigInt);
    bind("qr.level", "qr.Code");
    bind("qr.dark", "qr.Code int int", optional());
    fallible("qr.image", "qr.Code int int bool", image);
    fallible("qr.svg qr.unicode", "qr.Code int bool");
    fallible("qr.read", "image");
    fallible("qr.read_bytes", "image", items => items.map(fromHex));
    // Copy RGBA once at the JS/wasm boundary. The view must be created
    // after each request because growing wasm memory invalidates old views.
    function transferError(size) {
        const wasm = vm.wasm;
        return JSON.parse(decode.decode(new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), -size)));
    }
    function uploadImage(width, height, bytes, at) {
        // Validate before converting a RustV int to the narrower wasm ABI.
        if (width < 1 || height < 1 || width > 512 || height > 512) return err("invalid image dimensions");
        if (bytes.byteLength !== Number(width) * Number(height) * 4) return err("expected four bytes per RGBA pixel");
        vm.tick(at, 16 + Math.ceil(bytes.byteLength / 64));
        vm.allocate(at, bytes.byteLength);
        const wasm = vm.wasm, ptr = wasm.sdk_request(bytes.byteLength);
        if (!ptr) throw new Diagnostic(at, "SDK request is too large");
        new Uint8Array(wasm.memory.buffer, ptr, bytes.byteLength).set(bytes);
        const index = wasm.image_upload(Number(width), Number(height));
        return index < 0 ? err(transferError(index)) : ok(image(index));
    }
    function downloadImage(input, at, sprite) {
        const dims = vm.wasm.image_download(input.id);
        if (dims < 0) throw new Diagnostic(at, transferError(dims));
        return receivedImage(dims, at, sprite);
    }
    function receivedImage(dims, at, sprite) {
        const wasm = vm.wasm;
        const width = dims >>> 16, height = dims & 65535, length = width * height * 4;
        vm.tick(at, 16 + Math.ceil(length / 64));
        // The evaluator accounts for returned byte buffers separately.
        if (sprite) vm.allocate(at, length);
        const pixels = new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), length).slice();
        return sprite ? new Sprite(width, height, pixels) : pixels;
    }
    def("image_rgba", "int int bytes", uploadImage);
    fallible("image_from_pixels", "int int list<int>", image);
    fallible("lantern.pixel_art", "list<text> list<int>", image);
    def("lantern.sparks", "lantern.Burst f32", (effect, age, at) => {
        const {wasm} = vm, fields = effect.fields;
        const origin = requireType(fields.get("origin"), "lantern.Vec2", at).fields;
        const read = (field, type = "f32") => requireType(fields.get(field), type, at);
        vm.tick(at, 16);
        const length = wasm.spark_points(origin.get("x"), origin.get("y"), read("seed", "int"),
            read("count", "int"), read("duration"), read("speed"), read("gravity"),
            read("direction"), read("spread"), read("radius"), age);
        return unpackParticles(length, false, at);
    });
    def("lantern.particles", "lantern.Emitter f32", (effect, seconds, at) => {
        const read = (field, type = "f32") => requireType(effect.fields.get(field), type, at);
        const pair = field => {
            const v = read(field, "lantern.Vec2").fields;
            return [v.get("x"), v.get("y")];
        };
        vm.tick(at, 16);
        const length = vm.wasm.emitter_points(...pair("origin"), ...pair("area"),
            ...pair("velocity"), ...pair("scatter"), read("gravity"), read("duration"),
            read("radius"), read("color", "int"), read("end_color", "int"), read("count", "int"),
            read("seed", "int"), seconds);
        return unpackParticles(length, true, at);
    });
    function unpackParticles(length, continuous, at) {
        if (length < 0) return err(transferError(length));
        const stride = continuous ? 28 : 20;
        const count = length / stride, {wasm} = vm;
        vm.tick(at, count * 16);
        vm.allocate(at, count * (continuous ? 448 : 384));
        if (!count) return ok([]);
        const data = new DataView(wasm.memory.buffer, wasm.sdk_response(), length);
        const vector = i => new RecordValue("lantern.Vec2",
            [["x", data.getFloat32(i, true)], ["y", data.getFloat32(i + 4, true)]]);
        const points = [];
        for (let i = 0; i < length; i += stride) {
            const fields = [["position", vector(i)], ["tail", vector(i + 8)],
                ["radius", data.getFloat32(i + 16, true)]];
            if (continuous) fields.push(["color", BigInt(data.getUint32(i + 20, true))],
                ["phase", data.getFloat32(i + 24, true)]);
            points.push(new RecordValue(continuous ? "lantern.Particle" : "lantern.Spark", fields));
        }
        return ok(points);
    }
    function paintSpans(frame, length, color, at) {
        const wasm = vm.wasm, ptr = wasm.sdk_response();
        if (length < 0) {
            const message = new Uint8Array(wasm.memory.buffer, ptr, -length);
            return err(JSON.parse(decode.decode(message)));
        }
        vm.tick(at, 16);
        vm.allocate(at, length);
        const spans = new DataView(wasm.memory.buffer, ptr, length), ink = Number(color & 0xffffffn);
        for (let i = 0; i < length; i += 6) {
            const size = spans.getUint16(i + 4, true);
            vm.tick(at, 1 + Math.ceil(size / 32));
            frame.rect(spans.getUint16(i, true), spans.getUint16(i + 2, true), size, 1, ink);
        }
        return ok(null);
    }
    for (const name of ["lantern.polygon", "lantern.star"]) {
        def(name, "lantern.Frame lantern.Vec2 int f32 f32 int", (frame, center, count, radius, angle, color, at) => {
            // Preserve out-of-range u64 counts across the u32 wire boundary.
            const n = count > 128n ? 129 : Number(count);
            const length = vm.wasm.radial_spans(frame.width, frame.height, center.fields.get("x"),
                center.fields.get("y"), n, radius, angle, Number(name === "lantern.star"));
            return paintSpans(frame, length, color, at);
        });
    }
    def("lantern.fill_polygon", "lantern.Frame list<lantern.Vec2> int", (frame, points, color, at) => {
        if (points.length < 3 || points.length > 128) return err("a filled outline needs 3 to 128 vertices");
        const wasm = vm.wasm, size = points.length * 8;
        const ptr = wasm.sdk_request(size);
        const positions = new DataView(wasm.memory.buffer, ptr, size);
        for (const [i, point] of points.entries()) {
            positions.setFloat32(i * 8, point.fields.get("x"), true);
            positions.setFloat32(i * 8 + 4, point.fields.get("y"), true);
        }
        return paintSpans(frame, wasm.outline_spans(frame.width, frame.height), color, at);
    });
    const sound = ([id, seconds, frames]) => new RecordValue("lantern.Sound",
        [["gain", 1], ["pan", 0], ["rate", 1], ["looping", false]], {id, seconds: Math.fround(seconds), frames});
    fallible("lantern.sound", "bytes", sound);
    fallible("lantern.pcm", "bytes text int int", sound);
    fallible("lantern.pitch", "text", Math.fround);
    fallible("lantern.note", "text text f32", sound);
    fallible("lantern.melody", "text text int", sound);
    def("lantern.sound_seconds", "lantern.Sound", clip => clip.device.seconds);
    bind("lantern.sound_info", "lantern.Sound", ([rate, frames, seconds, peak, rms]) =>
        new RecordValue("lantern.SoundInfo", [
            ["sample_rate", BigInt(rate)], ["frames", BigInt(frames)], ["seconds", Math.fround(seconds)],
            ["peak", Math.fround(peak)], ["rms", Math.fround(rms)]
        ]));
    fallible("lantern.waveform", "lantern.Sound int", peaks => peaks.map(Math.fround));
    fallible("lantern.sound_wav", "lantern.Sound", byteReply);
    def("lantern.sound_slice", "lantern.Sound int int", (clip, first, end, at) => {
        // Slicing only adjusts frame bounds on a shared recording.
        const reply = request("lantern.sound_slice", [clip.device.id, String(first), String(end)], at);
        if ("Err" in reply) return err(reply.Err);
        return ok(new RecordValue("lantern.Sound", clip.fields, sound(reply.Ok).device));
    });
    vm.mixAudio = (voices, bursts, hadVoices, dt, volume, at) => {
        const active = voices.filter(voice => voice.active);
        for (const burst of bursts) vm.tick(at, Math.ceil(burst[1] * 44100 / 32));
        const commands = active.map(v => [v.clip, v.position, Math.fround(v.gain * volume), v.pan, v.rate, v.looping]);
        const reply = request("mix-voices", [Math.min(0.25, dt), commands, bursts, volume, hadVoices], at);
        if ("Err" in reply) throw new Diagnostic(at, reply.Err);
        const [size, cursors, frames] = reply.Ok;
        for (const [index, cursor] of cursors.entries()) {
            active[index].position = cursor;
            active[index].active = cursor[0] >= 0;
        }
        if (!size) return null;
        vm.allocate(at, size);
        const pointer = vm.wasm.sdk_audio();
        const data = new Float32Array(vm.wasm.memory.buffer.slice(pointer, pointer + size));
        if (!hadVoices && !active.some(v => v.active) && !data.some(sample => sample !== 0)) return null;
        return {kind: "stereo", data, segment: frames};
    };
    bind("image_width image_height", "image", BigInt);
    bind("image_pixel", "image int int", BigInt);
    def("image_bytes", "image", (input, at) => downloadImage(input, at, false));
    fallible("raster.decode", "bytes", image);
    fallible("raster.decode_svg", "bytes", image);
    fallible("raster.decode_as", "bytes text", image);
    fallible("raster.encode", "image text", byteReply);
    fallible("raster.encode_jpeg", "image int", byteReply);
    fallible("raster.invert", "image", image);
    fallible("raster.grayscale", "image", image);
    fallible("raster.threshold", "image int", image);
    fallible("raster.tint", "image int", image);
    fallible("raster.pixelate", "image int", image);
    fallible("raster.blur", "image int", image);
    fallible("raster.overlay", "image image i64 i64", image);
    fallible("raster.flip", "image bool", image);
    fallible("raster.rotate", "image int", image);
    fallible("raster.thumbnail", "image int int", image);
    fallible("raster.replicate_rgba", "bytes int int int f32", byteReply);
    fallible("raster.resize", "image int int text", image);
    fallible("raster.crop", "image int int int int", image);

    def("lantern.snapshot", "lantern.Frame", (frame, at) => {
        if (frame.width > 512 || frame.height > 512) return err("playground snapshots are limited to 512 pixels per side");
        return uploadImage(frame.width, frame.height, frame.data, at);
    });
    def("lantern.freeze", "lantern.Frame", (frame, at) => {
        // Both objects live in the worker. Keep old frames out of the
        // WebAssembly image handle table when a game rebuilds its scenery.
        vm.allocate(at, frame.data.byteLength);
        vm.tick(at, Math.ceil(frame.width * frame.height / 16));
        return ok(new Sprite(frame.width, frame.height, new Uint8Array(frame.data)));
    });
    def("lantern.sprite", "image", (input, at) => downloadImage(input, at, true));
    def("lantern.rgba_sprite", "int int bytes", (width, height, data, at) => {
        if (width < 1n || height < 1n || width > 512n || height > 512n) return err("invalid RGBA image dimensions");
        if (BigInt(data.length) !== width * height * 4n) return err("expected four bytes per RGBA pixel");
        vm.tick(at, 16 + Math.ceil(data.length / 64));
        vm.allocate(at, data.length);
        return ok(new Sprite(Number(width), Number(height), new Uint8Array(data)));
    });
    def("lantern.decode_sprite", "bytes", (data, at) => {
        vm.tick(at, 16 + Math.ceil(data.byteLength / 64));
        vm.allocate(at, data.byteLength);
        const wasm = vm.wasm, ptr = wasm.sdk_request(data.byteLength);
        if (!ptr) return err("sprite file exceeds playground memory limit");
        new Uint8Array(wasm.memory.buffer, ptr, data.byteLength).set(data);
        const dims = wasm.sprite_decode();
        return dims < 0 ? err(transferError(dims)) : ok(receivedImage(dims, at, true));
    });
    def("lantern.indexed_sprite", "bytes int int sdl.IndexSpec list<int>", (data, w, h, spec, palette, at) => {
        const bits = requireType(spec.fields.get("bits"), "int", at);
        const order = requireType(spec.fields.get("order"), "text", at);
        if (w < 1n || h < 1n || w > 512n || h > 512n) return err("invalid image dimensions");
        if (![1n, 2n, 4n, 8n].includes(bits)) return err("use 1, 2, 4 or 8 bits per palette index");
        if (order !== "msb" && order !== "lsb") return err("use msb or lsb for the bit order");
        if (!palette.length || palette.length > 256) return err("an SDL palette needs 1 to 256 RGBA colors");
        if (data.length > 512 * 512) return err("invalid packed palette length");
        const size = palette.length * 4 + data.length;
        const width = Number(w), height = Number(h), length = width * height * 4;
        vm.tick(at, 16 + palette.length + Math.ceil(length / 64));
        vm.allocate(at, size + length);
        const wasm = vm.wasm, ptr = wasm.sdk_request(size);
        if (!ptr) throw new Diagnostic(at, "SDK request is too large");
        const bytes = new DataView(wasm.memory.buffer, ptr, size);
        for (let i = 0; i < palette.length; ++i) {
            const value = requireType(palette[i], "int", at);
            if (value > 0xffffffffn) return err("expected RGBA colors in 0xRRGGBBAA form");
            bytes.setUint32(i * 4, Number(value), false);
        }
        new Uint8Array(wasm.memory.buffer, ptr + palette.length * 4, data.length).set(data);
        const count = wasm.sprite_indexed(width, height, Number(bits), order === "lsb" ? 1 : 0, palette.length);
        if (count < 0) return err(transferError(count));
        if (count !== length) throw new Diagnostic(at, "invalid indexed sprite response");
        return ok(new Sprite(width, height, new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), count).slice()));
    });
    def("lantern.sprite_size", "lantern.Sprite", s => vector2(s.width, s.height));
    // Both rectangles come from the checked RustV plan. Only move rows
    // that can contribute to this draw, even for a large sprite sheet.
    function transferRows(put, buffer, stride, [x, y, w, h], tile) {
        const pitch = w * 4;
        if (stride === w) {
            const part = buffer.subarray(y * pitch, (y + h) * pitch);
            if (put) part.set(tile); else tile.set(part);
            return;
        }
        let offset = 4 * (y * stride + x);
        for (let i = 0; i < h; ++i, offset += 4 * stride) {
            const p = i * pitch;
            if (put) buffer.set(tile.subarray(p, p + pitch), offset);
            else tile.set(buffer.subarray(offset, offset + pitch), p);
        }
    }
    def("lantern.draw_region", "lantern.Frame lantern.Sprite sdl.Rect sdl.Rect int text",
        (frame, sprite, crop, target, tint, mode, at) => {
            const plan = invoke("sdl._prepare_region", [
                frame.width, frame.height, sprite.width, sprite.height, crop, target, tint, mode,
            ], at);
            if ("Err" in plan) return err(plan.Err);
            if (!plan.Ok) return ok(null);
            const [from, to] = plan.Ok;
            const prefix = from[2] * from[3] * 4;
            const count = to[2] * to[3] * 4;
            vm.tick(at, Math.ceil((prefix + count) / 128) + Math.ceil(count / 64) + from[3] + to[3]);
            const wasm = vm.wasm;
            const ptr = wasm.mesh_request(prefix + count);
            if (!ptr) return err("sprite exceeds playground memory limit");
            transferRows(false, sprite.rgba, sprite.width, from,
                new Uint8Array(wasm.memory.buffer, ptr, prefix));
            transferRows(false, frame.data, frame.width, to,
                new Uint8Array(wasm.memory.buffer, ptr + prefix, count));
            const result = wasm.sprite_paint();
            if (result < 0) return err(transferError(result));
            transferRows(true, frame.data, frame.width, to,
                new Uint8Array(wasm.memory.buffer, ptr + prefix, count));
            return ok(null);
        });
    function framePass(frame, lights, mode, ambient, saturation, vignette, scanlines, at) {
        if (lights.length > 64) return err("expected up to 64 lights");
        if (ambient > 0xffffffn) return err("expected a 24-bit RGB ambient color");
        const {wasm} = vm, offset = lights.length * 20, size = offset + frame.data.length;
        vm.tick(at, lights.length * 16 + Math.ceil(frame.data.length / 64));
        const ptr = wasm.sdk_request(size);
        if (!ptr) return err("lighting exceeds playground memory limit");
        const view = new DataView(wasm.memory.buffer, ptr, offset);
        for (let i = 0; i < lights.length; ++i) {
            const fields = lights[i].fields, pos = i * 20;
            const center = requireType(fields.get("center"), "lantern.Vec2", at).fields;
            const color = requireType(fields.get("color"), "int", at);
            if (color > 0xffffffn) return err("expected a 24-bit RGB light color");
            view.setFloat32(pos, requireType(center.get("x"), "f32", at), true);
            view.setFloat32(pos + 4, requireType(center.get("y"), "f32", at), true);
            view.setFloat32(pos + 8, requireType(fields.get("radius"), "f32", at), true);
            view.setUint32(pos + 12, Number(color), true);
            view.setFloat32(pos + 16, requireType(fields.get("intensity"), "f32", at), true);
        }
        new Uint8Array(wasm.memory.buffer, ptr + offset, frame.data.length).set(frame.data);
        const result = wasm.frame_pass(frame.width, frame.height, mode, Number(ambient),
            saturation, vignette, scanlines);
        if (result < 0) return err(transferError(result));
        vm.tick(at, Math.ceil(result / 16));
        // Reacquire the view after the pass in case WebAssembly grew its memory.
        frame.data.set(new Uint8Array(wasm.memory.buffer, ptr + offset, frame.data.length));
        return ok(null);
    }
    def("lantern.illuminate", "lantern.Frame int list<lantern.Light>",
        (frame, ambient, lights, at) => framePass(frame, lights, 0, ambient, 1, 0, 0, at));
    def("lantern.glow", "lantern.Frame list<lantern.Light>",
        (frame, lights, at) => framePass(frame, lights, 1, 0n, 1, 0, 0, at));
    def("lantern.grade", "lantern.Frame f32 f32 f32",
        (frame, saturation, vignette, scanlines, at) =>
            framePass(frame, [], 2, 0n, saturation, vignette, scanlines, at));
    def("lantern.draw_mesh", "lantern.Frame lantern.Sprite list<sdl.Vertex> list<int>",
        (frame, sprite, vertices, indices, at) => {
            if (vertices.length > 4096 || indices.length > 12288) {
                return err("use 3 to 4096 vertices and up to 12288 indices in groups of three");
            }
            const prefix = vertices.length * 24 + indices.length * 8;
            const pixels = prefix + sprite.rgba.length, size = pixels + frame.data.length;
            const wasm = vm.wasm;
            vm.tick(at, Math.ceil(size / 128) + vertices.length + indices.length);
            const ptr = wasm.mesh_request(size);
            if (!ptr) return err("mesh exceeds playground memory limit");
            const view = new DataView(wasm.memory.buffer, ptr, size);
            for (let i = 0; i < vertices.length; ++i) {
                const fields = vertices[i].fields, p = i * 24;
                view.setFloat32(p, requireType(fields.get("x"), "f32", at), true);
                view.setFloat32(p + 4, requireType(fields.get("y"), "f32", at), true);
                view.setFloat32(p + 8, requireType(fields.get("u"), "f32", at), true);
                view.setFloat32(p + 12, requireType(fields.get("v"), "f32", at), true);
                view.setBigUint64(p + 16, requireType(fields.get("rgba"), "int", at), true);
            }
            for (let i = 0; i < indices.length; ++i) {
                view.setBigUint64(vertices.length * 24 + i * 8, indices[i], true);
            }
            const wire = new Uint8Array(wasm.memory.buffer, ptr, size);
            wire.set(sprite.rgba, prefix);
            wire.set(frame.data, pixels);
            const work = wasm.sprite_mesh(frame.width, frame.height, sprite.width, sprite.height,
                vertices.length, indices.length);
            if (work < 0) return err(transferError(work));
            vm.tick(at, Math.ceil(work / 16));
            if (work) frame.data.set(new Uint8Array(wasm.memory.buffer, ptr + pixels, frame.data.length));
            return ok(null);
        });
    def("lantern.rotate_sprite", "lantern.Sprite f32 text", (s, degrees, filter, at) => {
        if (!Number.isFinite(degrees)) return err("rotation expects a finite angle in degrees");
        if (filter !== "linear" && filter !== "nearest") return err("rotation expects nearest or linear");
        vm.tick(at, Math.ceil(s.width * s.height / 16));
        const wasm = vm.wasm, ptr = wasm.sdk_request(s.rgba.byteLength);
        if (!ptr) return err("sprite exceeds playground memory limit");
        new Uint8Array(wasm.memory.buffer, ptr, s.rgba.byteLength).set(s.rgba);
        const dims = wasm.sprite_rotate(s.width, s.height, degrees, Number(filter === "linear"));
        if (!dims) return err("invalid image dimensions");
        const w = dims >>> 16, h = dims & 65535, length = w * h * 4;
        vm.allocate(at, length);
        vm.tick(at, Math.ceil(w * h / 16));
        const pixels = new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), length).slice();
        return ok(new Sprite(w, h, pixels));
    });
    def("lantern.draw_centered", "lantern.Frame lantern.Sprite lantern.Vec2", (frame, s, center, at) =>
        vm.invoke("lantern.blit", [frame, s,
            Math.fround(center.fields.get("x") - Math.floor(s.width / 2)),
            Math.fround(center.fields.get("y") - Math.floor(s.height / 2)),
            BigInt(s.width), BigInt(s.height)], at));
    def("lantern.sheet", "lantern.Sprite int int", (s, columns, rows, at) => {
        if (!columns || !rows || columns * rows > 4096n) return err("a Lantern sheet must have 1 to 4096 cells");
        const w = s.width / Number(columns), h = s.height / Number(rows);
        if (!Number.isInteger(w) || !Number.isInteger(h)) return err("the grid must divide the sprite into equal cells");
        if (columns * rows === 1n) return ok([s]);
        vm.allocate(at, s.rgba.length + Number(columns * rows) * 80);
        vm.tick(at, s.width * s.height / 16 + Number(columns * rows));
        const frames = [];
        for (let y = 0; y < s.height; y += h) {
            for (let x = 0; x < s.width; x += w) {
                const data = new Uint8Array(4 * w * h);
                for (let row = 0; row < h; row++) {
                    const start = ((y + row) * s.width + x) * 4;
                    data.set(s.rgba.subarray(start, start + 4 * w), 4 * row * w);
                }
                frames.push(new Sprite(w, h, data));
            }
        }
        return ok(frames);
    });
    def("lantern.flip_sprite", "lantern.Sprite bool bool", (s, horizontal, vertical, at) => {
        if (!horizontal && !vertical) return s;
        vm.allocate(at, s.rgba.length);
        vm.tick(at, s.width * s.height / 16);
        const data = new Uint8Array(s.rgba.length);
        for (let y = 0; y < s.height; y++) {
            const sy = vertical ? s.height - 1 - y : y;
            for (let x = 0; x < s.width; x++) {
                const sx = horizontal ? s.width - 1 - x : x;
                const start = (sy * s.width + sx) * 4;
                data.set(s.rgba.subarray(start, start + 4), 4 * (y * s.width + x));
            }
        }
        return new Sprite(s.width, s.height, data);
    });
    def("lantern.animate", "list<lantern.Sprite> f32 f32", (frames, seconds, fps, at) => {
        if (!frames.length || !Number.isFinite(seconds) || seconds < 0 || !Number.isFinite(fps) || fps <= 0) {
            return err("animate needs frames, nonnegative seconds and a positive rate");
        }
        return ok(frames[Math.floor(seconds * fps) % frames.length]);
    });
    def("lantern.blit", "lantern.Frame lantern.Sprite f32 f32 int int", (f, source, x, y, w, h, at) => {
        if (Math.abs(x) > 16384 || Math.abs(y) > 16384 || !Number.isFinite(x + y)
            || !w || !h || w > 8192n || h > 8192n || w * h > 16777216n) return err("invalid sprite rectangle");
        const left = Math.sign(x) * Math.round(Math.abs(x)), top = Math.sign(y) * Math.round(Math.abs(y));
        const width = Number(w), height = Number(h);
        vm.tick(at, Math.ceil(width * height / 16));
        if (source.opaque && width === source.width && height === source.height) {
            if (left === 0 && top === 0 && width === f.width && height === f.height) {
                f.data.set(source.rgba);
                return ok(null);
            }
            const x0 = Math.max(0, -left), x1 = Math.min(width, f.width - left);
            if (x0 < x1) {
                for (let row = Math.max(0, -top); row < Math.min(height, f.height - top); row++) {
                    const start = 4 * (row * width + x0);
                    f.data.set(source.rgba.subarray(start, start + 4 * (x1 - x0)), f.position(left + x0, top + row));
                }
            }
            return ok(null);
        }
        for (let dy = Math.max(0, -top); dy < Math.min(f.height - top, height); dy++) {
            for (let dx = Math.max(0, -left); dx < Math.min(f.width - left, width); dx++) {
                const sx = Math.floor(dx * source.width / width), sy = Math.floor(dy * source.height / height);
                const i = (source.width * sy + sx) * 4, p = source.rgba;
                f.paint(left + dx, top + dy, (p[i] << 16) | (p[i+1] << 8) | p[i+2], p[i+3]);
            }
        }
        return ok(null);
    });
}
