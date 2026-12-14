const ORDERED_SCALARS = new Set(["int", "i64", "bool", "text", "bytes", "unit", "path"]);
function checkOrderedType(type, at) {
    if (type.name === null) return; // An empty generic collection has no key to check yet.
    if ([TUPLE, "option", "result", "list", "set"].includes(type.name)) {
        for (const child of type.args) checkOrderedType(child, at);
    } else if (!ORDERED_SCALARS.has(type.name)) {
        throw new Diagnostic(at, "expected a totally ordered type, received " + type.name);
    }
}

function checkOrdered(vm, value, at) {
    vm.tick(at);
    const type = kind(value);
    if (type === TUPLE) {
        for (const field of value.fields.values()) checkOrdered(vm, field, at);
    } else if (type === "option" || type === "result" || type === "list") {
        for (const item of type === "list" ? value : value.items) checkOrdered(vm, item, at);
    } else if (type !== "set" && !ORDERED_SCALARS.has(type)) {
        throw new Diagnostic(at, "expected a totally ordered value, received " + type);
    }
}

// Merge in one pass. A comparison below zero means left-only, above
// zero means right-only and zero indicates a common element.
function combineSets(vm, left, right, at, keep) {
    const a = left.items, b = right.items, out = [];
    vm.tick(at, a.length + b.length);
    let i = 0, j = 0;
    while (i < a.length || j < b.length) {
        const order = i === a.length ? 1 : j === b.length ? -1 : compare(vm, a[i], b[j], at);
        if (keep(order)) out.push(order > 0 ? b[j] : a[i]);
        if (order <= 0) i++;
        if (order >= 0) j++;
    }
    return new OrderedSet(out);
}

function parseIntValue(value, base) {
    if (base < 2n || base > 36n) return none;
    let result = 0n;
    const digits = value.replace(/^\+/, "");
    if (!digits.length || /[^a-zA-Z0-9]/.test(digits)) return none;
    for (const digit of digits.toLowerCase()) {
        const n = BigInt("0123456789abcdefghijklmnopqrstuvwxyz".indexOf(digit));
        if (n >= base) return none;
        result = result * base + n;
        if (result > MAX_INT) return none;
    }
    return some(result);
}

function checkText(length, at) {
    if (length > MAX_TEXT) throw new Diagnostic(at, "text is too large for the playground");
}

function joinText(items, separator, at) {
    let length = Math.max(0, items.length - 1) * separator.length;
    for (const part of items) length += requireType(part, "text", at).length;
    checkText(length, at);
    return items.join(separator);
}

function floatText(value) {
    if (Number.isNaN(value)) return "NaN";
    if (!Number.isFinite(value)) return value > 0 ? "inf" : "-inf";
    if (Object.is(value, -0)) return "-0.0";
    if (Math.abs(value) >= 1e16 || (value !== 0 && Math.abs(value) < 1e-4)) {
        return value.toExponential().replace("e+", "e");
    }
    return String(value) + (Number.isInteger(value) ? ".0" : "");
}

