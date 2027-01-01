const ORDERED_SCALARS = new Set(["int", "i64", ...SMALL_INTEGERS, "bool", "text", "bytes", "unit", "path"]);
function checkOrderedType(type, at) {
    if (type.name === null) return; // An empty generic collection has no key to check yet.
    if (type.name === "array") {
        checkOrderedType(type.args[0], at);
    } else if ([TUPLE, "option", "result", "list", "set"].includes(type.name)) {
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
    } else if (type === "option" || type === "result" || Array.isArray(value)) {
        for (const item of Array.isArray(value) ? value : value.items) checkOrdered(vm, item, at);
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
    if (value instanceof SingleNaN || Number.isNaN(value)) return "NaN";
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
    for (const type of [...SMALL_INTEGERS, "i64", "int"]) {
        def("to_" + type, "*", (value, at) => {
            const n = value instanceof FixedInteger ? value.value : requireType(value, "int", at);
            if (type === "int") return n < 0n || n > MAX_INT ? none : some(n);
            if (type === "i64") return n < MIN_I64 || n > MAX_I64 ? none : some(new Signed(n));
            const bits = Number(type.slice(1));
            const narrowed = type[0] === "i" ? BigInt.asIntN(bits, n) : BigInt.asUintN(bits, n);
            return n === narrowed ? some(new FixedInteger(n, at, type)) : none;
        });
    }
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
    def("math.from_int", "int", n => vm.wasm.math_from_int(n));
    def("math.real", "int", n => new Double(Number(n)));
    def("math.real_i64", "i64", n => new Double(Number(n.value)));
    // i64 results arrive as signed BigInts, including unsigned RustV words.
    const mathWord = value => BigInt.asUintN(64, value);
    const mathOption = present => present ? some(mathWord(vm.wasm.math_value())) : none;
    def("math.magnitude", "i64", n => mathWord(vm.wasm.math_magnitude(n.value)));
    def("math.floor_multiple_i64", "i64 i64", (n, step) =>
        vm.wasm.math_floor_multiple_i64(n.value, step.value) ? some(new Signed(vm.wasm.math_value())) : none);
    for (const op of ["add", "sub", "mul", "div", "rem", "div_euclid", "rem_euclid"]) {
        def("math." + op + "_i64", "i64 i64", (a, b) =>
            vm.wasm["math_" + op + "_i64"](a.value, b.value) ? some(new Signed(vm.wasm.math_value())) : none);
    }
    def("math.widen", "f32", n => new Double(n));
    def("math.narrow", "f64", n => Math.fround(n.value));
    def("math.sqrt64", "f64", n => new Double(vm.wasm.math_sqrt64(n.value)));
    def("math.ln64", "f64", n => new Double(vm.wasm.math_ln64(n.value)));
    def("math.ln_1p64", "f64", n => new Double(vm.wasm.math_ln_1p64(n.value)));
    def("math.exp64", "f64", n => new Double(vm.wasm.math_exp64(n.value)));
    def("math.sinh64", "f64", n => new Double(vm.wasm.math_sinh64(n.value)));
    def("math.exp_m1_64", "f64", n => new Double(vm.wasm.math_exp_m1_64(n.value)));
    def("math.clamp64", "f64 f64 f64", (v, lo, hi, at) => {
        if (!(lo.value <= hi.value)) throw new Diagnostic(at, "invalid clamp bounds");
        return new Double(vm.wasm.math_clamp64(v.value, lo.value, hi.value));
    });
    def("math.log2_64", "f64", n => new Double(vm.wasm.math_log2_64(n.value)));
    def("math.log10_64", "f64", n => new Double(vm.wasm.math_log10_64(n.value)));
    def("math.pow64", "f64 f64", (n, e) => new Double(vm.wasm.math_pow64(n.value, e.value)));
    def("math.trunc_i64", "f64", n => new Signed(saturate(n.value, MIN_I64, MAX_I64)));
    def("math.saturating_int64", "f64", n => saturate(n.value, 0n, MAX_INT));
    def("math.atan2_64", "f64 f64", (y, x) => new Double(vm.wasm.math_atan2_64(y.value, x.value)));
    def("math.hypot64", "f64 f64", (x, y) => new Double(vm.wasm.math_hypot64(x.value, y.value)));
    // Dispatch to the same generic implementation as the native SDK.
    // Width carries the sign. Counts and data remain 64-bit BigInts.
    function integerMath(name, x, y, at) {
        const fixed = x instanceof FixedInteger;
        const width = fixed ? (x.type[0] === "i" ? -x.bits : x.bits) : 64;
        const left = fixed ? x.value : requireType(x, "int", at);
        const right = y instanceof FixedInteger ? y.value : y;
        const make = v => fixed ? x.with(x.wrap(v), at) : mathWord(v);
        const result = vm.wasm["math_" + name](width, left, right);
        if (name.startsWith("checked_")) return result ? some(make(vm.wasm.math_value())) : none;
        if (name.startsWith("overflowing_")) return tupleValue([make(vm.wasm.math_value()), Boolean(result)]);
        if (name === "abs_diff" || name.startsWith("count_") || name.endsWith("_zeros")) return mathWord(result);
        return make(result);
    }
    function sameWidth(name) {
        def("math." + name, "* *", (x, y, at) => {
            requireType(y, kind(x), at);
            return integerMath(name, x, y, at);
        });
    }
    for (const op of ["add", "sub", "mul"]) {
        for (const mode of ["checked", "wrapping", "saturating", "overflowing"]) sameWidth(mode + "_" + op);
    }
    for (const op of ["abs_diff", "checked_div", "checked_rem", "checked_div_euclid", "checked_rem_euclid"]) {
        sameWidth(op);
    }
    for (const op of ["checked_shl", "checked_shr", "rotate_left", "rotate_right"]) {
        def("math." + op, "* int", (x, count, at) => integerMath(op, x, count, at));
    }
    for (const op of ["count_ones", "count_zeros", "leading_zeros", "trailing_zeros", "reverse_bits", "swap_bytes64"]) {
        def("math." + op, "*", (x, at) => integerMath(op, x, 0n, at));
    }
    def("math.isqrt", "int", n => vm.wasm.math_isqrt(n));
    def("math.hypot_int", "int int", (x, y) => mathOption(vm.wasm.math_hypot_int(x, y)));
    def("math.mul_high", "int int", (a, b) => mathWord(vm.wasm.math_mul_high(a, b)));
    def("math.mul_div", "int int int", (a, b, divisor) => mathOption(vm.wasm.math_mul_div(a, b, divisor)));
    for (const name of ["floor_int", "truncate_u64", "integer"]) {
        def("math." + name, "f64", n => mathOption(vm.wasm["math_" + name](n.value)));
    }
    def("math.pi", "", () => vm.wasm.math_pi());
    def("math.pi64", "", () => new Double(vm.wasm.math_pi64()));
    for (const name of ["abs", "radians", "degrees", "floor", "ceil", "round"]) {
        def("math." + name, "f32", n => vm.wasm["math_" + name](n));
        def("math." + name + "64", "f64", n => new Double(vm.wasm["math_" + name + "64"](n.value)));
    }
    for (const name of ["finite", "is_nan", "is_infinite"]) {
        def("math." + name, "f32", n => Boolean(vm.wasm["math_" + name](n)));
        def("math." + name + "64", "f64", n => Boolean(vm.wasm["math_" + name + "64"](n.value)));
    }
    def("math.atan2", "f32 f32", (y, x) => vm.wasm.math_atan2(y, x));
    def("math.hypot", "f32 f32", (x, y) => vm.wasm.math_hypot(x, y));
    def("math.log2", "f32", n => vm.wasm.math_log2(n));
    def("math.log10", "f32", n => vm.wasm.math_log10(n));
    def("math.ln", "f32", n => vm.wasm.math_ln(n));
    def("math.ln_1p", "f32", n => vm.wasm.math_ln_1p(n));
    def("math.exp", "f32", n => vm.wasm.math_exp(n));
    def("math.exp_m1", "f32", n => vm.wasm.math_exp_m1(n));
    def("math.sin_cos", "f32", n =>
        tupleValue([vm.wasm.math_sin_cos(n), vm.wasm.math_second_component()]));
    def("math.sin_cos64", "f64", n =>
        tupleValue([new Double(vm.wasm.math_sin_cos64(n.value)), new Double(vm.wasm.math_second_component())]));
    for (const name of ["sin", "cos", "tan", "asin", "acos"]) {
        def("math." + name, "f32", n => vm.wasm["math_" + name](n));
        def("math." + name + "64", "f64", n => new Double(vm.wasm["math_" + name + "64"](n.value)));
    }
    for (const name of ["min", "max"]) {
        def("math." + name, "f32 f32", (a, b) => vm.wasm["math_" + name](a, b));
        def("math." + name + "64", "f64 f64", (a, b) =>
            new Double(vm.wasm["math_" + name + "64"](a.value, b.value)));
    }
    def("math.pow", "f32 f32", (v, p) => vm.wasm.math_pow(v, p));
    def("math.signum", "f32", n => vm.wasm.math_signum(n));
    def("math.rem_euclid", "f32 f32", (n, base) => {
        const r = Math.fround(n % base);
        return r < 0 ? Math.fround(r + Math.abs(base)) : r;
    });
    def("math.rem_euclid64", "f64 f64", (n, base) => {
        const r = n.value % base.value;
        return new Double(r < 0 ? r + Math.abs(base.value) : r);
    });
    const saturate = (n, low, high) => n instanceof SingleNaN || Number.isNaN(n) ? 0n : n <= Number(low) ? low
        : n >= Number(high) ? high : BigInt(Math.trunc(n));
    def("math.saturating_int", "f32", n => saturate(n, 0n, MAX_INT));
    def("math.saturating_i64", "f32", n => new Signed(saturate(n, MIN_I64, MAX_I64)));
    def("math.from_i64", "i64", n => vm.wasm.math_from_i64(n.value));
    // Only values escape these shared views. Avoid allocating a new
    // ArrayBuffer for every conversion inside a tensor or audio loop.
    const f32Cell = new Float32Array(1), u32Cell = new Uint32Array(f32Cell.buffer);
    const f64Cell = new Float64Array(1), u64Cell = new BigUint64Array(f64Cell.buffer);
    const singleWord = n => {
        if (n instanceof SingleNaN) return n.word;
        f32Cell[0] = n;
        return u32Cell[0];
    };
    const asSingle = bits => {
        u32Cell[0] = bits;
        const n = f32Cell[0];
        return Number.isNaN(n) ? new SingleNaN(bits) : n;
    };
    const floatBits = n => BigInt(singleWord(n));
    const doubleBits = n => {
        if (n.word !== undefined) return n.word;
        f64Cell[0] = n.value;
        return u64Cell[0];
    };
    const asDouble = bits => {
        u64Cell[0] = bits;
        const result = new Double(f64Cell[0]);
        if (Number.isNaN(result.value)) result.word = bits;
        return result;
    };
    const width = name => {
        if (name === "int" || name === "i64" || name === "f64") return 64;
        if (name === "f32") return 32;
        return SMALL_INTEGERS.includes(name) ? Number(name.slice(1)) : 0;
    };
    def("bit_cast", "*", (input, at, output) => {
        const to = output?.name, from = kind(input), bits = width(to);
        if (!bits) throw new Diagnostic(at, "bit_cast needs a concrete integer or float destination");
        if (!width(from)) throw new Diagnostic(at, "bit_cast needs an integer or float with a known width");
        if (bits !== width(from)) throw new Diagnostic(at, "bit_cast needs equal widths, found " + from + " and " + to);
        const word = from === "f32" ? floatBits(input) : from === "f64" ? doubleBits(input)
            : from === "int" ? input : BigInt.asUintN(bits, input.value);
        if (to === "int") return word;
        if (to === "f32") return asSingle(Number(word));
        if (to === "f64") return asDouble(word);
        const value = to[0] === "i" ? BigInt.asIntN(bits, word) : word;
        return to === "i64" ? new Signed(value, at) : new FixedInteger(value, at, to);
    }, undefined, true);
    def("math.bits", "f32", floatBits);
    def("math.bits64", "f64", doubleBits);
    def("math.total_less", "f32 f32", (a, b) => Boolean(vm.wasm.math_total_less(singleWord(a), singleWord(b))));
    def("math.total_less64", "f64 f64", (a, b) => Boolean(vm.wasm.math_total_less64(doubleBits(a), doubleBits(b))));
    def("math.from_bits", "int", n => asSingle(Number(n & 0xffffffffn)));
    def("math.from_bits64", "int", asDouble);
    def("math.half_bits", "f32", n => vm.wasm.math_half_bits(singleWord(n)));
    def("math.from_half_bits", "int", n => asSingle(vm.wasm.math_from_half_bits(n) >>> 0));
    def("math.bfloat_bits", "f32", n => vm.wasm.math_bfloat_bits(singleWord(n)));
    def("math.from_bfloat_bits", "int", n => asSingle(vm.wasm.math_from_bfloat_bits(n) >>> 0));
    def("math.i64_bits", "i64", n => BigInt.asUintN(64, n.value));
    def("math.i64_from_bits", "int", n => new Signed(BigInt.asIntN(64, n)));
    def("math.swap_bytes16", "int", n => vm.wasm.math_swap_bytes16(n));
    def("math.swap_bytes32", "int", n => vm.wasm.math_swap_bytes32(n));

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
    def("list_len", "list", items => BigInt(items.length));
    def("array_len", "array", items => BigInt(items.length));
    def("array_get", "array int", (items, index, at) => listItem(items, indexOfSequence(items, index), at));
    def("array_to_list", "array", (items, at) => {
        vm.tick(at, items.length);
        return Array.from(items);
    });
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
    def("text.repeat", "text int", (value, count, at) => {
        if (!value.length) return "";
        checkText(value.length * Number(count), at);
        return value.repeat(Number(count));
    });
    def("text.byte_len", "text", s => BigInt(utf8.encode(s).length));
    def("text.starts_with", "text text", (s, prefix) => s.startsWith(prefix));
    def("text.ends_with", "text text", (s, suffix) => s.endsWith(suffix));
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
    def("bytes.zeroed", "int", (size, at) => {
        checkText(Number(size), at);
        return new Uint8Array(Number(size));
    });
    def("bytes.len", "bytes", bytes => BigInt(bytes.length));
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
    def("encoding.bytes", "text", s => utf8.encode(s));
    def("encoding.text", "bytes", bytes => {
        try { return ok(decode.decode(bytes)); } catch { return err("invalid UTF-8"); }
    });
    lanternBindings(vm, def);
    gameBindings(vm, def);
    fontBindings(vm, def);
    sdkBindings(vm, def);
    return ops;
}