function standard(vm) {
    const ops = new Map();
    // Generic collection helpers still accept bare "list". Typed SDK
    // parameters share the same element checks as user-defined functions.
    function parameter(name) {
        if (name.startsWith("list<") && name.endsWith(">")) {
            return {name: "list", args: [parameter(name.slice(5, -1))]};
        }
        return {name, args: []};
    }
    function def(names, signature, fn, fields, contextual = false) {
        const types = signature ? signature.split(" ").map(parameter) : [];
        const frameOp = types[0]?.name === "lantern.Frame";
        const slot = /^fn([012])$/.exec(types.at(-1)?.name);
        const callback = slot ? Number(slot[1]) : undefined;
        if (slot) types[types.length - 1] = parameter("*");
        for (const name of names.split(" ")) {
            const call = (args, at, expected) => {
                if (args.length !== types.length) throw new Diagnostic(at, name + " expects " + types.length + " arguments");
                types.forEach((type, i) => {
                    if (type.args.length) typeCheck(vm, args[i], type, at);
                    else if (type.name !== "*") requireType(args[i], type.name, at);
                });
                const value = contextual ? fn(...args, at, expected) : fn(...args, at);
                // Drawing operations on a Frame return unit or result<unit>.
                // Keep the last successful target visible when a program
                // inspects a different frame or allocates a scratch canvas.
                if (frameOp && (value === null || value?.tag === "ok" && value.items[0] === null))
                    vm.frame = args[0];
                return value;
            };
            call.arity = types.length;
            if (fields) call.fields = fields;
            call.callbackArity = callback;
            ops.set(name, call);
        }
    }
    def("test.expect", "bool text", (condition, message, at) => {
        if (!condition) throw new Diagnostic(at, message);
        return null;
    });
    def("test.equal", "* *", (actual, expected, at) => {
        if (!equal(vm, actual, expected, at)) {
            const display = new ExecutionTrace();
            const want = display.preview(expected).value, got = display.preview(actual).value;
            throw new Diagnostic(at, want === got ? "expected equal values" : "expected " + want + ", received " + got);
        }
        return null;
    });
    def("test.not_equal", "* *", (actual, other, at) => {
        if (kind(actual) !== kind(other)) throw new Diagnostic(at, "expected two values of the same type");
        if (equal(vm, actual, other, at)) throw new Diagnostic(at, "expected different values");
        return null;
    });
    function close(actual, expected, tolerance, at, narrow) {
        const delta = narrow ? Math.fround(actual - expected) : actual - expected;
        if (!Number.isFinite(tolerance) || !(Math.abs(delta) <= tolerance))
            throw new Diagnostic(at, "expected " + expected + " within " + tolerance + ", received " + actual);
        return null;
    }
    def("test.close", "f32 f32 f32", (a, b, d, at) => close(a, b, d, at, true));
    def("test.close64", "f64 f64 f64", (a, b, d, at) => close(a.value, b.value, d.value, at, false));
    // Test cases run from the project root. Only read attached fixtures,
    // including when the caller lives in a nested source file.
    function fixture(name, asText, at) {
        if (/[\\:\0]/.test(name) || name.split("/").some(part => !part || part === "." || part === "..")) {
            return err("expected a relative path inside tests/fixtures");
        }
        const path = "tests/fixtures/" + name;
        const data = vm.program.assets.get(path);
        if (!data) return err(path + ": fixture is not attached");
        vm.tick(at, Math.ceil(data.length / 64));
        vm.allocate(at, data.length);
        if (!asText) return ok(new Uint8Array(data));
        try { return ok(decode.decode(data)); }
        catch { return err("expected a UTF-8 fixture: " + name); }
    }
    def("test.fixture", "text", (name, at) => fixture(name, true, at));
    def("test.fixture_bytes", "text", (name, at) => fixture(name, false, at));
    def("write_bytes", "text bytes", (name, data, at) => {
        vm.tick(at, Math.ceil(data.length / 64));
        vm.allocate(at, data.length);
        vm.outputFile = {name, data: data.slice()};
        return null;
    });
    def("print", "text", (s, at) => { vm.write(s + "\n", at); return null; });
    def("stderr", "text", (s, at) => { vm.write(s + "\n", at, true); return null; });
    def("io.write_text", "text", (s, at) => { vm.write(s, at); return ok(null); });
    def("io.write_line", "text", (s, at) => { vm.write(s + "\n", at); return ok(null); });
    def("io.read_line", "", () => {
        if (vm.stdin === "") return ok(none);
        const newline = vm.stdin.indexOf("\n");
        const line = newline < 0 ? vm.stdin : vm.stdin.slice(0, newline).replace(/\r$/, "");
        vm.stdin = newline < 0 ? "" : vm.stdin.slice(newline + 1);
        return ok(some(line));
    });
    def("io.stdin_terminal io.stdout_terminal io.stderr_terminal stdout_terminal", "", () => false);
    def("args", "", () => vm.args);
    def("path", "text", value => new PathValue(value));
    def("path_text", "path", path => ok(path.name));
    def("fs.display", "path", path => path.name);
    def("int_text", "int", n => n.toString());
    def("i64_text", "i64", n => n.toString());
    def("to_i64", "int", n => n > MAX_I64 ? none : some(new Signed(n)));
    def("to_int", "i64", n => n.value < 0n ? none : some(n.value));
    def("parse_i64", "text", s => {
        if (!s.length) return err("cannot parse integer from empty string");
        if (!/^[+-]?[0-9]+$/.test(s)) return err("invalid digit found in string");
        const value = BigInt(s);
        if (value < MIN_I64) return err("number too small to fit in target type");
        if (value > MAX_I64) return err("number too large to fit in target type");
        return ok(new Signed(value));
    });
    def("parse_int", "text", s => {
        const n = parseIntValue(s, 10n);
        if (n.tag === "some") return ok(n.items[0]);
        if (s === "") return err("cannot parse integer from empty string");
        return err(/^\+?[0-9]+$/.test(s) ? "number too large to fit in target type" : "invalid digit found in string");
    });
    def("f32_text", "f32", floatText);
    def("clamp", "f32 f32 f32", (v, lo, hi, at) => {
        if (!(lo <= hi)) throw new Diagnostic(at, "invalid clamp bounds");
        return v < lo ? lo : v > hi ? hi : v;
    });
    def("sqrt", "f32", n => Math.fround(Math.sqrt(n)));
    def("math.from_int", "int", n => Math.fround(Number(n)));
    def("math.real", "int", n => new Double(Number(n)));
    def("math.real_i64", "i64", n => new Double(Number(n.value)));
    def("math.magnitude", "i64", n => n.value < 0n ? -n.value : n.value);
    for (const [name, op] of [["add", "+"], ["sub", "-"], ["mul", "*"], ["div", "/"], ["rem", "%"]]) {
        def("math." + name + "_i64", "i64 i64", (a, b, at) => {
            try { return some(binary(vm, a, op, b, at)); }
            catch (error) { if (error instanceof Diagnostic) return none; throw error; }
        });
    }
    for (const operation of ["div_euclid", "rem_euclid", "floor_multiple"]) {
        def("math." + operation + "_i64", "i64 i64", (lhs, rhs) => {
            const a = lhs.value, b = rhs.value;
            if (b === 0n || (a === MIN_I64 && b === -1n)) return none;
            if (operation === "floor_multiple" && b < 0n) return none;
            const raw = a % b;
            const residue = raw < 0n ? raw + (b < 0n ? -b : b) : raw;
            const result = operation === "rem_euclid" ? residue :
                operation === "div_euclid" ? (a - residue) / b : a - residue;
            return result < MIN_I64 || result > MAX_I64 ? none : some(new Signed(result));
        });
    }
    def("math.widen", "f32", n => new Double(n));
    def("math.narrow", "f64", n => Math.fround(n.value));
    def("math.sqrt64", "f64", n => new Double(Math.sqrt(n.value)));
    def("math.ln64", "f64", n => new Double(Math.log(n.value)));
    def("math.ln_1p64", "f64", n => new Double(Math.log1p(n.value)));
    def("math.exp_m1_64", "f64", n => new Double(Math.expm1(n.value)));
    def("math.clamp64", "f64 f64 f64", (v, lo, hi, at) => {
        if (!(lo.value <= hi.value)) throw new Diagnostic(at, "invalid clamp bounds");
        return v.value < lo.value ? lo : v.value > hi.value ? hi : v;
    });
    def("math.log2_64", "f64", n => new Double(Math.log2(n.value)));
    def("math.log10_64", "f64", n => new Double(Math.log10(n.value)));
    def("math.pow64", "f64 f64", (n, e) => new Double(Math.pow(n.value, e.value)));
    def("math.round64", "f64", n => new Double(Math.sign(n.value) * Math.round(Math.abs(n.value))));
    for (const name of ["floor", "ceil", "sin", "cos", "tan", "asin", "acos", "sinh", "abs", "exp"]) {
        def("math." + name + "64", "f64", n => new Double(Math[name](n.value)));
    }
    def("math.finite64", "f64", n => Number.isFinite(n.value));
    def("math.is_nan64", "f64", n => Number.isNaN(n.value));
    def("math.is_infinite64", "f64", n => Math.abs(n.value) === Infinity);
    def("math.trunc_i64", "f64", n => new Signed(saturate(n.value, MIN_I64, MAX_I64)));
    def("math.saturating_int64", "f64", n => saturate(n.value, 0n, MAX_INT));
    def("math.pi64", "", () => new Double(Math.PI));
    def("math.radians64", "f64", d => new Double(d.value * (Math.PI / 180)));
    def("math.degrees64", "f64", r => new Double(r.value * (180 / Math.PI)));
    def("math.atan2_64", "f64 f64", (y, x) => new Double(Math.atan2(y.value, x.value)));
    def("math.hypot64", "f64 f64", (x, y) => new Double(Math.hypot(x.value, y.value)));
    function checked(n) { return n < 0n || n > MAX_INT ? none : some(n); }
    def("math.checked_add", "int int", (a, b) => checked(a + b));
    def("math.checked_sub", "int int", (a, b) => checked(a - b));
    def("math.checked_mul", "int int", (a, b) => checked(a * b));
    function integerRoot(value) {
        if (value < 2n) return value;
        let root = 1n << BigInt(Math.ceil(value.toString(2).length / 2));
        for (;;) {
            const next = (root + value / root) >> 1n;
            if (next >= root) return root;
            root = next;
        }
    }
    def("math.isqrt", "int", integerRoot);
    def("math.hypot_int", "int int", (x, y) => checked(integerRoot(x * x + y * y)));
    def("math.mul_div", "int int int", (a, b, divisor) => divisor === 0n ? none : checked(a * b / divisor));
    const unsignedFloor = n =>
        Number.isFinite(n.value) ? checked(BigInt(Math.floor(n.value))) : none;
    def("math.floor_int", "f64", unsignedFloor);
    def("math.truncate_u64", "f64", unsignedFloor);
    def("math.integer", "f64", n => Number.isInteger(n.value) ? checked(BigInt(n.value)) : none);
    def("math.sin", "f32", a => Math.fround(Math.sin(a)));
    def("math.cos", "f32", a => Math.fround(Math.cos(a)));
    def("math.atan2", "f32 f32", (y, x) => Math.fround(Math.atan2(y, x)));
    def("math.radians", "f32", d => Math.fround(d * Math.fround(Math.PI / 180)));
    def("math.degrees", "f32", r => Math.fround(r * Math.fround(180 / Math.PI)));
    def("math.hypot", "f32 f32", (x, y) => Math.fround(Math.hypot(x, y)));
    def("math.pi", "", () => Math.fround(Math.PI));
    def("math.ln", "f32", n => Math.fround(Math.log(n)));
    def("math.ln_1p", "f32", n => Math.fround(Math.log1p(n)));
    def("math.exp_m1", "f32", n => Math.fround(Math.expm1(n)));
    for (const name of ["abs", "exp", "ceil", "floor", "tan", "acos", "asin", "log2", "log10"]) {
        def("math." + name, "f32", n => Math.fround(Math[name](n)));
    }
    for (const name of ["min", "max"]) {
        def("math." + name, "f32 f32", (a, b) => Number.isNaN(a) ? b : Number.isNaN(b) ? a : Math[name](a, b));
        def("math." + name + "64", "f64 f64", (a, b) => Number.isNaN(a.value) ? b :
            Number.isNaN(b.value) ? a : new Double(Math[name](a.value, b.value)));
    }
    def("math.pow", "f32 f32", (v, p) => Math.fround(Math.pow(v, p)));
    def("math.signum", "f32", n => Number.isNaN(n) ? n : n < 0 || Object.is(n, -0) ? -1 : 1);
    def("math.finite", "f32", n => Number.isFinite(n));
    def("math.is_nan", "f32", n => Number.isNaN(n));
    def("math.is_infinite", "f32", n => Math.abs(n) === Infinity);
    def("math.round", "f32", n => Math.sign(n) * Math.round(Math.abs(n)));
    def("math.rem_euclid", "f32 f32", (n, base) => {
        const r = Math.fround(n % base);
        return r < 0 ? Math.fround(r + Math.abs(base)) : r;
    });
    def("math.rem_euclid64", "f64 f64", (n, base) => {
        const r = n.value % base.value;
        return new Double(r < 0 ? r + Math.abs(base.value) : r);
    });
    const saturate = (n, low, high) => Number.isNaN(n) ? 0n : n <= Number(low) ? low
        : n >= Number(high) ? high : BigInt(Math.trunc(n));
    def("math.saturating_int", "f32", n => saturate(n, 0n, MAX_INT));
    def("math.saturating_i64", "f32", n => new Signed(saturate(n, MIN_I64, MAX_I64)));
    def("math.from_i64", "i64", n => Math.fround(Number(n.value)));
    def("math.wrapping_add", "int int", (a, b) => (a + b) & MAX_INT);
    def("math.wrapping_sub", "int int", (a, b) => (a - b) & MAX_INT);
    def("math.wrapping_mul", "int int", (a, b) => (a * b) & MAX_INT);
    // Only primitive values escape these shared views. Avoid allocating a new
    // ArrayBuffer for every conversion inside a tensor or audio loop.
    const f32Cell = new Float32Array(1), u32Cell = new Uint32Array(f32Cell.buffer);
    const f64Cell = new Float64Array(1), u64Cell = new BigUint64Array(f64Cell.buffer);
    const singleWord = n => { f32Cell[0] = n; return u32Cell[0]; };
    const asSingle = bits => { u32Cell[0] = bits; return f32Cell[0]; };
    const floatBits = n => BigInt(singleWord(n));
    const doubleBits = n => { f64Cell[0] = n.value; return u64Cell[0]; };
    def("math.bits", "f32", floatBits);
    def("math.bits64", "f64", doubleBits);
    // Reverse magnitude order for negative values, including signed NaNs.
    const floatOrder = (bits, sign) => bits & sign ? ~bits : bits;
    def("math.total_less", "f32 f32", (a, b) =>
        floatOrder(floatBits(a), 0x80000000n) < floatOrder(floatBits(b), 0x80000000n));
    def("math.total_less64", "f64 f64", (a, b) =>
        floatOrder(doubleBits(a), 0x8000000000000000n) < floatOrder(doubleBits(b), 0x8000000000000000n));
    def("math.from_bits", "int", n => asSingle(Number(n & 0xffffffffn)));
    def("math.from_bits64", "int", n => { u64Cell[0] = n; return new Double(f64Cell[0]); });
    def("math.half_bits", "f32", n => {
        const bits = singleWord(n), sign = (bits >>> 16) & 0x8000, word = bits & 0x7fffffff;
        let short = 0;
        if (word > 0x7f800000) short = 0x7e00;
        else if (word >= 0x47800000) short = 0x7c00;
        else if (word >= 0x38800000) short = (word - 0x38000000 + 4095 + ((word >>> 13) & 1)) >>> 13;
        else if (word >= 0x33000000) {
            const shift = 126 - (word >>> 23), fraction = 0x800000 | (word & 0x7fffff);
            short = (fraction + (1 << (shift - 1)) - 1 + ((fraction >>> shift) & 1)) >>> shift;
        }
        return BigInt(sign | short);
    });
    def("math.from_half_bits", "int", n => {
        const word = Number(n & 0xffffn), sign = (word & 0x8000) << 16;
        const fraction = word & 1023, exponent = (word >>> 10) & 31;
        if (exponent === 0) return (sign ? -1 : 1) * fraction * (2 ** -24);
        const biased = exponent === 31 ? 255 : exponent + 112;
        return asSingle(sign | (biased << 23) | (fraction << 13));
    });
    def("math.bfloat_bits", "f32", n => {
        const bits = singleWord(n);
        if ((bits & 0x7fffffff) > 0x7f800000) return BigInt(((bits >>> 16) & 0x8000) | 0x7fc0);
        return BigInt((bits + 0x7fff + ((bits >>> 16) & 1)) >>> 16);
    });
    def("math.from_bfloat_bits", "int", n => asSingle(Number(n & 0xffffn) << 16));
    def("math.i64_bits", "i64", n => BigInt.asUintN(64, n.value));
    def("math.i64_from_bits", "int", n => new Signed(BigInt.asIntN(64, n)));
    for (const width of [16, 32, 64]) {
        def("math.swap_bytes" + width, "int", n => {
            let result = 0n;
            for (let i = 0; i < width; i += 8) {
                result = (result << 8n) | (n & 255n);
                n >>= 8n;
            }
            return result;
        });
    }

    def("some", "*", v => some(v));
    def("none", "", () => none);
    def("ok", "*", v => ok(v));
    def("err", "*", v => err(v));
    function discarded(value, at) {
        // Retain the type of the discarded item without retaining its contents.
        if (!vm.typeHints) return none;
        const known = vm.typeHints.get(value);
        if (known) return vm.emptyOption(at, known);
        const payload = typeVariable();
        typeCheck(vm, value, payload, at);
        return vm.emptyOption(at, payload);
    }
    def("bool_then_some", "bool *", (test, value, at) => test ? some(value) : discarded(value, at));
    def("is_some", "option", v => v.tag === "some");
    def("is_none", "option", v => v.tag === "none");
    def("is_ok", "result", v => v.tag === "ok");
    def("is_err", "result", v => v.tag === "err");
    def("option_unwrap_or", "option *", (v, fallback) => v.tag === "some" ? v.items[0] : fallback);
    def("option_ok_or", "option *", (v, message) => v.tag === "some" ? ok(v.items[0]) : err(message));
    def("option.map", "option fn1", (v, transform, at) =>
        v.tag === "some" ? some(transform(v.items[0])) : vm.emptyOption(at, transform.resultType));
    def("option.and_then", "option fn1", (v, next, at) =>
        v.tag === "some" ? requireType(next(v.items[0]), "option", at) : vm.emptyOption(at, next.resultType?.args[0]));
    def("option.filter", "option fn1", (v, keep, at) =>
        v.tag === "none" || requireType(keep(v.items[0]), "bool", at) ? v : discarded(v.items[0], at));
    // Preserve the type of an absent pair even when just one side is missing.
    // Equality still depends on both payload types.
    function pairType(left, right, at) {
        if (!vm.typeHints) return;
        const args = [left, right].map(v => {
            const known = vm.argumentType(v);
            if (known?.name) return known;
            const item = typeVariable();
            if (v.tag === "some" || v.tag === "ok") typeCheck(vm, v.items[0], item, at);
            return item;
        });
        return {name: TUPLE, args};
    }
    function collected(items, wrapper, at) {
        const payload = vm.argumentType(items)?.args[0];
        const output = [];
        for (const item of items) {
            vm.tick(at);
            requireType(item, wrapper, at);
            if (item.tag === "none" || item.tag === "err") {
                const type = payload || vm.argumentType(item);
                const list = type && {name: "list", args: [type]};
                return item.tag === "none" ? vm.emptyOption(at, list) : skipped(item, list);
            }
            output.push(item.items[0]);
        }
        if (payload) vm.typeHints.set(output, {name: "list", args: [payload]});
        vm.track(output, at);
        return wrapper === "option" ? some(output) : ok(output);
    }
    def("option.collect", "list", (items, at) => collected(items, "option", at));
    def("option.zip", "option option", (a, b, at) =>
        a.tag === "some" && b.tag === "some" ? some(tupleValue([a.items[0], b.items[0]])) :
            vm.emptyOption(at, pairType(a, b, at)));
    def("option.unzip", "option", (v, at) => {
        if (v.tag === "none") {
            const pair = vm.argumentType(v);
            if (pair?.name && (pair.name !== TUPLE || pair.args.length !== 2)) {
                throw new Diagnostic(at, "option.unzip expects an optional pair");
            }
            return tupleValue([0, 1].map(i => vm.emptyOption(at, pair?.args[i])));
        }
        const pair = v.items[0];
        if (kind(pair) !== TUPLE || pair.fields.size !== 2) throw new Diagnostic(at, "option.unzip expects an optional pair");
        return tupleValue([some(pair.fields.get("0")), some(pair.fields.get("1"))]);
    });
    def("option.zip_with", "option option fn2", (a, b, combine, at) =>
        a.tag === "some" && b.tag === "some" ? some(combine(a.items[0], b.items[0])) : vm.emptyOption(at, combine.resultType));
    def("option.is_some_and", "option fn1", (v, test, at) =>
        v.tag === "some" && requireType(test(v.items[0]), "bool", at));
    def("option.is_none_or", "option fn1", (v, test, at) =>
        v.tag === "none" || requireType(test(v.items[0]), "bool", at));
    def("option.or_else", "option fn0", (v, fallback, at) =>
        v.tag === "none" ? requireType(fallback(), "option", at) : v);
    def("option.unwrap_or_else", "option fn0", (v, fallback) => v.tag === "some" ? v.items[0] : fallback());
    def("option.ok_or_else", "option fn0", (v, failure) => v.tag === "some" ? ok(v.items[0]) : err(failure()));
    def("option.flatten", "option", (v, at) => v.tag === "some"
        ? requireType(v.items[0], "option", at) : vm.emptyOption(at, vm.argumentType(v)?.args[0]));
    def("option.transpose", "option", (v, at) => {
        if (v.tag === "none") return ok(vm.emptyOption(at, vm.argumentType(v)?.args[0]));
        const r = requireType(v.items[0], "result", at);
        return r.tag === "ok" ? ok(some(r.items[0])) : err(r.items[0]);
    });
    // A skipped callback can still change the type of the absent branch.
    // Rewrap the payload so the input keeps its original type.
    function skipped(v, output, chained = false) {
        const copy = v.tag === "err" ? err(v.items[0]) : ok(v.items[0]);
        if (vm.typeHints && output) {
            const args = v.tag === "err" ? [output, vm.argumentType(v, 1) || typeVariable()] :
                [vm.argumentType(v) || typeVariable(), output];
            vm.typeHints.set(copy, chained ? output : {name: "result", args});
        }
        return copy;
    }
    def("result.zip", "result result", (a, b, at) =>
        a.tag === "ok" && b.tag === "ok" ? ok(tupleValue([a.items[0], b.items[0]])) :
            skipped(a.tag === "err" ? a : b, pairType(a, b, at)));
    def("result.zip_with", "result result fn2", (a, b, combine) =>
        a.tag === "ok" && b.tag === "ok" ? ok(combine(a.items[0], b.items[0])) :
            skipped(a.tag === "err" ? a : b, combine.resultType));
    def("result.collect", "list", (items, at) => collected(items, "result", at));
    def("result.partition", "list", (items, at) => {
        const values = [], errors = [];
        vm.tick(at, items.length);
        for (const item of items) {
            requireType(item, "result", at);
            (item.tag === "ok" ? values : errors).push(item.items[0]);
        }
        const type = vm.argumentType(items);
        if (type?.args[0]) vm.typeHints.set(values, {name: "list", args: [type.args[0]]});
        if (type?.args[1]) vm.typeHints.set(errors, {name: "list", args: [type.args[1]]});
        return tupleValue([vm.track(values, at), vm.track(errors, at)]);
    });
    def("result.map", "result fn1", (v, transform) =>
        v.tag === "ok" ? ok(transform(v.items[0])) : skipped(v, transform.resultType));
    def("result.map_err", "result fn1", (v, transform) =>
        v.tag === "err" ? err(transform(v.items[0])) : skipped(v, transform.resultType));
    def("result.and_then", "result fn1", (v, next, at) =>
        v.tag === "ok" ? requireType(next(v.items[0]), "result", at) : skipped(v, next.resultType, true));
    def("result.or_else", "result fn1", (v, recover, at) =>
        v.tag === "err" ? requireType(recover(v.items[0]), "result", at) : skipped(v, recover.resultType, true));
    def("result.unwrap_or_else", "result fn1", (v, recover) => v.tag === "err" ? recover(v.items[0]) : v.items[0]);
    def("result.is_ok_and", "result fn1", (v, test, at) =>
        v.tag === "ok" && requireType(test(v.items[0]), "bool", at));
    def("result.is_err_and", "result fn1", (v, test, at) =>
        v.tag === "err" && requireType(test(v.items[0]), "bool", at));
    def("result.ok", "result", v => v.tag === "ok" ? some(v.items[0]) : none);
    def("result.err", "result", v => v.tag === "err" ? some(v.items[0]) : none);
    def("result.flatten", "result", (v, at) => v.tag === "ok" ? requireType(v.items[0], "result", at) : err(v.items[0]));
    def("result.transpose", "result", (v, at) => {
        if (v.tag === "err") return some(err(v.items[0]));
        const o = requireType(v.items[0], "option", at);
        if (o.tag === "some") return some(ok(o.items[0]));
        const item = vm.argumentType(o), error = vm.argumentType(v, 1);
        return vm.emptyOption(at, item && {name: "result", args: error ? [item, error] : [item]});
    });
    def("list_len", "list", items => BigInt(items.length));
    function listItem(items, value, at) {
        return value === undefined ? vm.emptyOption(at, vm.argumentType(items)) : some(value);
    }
    def("list_first", "list", (items, at) => listItem(items, items[0], at));
    def("list_last", "list", (items, at) => listItem(items, items.at(-1), at));
    def("list_is_sorted", "list", (items, at) => {
        checkOrdered(vm, items, at);
        return items.every((item, i) => !i || compare(vm, items[i - 1], item, at) <= 0);
    });
    def("list_get", "list int", (items, index, at) => listItem(items, indexOfSequence(items, index), at));
    def("list_contains", "list *", (items, value, at) => items.some(item => equal(vm, item, value, at)));
    for (const [name, type] of [["list_get_range", "list"], ["text.get_range", "text"], ["bytes.get_range", "bytes"]]) {
        def(name, type + " int option bool", (seq, start, end, inclusive, at) => {
            const stop = end.tag === "some" ? requireType(end.items[0], "int", at) : null;
            if (inclusive && stop === null) return none;
            return opt(sliceOf(seq, start, stop, inclusive));
        });
    }
    def("map_len", "map", entries => BigInt(entries.size));
    def("map_get", "map *", (table, key, at) => {
        const {index, found} = table.locate(vm, key, at);
        return found ? some(table.entries[index][1]) : vm.emptyOption(at, vm.argumentType(table, 1));
    });
    def("map_contains", "map *", (table, key, at) => table.locate(vm, key, at).found);
    def("map_first_key", "map", table => table.size ? some(table.entries[0][0]) : none);
    def("map_last_key", "map", table => table.size ? some(table.entries[table.size - 1][0]) : none);
    def("map_keys", "map", table => table.entries.map(pair => pair[0]));
    def("map_values", "map", table => table.entries.map(pair => pair[1]));
    def("map_iter_keys", "map", entries => new MapView(entries, true));
    def("map_iter_values", "map", entries => new MapView(entries, false));
    def("map_get_before", "map *", (table, end, at) => {
        const {index} = table.locate(vm, end, at);
        return index ? some(table.entries[index - 1][1]) : vm.emptyOption(at, vm.argumentType(table, 1));
    });
    def("set_from", "list", (items, at) => {
        for (const value of items) checkOrdered(vm, value, at);
        vm.allocate(at, items.length * 8);
        const sorted = items.slice().sort((a, b) => compare(vm, a, b, at));
        // The native bulk constructor keeps the last of an equal run.
        // Equal paths can still have different display spellings.
        return new OrderedSet(sorted.filter((v, i) =>
            i + 1 === sorted.length || compare(vm, v, sorted[i + 1], at) !== 0));
    });
    def("set_values", "set", items => items.items);
    def("set_len", "set", items => BigInt(items.items.length));
    def("set_contains", "set *", (items, value, at) => {
        checkOrdered(vm, value, at);
        return items.locate(vm, value, at).found;
    });
    def("set_is_subset", "set set", (a, b, at) => {
        vm.tick(at, a.items.length);
        return a.items.every(v => b.locate(vm, v, at).found);
    });
    def("set_is_disjoint", "set set", (a, b, at) => {
        vm.tick(at, a.items.length);
        return a.items.every(v => !b.locate(vm, v, at).found);
    });
    def("set_union", "set set", (a, b, at) => combineSets(vm, a, b, at, () => true));
    def("set_intersection", "set set", (a, b, at) => combineSets(vm, a, b, at, order => order === 0));
    def("set_difference", "set set", (a, b, at) => combineSets(vm, a, b, at, order => order < 0));
    def("set_symmetric_difference", "set set", (a, b, at) => combineSets(vm, a, b, at, order => order !== 0));

    def("csv_row", "list", (cells, at) => {
        // Check sizes before quoting repeated references to the same long text.
        joinText(cells, ",", at);
        return joinText(cells.map(s => /[",\r\n]/.test(s) ? '"' + s.replaceAll('"', '""') + '"' : s), ",", at);
    });
    def("json_string", "text", s => JSON.stringify(s));
    def("text_join", "list text", joinText);
    segmentBindings(vm, def);
    def("text_contains", "text text", (s, part) => s.includes(part));
    def("text_replace", "text text text", (s, from, to, at) => joinText(Array.from(splitParts(s, from)), to, at));
    def("text.trim", "text", value => value.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, ""));
    def("text.trim_end", "text", value => value.replace(/\p{White_Space}+$/u, ""));
    def("text.lower", "text", value => value.toLowerCase());
    def("text.upper", "text", value => value.toUpperCase());
    def("text.ascii_lower", "text", value => value.replace(/[A-Z]/g, c => c.toLowerCase()));
    def("text.repeat", "text int", (value, count, at) => {
        if (!value.length) return "";
        checkText(value.length * Number(count), at);
        return value.repeat(Number(count));
    });
    def("text.char_count", "text", s => BigInt([...s].length));
    def("text.byte_len", "text", s => BigInt(utf8.encode(s).length));
    def("text.nonspace_count", "text", s => BigInt([...s.replace(/\p{White_Space}/gu, "")].length));
    def("text.starts_with", "text text", (s, prefix) => s.startsWith(prefix));
    def("text.ends_with", "text text", (s, suffix) => s.endsWith(suffix));
    def("text.strip_prefix", "text text", (s, prefix) => s.startsWith(prefix) ? some(s.slice(prefix.length)) : none);
    def("text.strip_suffix", "text text", (s, suffix) => s.endsWith(suffix) ? some(s.slice(0, s.length - suffix.length)) : none);
    def("text.strip_edges", "text text text", (s, prefix, suffix, at) => {
        const end = s.length - suffix.length;
        if (prefix.length > end || !s.startsWith(prefix) || !s.endsWith(suffix)) {
            return err("unexpected string boundaries");
        }
        return ok(vm.track(s.slice(prefix.length, end), at));
    });
    def("text.first_segment", "text text", (s, separator) => {
        const i = s.indexOf(separator);
        return i < 0 ? s : s.slice(0, i);
    });
    def("text.last_segment", "text text", (s, separator) => {
        const i = s.lastIndexOf(separator);
        return i < 0 ? s : s.slice(i + separator.length);
    });
    def("text.split_once", "text text", (s, separator) => {
        const i = s.indexOf(separator);
        return i < 0 ? err("missing separator " + JSON.stringify(separator)) : ok([s.slice(0, i), s.slice(i + separator.length)]);
    });
    def("text.rsplit_once", "text text", (s, separator) => {
        const i = s.lastIndexOf(separator);
        return i < 0 ? none : some(new RecordValue("text.SplitPair",
            [["first", s.slice(0, i)], ["second", s.slice(i + separator.length)]]));
    });
    function offset(s, i) { return i < 0 ? none : some(BigInt(utf8.encode(s.slice(0, i)).length)); }
    def("text.find", "text text", (s, value) => offset(s, s.indexOf(value)));
    def("text.rfind", "text text", (s, value) => offset(s, s.lastIndexOf(value)));
    def("text.parse_u64", "text", s => parseIntValue(s, 10n));
    def("text.parse_radix", "text int", parseIntValue);
    def("text.radix", "int int int bool", (value, base, width, upper, at) => {
        if (base < 2n || base > 36n || width > 4096n) return err("expected a base from 2 to 36 and a width up to 4096");
        const digits = value.toString(Number(base)).padStart(Number(width), "0");
        return ok(vm.track(upper ? digits.toUpperCase() : digits, at));
    });
    def("text.from_codepoint", "int", n => {
        const ch = unicodeScalar(n);
        return ch === null ? none : some(ch);
    });
    def("text.codepoint", "text", s => [...s].length === 1 ? some(BigInt(s.codePointAt(0))) : none);
    // A scalar index addresses a complete character, even when the JS
    // string uses a surrogate pair. Use -1 only for an invalid boundary.
    function boundary(value, index) {
        if (index > BigInt(value.length)) return -1;
        const n = Number(index);
        let position = 0, i = 0;
        for (const ch of value) {
            if (position === n) break;
            position++;
            i += ch.length;
        }
        return position === n ? i : -1;
    }
    def("text.char_offset", "text int", (value, index) => offset(value, boundary(value, index)));
    def("text.char_index", "text int", (value, byte) => {
        const bytes = utf8.encode(value);
        if (byte > BigInt(bytes.length)) return none;
        const end = Number(byte);
        if (end < bytes.length && (bytes[end] & 0xc0) === 0x80) return none;
        let n = 0;
        for (let i = 0; i < end; i++) if ((bytes[i] & 0xc0) !== 0x80) n++;
        return some(BigInt(n));
    });
    def("text.char_at", "text int", (value, index) => {
        const ch = value.codePointAt(boundary(value, index));
        return ch === undefined ? none : some(String.fromCodePoint(ch));
    });
    def("text.slice_chars", "text int int", (value, start, end) => {
        const a = boundary(value, start), b = boundary(value, end);
        return a < 0 || b < a ? none : some(value.slice(a, b));
    });
    def("text.replace_chars", "text int int text", (value, start, end, replacement, at) => {
        const a = boundary(value, start), b = boundary(value, end);
        if (a < 0 || b < a) return none;
        return some(joinText([value.slice(0, a), replacement, value.slice(b)], "", at));
    });
    def("text.split_at_char", "text int", (value, index) => {
        const at = boundary(value, index);
        return at < 0 ? none : some(new RecordValue("text.SplitPair",
            [["first", value.slice(0, at)], ["second", value.slice(at)]]));
    });
    def("text.take_chars", "text int", (value, count) => {
        const at = boundary(value, count);
        return at < 0 ? value : value.slice(0, at);
    });
    def("text.drop_chars", "text int", (value, count) => {
        const at = boundary(value, count);
        return at < 0 ? "" : value.slice(at);
    });
    def("text.ellipsize", "text int text", (value, width, marker, at) => {
        const stop = boundary(value, width);
        if (stop < 0 || stop === value.length) return value;
        const cut = boundary(marker, width);
        if (cut >= 0) return marker.slice(0, cut);
        const keep = boundary(value, width - BigInt([...marker].length));
        return joinText([value.slice(0, keep), marker], "", at);
    });
    def("text.has_control", "text", value => /\p{Cc}/u.test(value));
    def("text.has_control_except", "text text", (value, allowed) => {
        const controls = new Set();
        for (const ch of allowed) if (/\p{Cc}/u.test(ch)) controls.add(ch);
        for (const ch of value) if (/\p{Cc}/u.test(ch) && !controls.has(ch)) return true;
        return false;
    });
    def("text.from_codepoints", "list", (items, at) => {
        const chars = [];
        for (const value of items) {
            const ch = unicodeScalar(requireType(value, "int", at));
            if (ch === null) return none;
            chars.push(ch);
        }
        return some(joinText(chars, "", at));
    });
    def("text.is_whitespace", "int", n => /\p{White_Space}/u.test(unicodeScalar(n) ?? ""));
    def("text.is_alphanumeric", "int", n => /[\p{Alphabetic}\p{Number}]/u.test(unicodeScalar(n) ?? ""));
    def("text.ascii_digits", "text", s => !/[^0-9]/.test(s));
    def("text.ascii_hex", "text", s => !/[^0-9a-fA-F]/.test(s));
    def("byte_at", "bytes int", (bytes, index) => indexOfSequence(bytes, index) ?? 256n);
    def("whitespace_width", "bytes int", (bytes, index) => {
        if (index >= bytes.length) return 0n;
        const offset = Number(index), first = bytes[offset];
        if (first < 128) return first === 32 || (first >= 9 && first <= 13) ? 1n : 0n;
        if (first < 0xc2 || first > 0xf4) return 0n;
        const width = first < 0xe0 ? 2 : first < 0xf0 ? 3 : 4;
        // Decode only the candidate scalar. Malformed neighbors don't matter.
        try {
            const ch = decode.decode(bytes.subarray(offset, offset + width));
            return /^\p{White_Space}$/u.test(ch) ? BigInt(width) : 0n;
        } catch { return 0n; }
    });
    def("bytes.len", "bytes", bytes => BigInt(bytes.length));
    def("bytes.utf8_lossy", "bytes", bytes => new TextDecoder("utf-8", {ignoreBOM: true}).decode(bytes));
    def("bytes.join", "list bytes", (parts, separator, at) => {
        const size = parts.reduce((n, p) => n + requireType(p, "bytes", at).length, 0) +
            separator.length * Math.max(0, parts.length - 1);
        checkText(size, at);
        const data = new Uint8Array(size);
        let offset = 0;
        parts.forEach((part, i) => {
            if (i) { data.set(separator, offset); offset += separator.length; }
            data.set(part, offset);
            offset += part.length;
        });
        return data;
    });
    def("bytes.get", "bytes int", (bytes, index) => opt(indexOfSequence(bytes, index)));
    def("bytes.index", "bytes int", (bytes, index, at) => {
        if (index >= bytes.length) throw new Diagnostic(at, "byte index out of bounds");
        return BigInt(bytes[Number(index)]);
    });
    def("bytes.index_range", "bytes int option bool", (bytes, start, end, inclusive, at) => {
        const stop = end.tag === "some" ? requireType(end.items[0], "int", at) : null;
        const value = inclusive && stop === null ? undefined : sliceOf(bytes, start, stop, inclusive);
        if (!value) throw new Diagnostic(at, "byte range out of bounds");
        return value;
    });
    def("bytes.starts_with", "bytes bytes", (data, prefix) =>
        prefix.length <= data.length && prefix.every((x, i) => data[i] === x));
    def("bytes.ends_with", "bytes bytes", (data, suffix) =>
        suffix.length <= data.length && suffix.every((x, i) => data[data.length - suffix.length + i] === x));
    def("bytes.option_in_set", "option bytes", (value, set, at) =>
        value.tag === "some" && set.includes(Number(requireType(value.items[0], "int", at))));
    def("bytes.find_byte", "bytes int int", (data, start, value) => {
        if (start >= data.length || value > 255n) return none;
        const pos = data.indexOf(Number(value), Number(start));
        return pos < 0 ? none : some(BigInt(pos));
    });
    def("bytes.find_not", "bytes int int", (data, start, value) => {
        if (value > 255n) return none;
        let pos = Number(start);
        while (pos < data.length && data[pos] === Number(value)) pos++;
        return pos < data.length ? some(BigInt(pos)) : none;
    });
    def("bytes.contains", "bytes int", (bytes, value) => bytes.includes(Number(value)));
    def("bytes.from_octets", "list", (values, at) => values.some(v => requireType(v, "int", at) > 255n)
        ? none : some(Uint8Array.from(values, Number)));
    def("bytes.concat", "bytes bytes", (a, b, at) => {
        checkText(a.length + b.length, at);
        const data = new Uint8Array(a.length + b.length);
        data.set(a); data.set(b, a.length);
        return data;
    });
    def("bytes.valid_utf8", "bytes", bytes => {
        try { decode.decode(bytes); return true; } catch { return false; }
    });
    def("encoding.bytes", "text", s => utf8.encode(s));
    def("encoding.text", "bytes", bytes => {
        try { return ok(decode.decode(bytes)); } catch { return err("invalid UTF-8"); }
    });
    def("encoding.decode_utf16", "bytes bool int", (bytes, little, limit, at) => {
        if (bytes.length % 2 || bytes.length / 2 > limit) return none;
        let text;
        try {
            // An initial U+FEFF is data. The caller selects the byte order.
            text = new TextDecoder(little ? "utf-16le" : "utf-16be", {fatal: true, ignoreBOM: true}).decode(bytes);
        } catch { return none; }
        return utf8.encode(text).length > limit ? none : some(vm.track(text, at));
    });
    def("encoding.u64_le", "int", value => {
        const out = new Uint8Array(8);
        new DataView(out.buffer).setBigUint64(0, value, true);
        return out;
    });
    for (const order of ["le", "be"]) {
        const little = order === "le";
        def("encoding.uint_" + order, "int int", (value, width, at) => {
            if (width < 1n || width > 8n) return err("integer width must be 1 to 8 bytes");
            if (value >> (width * 8n)) return err("integer does not fit the requested width");
            const out = new Uint8Array(Number(width));
            for (let i = 0; i < out.length; i++) {
                out[little ? i : out.length - 1 - i] = Number(value & 255n);
                value >>= 8n;
            }
            return ok(vm.track(out, at));
        });
        def("encoding.read_uint_" + order, "bytes int int", (data, offset, width) => {
            if (width < 1n || width > 8n || offset + width > data.length) return none;
            const start = Number(offset), n = Number(width);
            let value = 0n;
            for (let i = 0; i < n; i++)
                value = (value << 8n) | BigInt(data[start + (little ? n - 1 - i : i)]);
            return some(value);
        });
    }
    const hex = bytes => Array.from(bytes, byte => byte.toString(16).padStart(2, "0")).join("");
    def("encoding.hex", "bytes", hex);
    def("encoding.hex_int", "int", value => value.toString(16));
    def("encoding.hex_upper", "bytes", bytes => hex(bytes).toUpperCase());
    def("encoding.unhex", "text", s => {
        if (utf8.encode(s).length % 2) return err("hex value had odd length");
        if (/[^0-9a-fA-F]/.test(s)) return err("invalid hex digit");
        return ok(Uint8Array.from(s.match(/../g) || [], pair => parseInt(pair, 16)));
    });
    def("csv.row", "list", (cells, at) => cells.length === 1 && cells[0] === "" ?
        '""' : ops.get("csv_row")([cells], at));
    sequenceBindings(vm, def);
    lanternBindings(vm, def);
    gameBindings(vm, def);
    fontBindings(vm, def);
    sdkBindings(vm, def);
    return ops;
}
