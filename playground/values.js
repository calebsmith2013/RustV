// Values are immutable between expressions, except for explicit SDK handles.
// Assignment rebuilds just the affected field path, like a RustV record copy.
class Double { constructor(number) { this.value = number; } }
function unicodeScalar(n) {
    return n > 0x10ffffn || (n >= 0xd800n && n <= 0xdfffn)
        ? null : String.fromCodePoint(Number(n));
}
const MIN_I64 = -(1n << 63n);
const MAX_I64 = (1n << 63n) - 1n;
class Signed {
    constructor(number, at) {
        if (number < MIN_I64 || number > MAX_I64) throw new Diagnostic(at, "i64 overflow");
        this.value = number;
    }
    toString() { return String(this.value); }
}
// Keep the original spelling for display and serialization. Native Linux
// paths compare by components: root, leading ".", "..", then normal names.
// Resolving ".." would require filesystem information we don't have.
class PathValue {
    constructor(name) { this.name = name; }
    components(vm, at) {
        if (!this.parts) {
            vm.tick(at, 1 + Math.floor(this.name.length / 64));
            const parts = this.name.startsWith("/") ? ["/"] : [];
            for (const part of this.name.matchAll(/[^/]+/g)) {
                if (part[0] !== "." || part.index === 0) parts.push(part[0]);
            }
            vm.allocate(at, this.name.length + 8 * parts.length);
            this.parts = parts;
        }
        return this.parts;
    }
}
function comparePaths(vm, a, b, at) {
    if (a.name === b.name) return 0;
    const left = a.components(vm, at), right = b.components(vm, at);
    const rank = s => s === "/" ? 0 : s === "." ? 1 : s === ".." ? 2 : 3;
    for (let i = 0; i < Math.min(left.length, right.length); i++) {
        const order = rank(left[i]) - rank(right[i]) || compare(vm, left[i], right[i], at);
        if (order) return order;
    }
    return left.length - right.length;
}
class MapView {
    constructor(table, keys) {
        this.table = table;
        this.keys = keys;
    }
}

// A native BTreeMap compares by value, including separately allocated
// composite keys. Keep ordered snapshots here too. On a miss the returned
// index is the insertion point or one past the requested predecessor.
function locate(vm, items, value, at, pairs) {
    let lo = 0, hi = items.length;
    while (lo < hi) {
        const mid = (lo + hi) >>> 1;
        const order = compare(vm, pairs ? items[mid][0] : items[mid], value, at);
        if (order < 0) lo = mid + 1;
        else if (order > 0) hi = mid;
        else return {index: mid, found: true};
    }
    return {index: lo, found: false};
}
class OrderedMap {
    constructor(entries = []) { this.entries = entries; }
    get size() { return this.entries.length; }
    [Symbol.iterator]() { return this.entries[Symbol.iterator](); }
    locate(vm, key, at) {
        checkOrdered(vm, key, at);
        return locate(vm, this.entries, key, at, true);
    }
}
class OrderedSet {
    constructor(items = []) { this.items = items; }
    locate(vm, value, at) {
        return locate(vm, this.items, value, at, false);
    }
}
class RecordValue {
    constructor(name, fields, device) { this.name = name; this.fields = new Map(fields); this.device = device; }
    with(field, value) {
        const copy = new RecordValue(this.name, this.fields, this.device);
        if (this.schema) copy.schema = this.schema;
        copy.fields.set(field, value);
        return copy;
    }
}
// Tuples share record updates and equality. The internal name cannot shadow
// a source declaration, and positions are always stored in numeric order.
const TUPLE = "(tuple)";
function tupleValue(items) {
    return new RecordValue(TUPLE, items.map((value, i) => [String(i), value]));
}
function tupleSize(n) {
    return n + (n === 1 ? " field" : " fields");
}
class Variant {
    constructor(tag, items = [], fields = []) {
        this.tag = tag;
        this.items = items;
        this.fields = new Map(fields);
    }
}
const none = new Variant("none");
const some = value => new Variant("some", [value]);
const opt = value => value === undefined ? none : some(value);
const ok = value => new Variant("ok", [value]);
const err = value => new Variant("err", [value]);

function kind(value) {
    if (value === null) return "unit";
    if (value instanceof SegmentView) return value.type;
    if (value instanceof PathValue) return "path";
    if (value instanceof Double) return "f64";
    if (value instanceof Signed) return "i64";
    if (typeof value === "number") return "f32";
    if (typeof value === "bigint") return "int";
    if (typeof value === "string") return "text";
    if (typeof value === "boolean") return "bool";
    if (value instanceof RecordValue) return value.name;
    if (value instanceof Variant) {
        if (["some", "none"].includes(value.tag)) return "option";
        if (["ok", "err"].includes(value.tag)) return "result";
        return value.tag.split("::")[0];
    }
    if (Array.isArray(value)) return "list";
    if (value instanceof OrderedSet) return "set";
    if (value instanceof MapView) return value.keys ? "map_key_view" : "map_value_view";
    if (value instanceof OrderedMap) return "map";
    if (value instanceof Map) return "fields";
    if (value instanceof Uint8Array) return "bytes";
    if (value instanceof CanvasFrame) return "lantern.Frame";
    if (value instanceof SdkValue) return value.type;
    if (value instanceof Sprite) return "lantern.Sprite";
    throw new Error("unsupported value");
}

function requireType(value, type, at) {
    if (kind(value) !== type) throw new Diagnostic(at, "expected " + type + ", received " + kind(value));
    return value;
}

// Bind each parameter once per call. Empty collections and absent variants
// can leave their inner types open until a later argument or the return.
function typeVariable(bound = []) {
    return {name: null, args: [], bound};
}

function requireEquality(vm, name, at) {
    if (vm.program.noEquality.has(name)) {
        throw new Diagnostic(at, traceLabel(name) + " needs an eq or copy declaration for equality");
    }
}

// A container can have a known element type even when empty.
function checkEqualityType(vm, type, at) {
    if (!type?.name) return;
    vm.tick(at);
    requireEquality(vm, type.name, at);
    for (const arg of type.args) checkEqualityType(vm, arg, at);
}

function typeCheck(vm, value, type, at) {
    if (type.name === null) {
        type.name = kind(value);
        const count = type.name === TUPLE ? value.fields.size :
            ["map", "result", "map_key_view", "map_value_view"].includes(type.name) ? 2 :
            ["list", "set", "option"].includes(type.name) ? 1 : value?.schema?.generics.length || 0;
        type.args = Array.from({length: count}, () => typeVariable(type.bound));
    }
    const owner = type.prefix && sdkLibrary(type.prefix);
    const local = owner && (owner.records.has(type.name) || owner.enumNames.has(type.name));
    requireType(value, local ? type.prefix + "." + type.name : type.name, at);
    if (type.bound?.includes("ord") && ![TUPLE, "option", "result", "list", "set"].includes(type.name) &&
        !ORDERED_SCALARS.has(type.name)) {
        throw new Diagnostic(at, "expected a totally ordered type, received " + type.name);
    }
    if (type.bound?.includes("eq")) requireEquality(vm, type.name, at);
    if (type.bound?.includes("json") && !vm.program.jsonRecords.has(type.name) &&
        !["unit", "text", "bool", "int", "i64", "f32", "f64", "bytes", "path",
          TUPLE, "list", "set", "map", "option", "result", "json.Value"].includes(type.name)) {
        throw new Diagnostic(at, "expected a JSON-compatible type. Use `json struct` for a record or `T: json` for a type parameter");
    }
    if (vm.typeHints && type.args?.length && value !== none &&
        (value instanceof Variant || Array.isArray(value) || value instanceof OrderedMap || type.name === TUPLE)) {
        const known = vm.typeHints.get(value);
        if (!known && type.args.some(arg => arg.name)) vm.typeHints.set(value, type);
        if (known) {
            for (let i = 0; i < type.args.length; i++) {
                if (type.args[i].bound?.includes("eq")) checkEqualityType(vm, known.args[i], at);
            }
        }
    }
    if (type.bound?.length && !["int", "i64", "f32", "f64"].includes(type.name)) {
        if (type.bound.includes("number")) {
            throw new Diagnostic(at, "the `number` bound requires int, i64, f32 or f64");
        }
        if (type.bound.includes("add") && type.name !== "text") {
            throw new Diagnostic(at, "the `add` bound requires text or numbers");
        }
        if (type.bound.includes("show") && type.name !== "text" && type.name !== "bool") {
            throw new Diagnostic(at, "interpolation requires text, a number or a boolean");
        }
    }
    // The same field can be reached through a constructor, a type annotation,
    // a generic parameter or a mutable binding. Resolve it against the expected
    // arguments on each check. An empty variant carries no evidence about T.
    if (type.name === TUPLE) {
        if (type.args.length !== value.fields.size) {
            throw new Diagnostic(at, "expected a tuple with " + tupleSize(type.args.length) + ", received " + value.fields.size);
        }
        type.args.forEach((field, i) => typeCheck(vm, value.fields.get(String(i)), field, at));
    }
    if (value?.schema) {
        const {generics, fields} = value.schema;
        if (type.args.length !== generics.length) {
            const count = generics.length;
            throw new Diagnostic(at, type.name + " expects " + count + " type argument" + (count === 1 ? "" : "s"));
        }
        const scope = new Scope(undefined, generics, type.args);
        vm.tick(at, fields.length);
        fields.forEach(({name, type}, i) => {
            const item = name === undefined ? value.items[i] : value.fields.get(name);
            typeCheck(vm, item, scope.resolve(type), at);
        });
    }
    if (type.name === "list" || type.name === "set") {
        if (type.name === "set") {
            checkOrderedType(type.args[0], at);
            value = value.items;
        }
        // Reading a board cell can cross several generic function boundaries.
        // Once a nonempty list has been checked throughout, one scalar still
        // resolves the type variable and tests the current caller's bounds.
        // Nested values need a full check (an empty variant can hide its type).
        if (vm.checkedScalarLists.has(value)) {
            vm.tick(at);
            typeCheck(vm, value[0], type.args[0], at);
            return;
        }
        vm.tick(at, value.length);
        for (const item of value) typeCheck(vm, item, type.args[0], at);
        const name = type.args[0].name;
        if (value.length > 1 && (ORDERED_SCALARS.has(name) || name === "f32" || name === "f64")) {
            vm.checkedScalarLists.add(value);
        }
    }
    if (type.name === "map" || value instanceof MapView) {
        checkOrderedType(type.args[0], at);
        if (value instanceof MapView) value = value.table;
        vm.tick(at, value.size);
        for (const [k, v] of value) {
            typeCheck(vm, k, type.args[0], at);
            typeCheck(vm, v, type.args[1], at);
        }
    }
    if (type.name === "option" && value.tag === "some") typeCheck(vm, value.items[0], type.args[0], at);
    if (type.name === "result") {
        const inner = value.tag === "ok" ? type.args[0] : type.args[1] || {name: "text"};
        typeCheck(vm, value.items[0], inner, at);
    }
}

function equal(vm, a, b, at) {
    vm.tick(at);
    const type = kind(a);
    if (type !== kind(b)) return false;
    if (vm.typeHints && typeof a === "object") {
        const left = vm.typeHints.get(a), right = vm.typeHints.get(b);
        checkEqualityType(vm, left, at);
        if (left !== right) checkEqualityType(vm, right, at);
    }
    if (a instanceof RecordValue || a instanceof Variant) {
        requireEquality(vm, type, at);
        if (type === "option" && a.tag !== b.tag && vm.program.noEquality.size) {
            const value = a.tag === "some" ? a : b;
            typeCheck(vm, value.items[0], typeVariable(["eq"]), at);
        }
    }
    // Shared collections can contain NaN, which is unequal even to itself.
    if (a === b && (a === null || typeof a !== "object")) return true;
    if (a instanceof Double || a instanceof Signed) return a.value === b.value;
    if (a instanceof PathValue) return comparePaths(vm, a, b, at) === 0;
    if (a instanceof OrderedSet) return equal(vm, a.items, b.items, at);
    if (a instanceof OrderedMap) return equal(vm, a.entries, b.entries, at);
    if (a instanceof SdkValue && ["uuid.Value", "color.Value"].includes(a.type)) return vm.identical(a, b, at);
    if (Array.isArray(a) || a instanceof Uint8Array) {
        return a.length === b.length && a.every((v, i) => equal(vm, v, b[i], at));
    }
    if (a instanceof Map) {
        if (a.size !== b.size) return false;
        for (const [k, v] of a) if (!b.has(k) || !equal(vm, v, b.get(k), at)) return false;
        return true;
    }
    if (a instanceof RecordValue) return equal(vm, a.fields, b.fields, at);
    if (a instanceof Variant) return a.tag === b.tag && equal(vm, a.items, b.items, at)
        && equal(vm, a.fields, b.fields, at);
    return false;
}

function compare(vm, a, b, at) {
    vm.tick(at);
    const type = kind(a);
    requireType(b, type, at);
    if (type === "set") return compare(vm, a.items, b.items, at);
    if (type === TUPLE) {
        if (a.fields.size !== b.fields.size) throw new Diagnostic(at, "tuple lengths differ");
        for (const [i, value] of a.fields) {
            const order = compare(vm, value, b.fields.get(i), at);
            if (order) return order;
        }
        return 0;
    }
    if (type === "unit") return 0;
    if (type === "option" || type === "result") {
        if (a.tag !== b.tag) return a.tag === "none" || a.tag === "ok" ? -1 : 1;
        return compare(vm, a.items, b.items, at);
    }
    if (type === "path") return comparePaths(vm, a, b, at);
    if (type === "f64" || type === "i64") { a = a.value; b = b.value; }
    if (type === "list" || type === "bytes") {
        for (let i = 0; i < Math.min(a.length, b.length); i++) {
            if (type === "bytes" && !(i & 63)) vm.tick(at);
            const delta = type === "bytes" ? a[i] - b[i] : compare(vm, a[i], b[i], at);
            if (delta !== 0) return delta;
        }
        return a.length - b.length;
    }
    if (typeof a === "string") {
        if (a === b) return 0;
        // Count scalar values independently of the UTF-16 index. A string
        // of supplementary characters can skip every 64th code unit.
        let i = 0, count = 0;
        while (i < a.length && i < b.length) {
            if (!(count++ & 63)) vm.tick(at);
            const x = a.codePointAt(i), y = b.codePointAt(i);
            if (x !== y) return x - y;
            i += x > 65535 ? 2 : 1;
        }
        return a.length - b.length;
    }
    if (!["int", "i64", "bool", "f32", "f64"].includes(type)) throw new Diagnostic(at, "cannot order " + type);
    if (Number.isNaN(a) || Number.isNaN(b)) return NaN;
    return a < b ? -1 : a > b ? 1 : 0;
}

function binary(vm, a, op, b, at, operator = op) {
    const type = kind(a);
    const shift = op === "<<" || op === ">>";
    requireType(b, shift ? "int" : type, at);
    if (op === "==" || op === "!=") return equal(vm, a, b, at) === (op === "==");
    if (op === "&&" || op === "||") return requireType(b, "bool", at);
    if (op === "<") return compare(vm, a, b, at) < 0;
    if (op === "<=") return compare(vm, a, b, at) <= 0;
    if (op === ">") return compare(vm, a, b, at) > 0;
    if (op === ">=") return compare(vm, a, b, at) >= 0;
    if (["&", "|", "^", "<<", ">>"].includes(op)) {
        if (type === "i64") {
            if (op === "&") return new Signed(a.value & b.value, at);
            if (op === "|") return new Signed(a.value | b.value, at);
            if (op === "^") return new Signed(a.value ^ b.value, at);
            if (op === "<<") return new Signed(BigInt.asIntN(64, a.value << (b & 63n)), at);
            return new Signed(a.value >> (b & 63n), at);
        }
        requireType(a, "int", at);
        if (op === "&") return a & b;
        if (op === "|") return a | b;
        if (op === "^") return a ^ b;
        if (op === "<<") return (a << (b & 63n)) & MAX_INT;
        return a >> (b & 63n);
    }
    if (type === "text" && op === "+") return vm.track(a + b, at);
    if (!["int", "i64", "f32", "f64"].includes(type)) {
        if (op === "+") throw new Diagnostic(at, "`" + operator + "` expects two text values or two numbers of the same type");
        throw new Diagnostic(at, "expected numeric operands for " + op);
    }
    if (type === "f64" || type === "i64") { a = a.value; b = b.value; }
    if (b === 0n && (op === "/" || op === "%")) throw new Diagnostic(at, "integer division by zero");
    if (a === MIN_I64 && b === -1n && op === "%") throw new Diagnostic(at, "i64 overflow");
    let result;
    switch (op) {
        case "+": result = a + b; break;
        case "-": result = a - b; break;
        case "*": result = a * b; break;
        case "/": result = a / b; break;
        case "%": result = a % b; break;
        default: throw new Diagnostic(at, "unsupported binary operator " + op);
    }
    if (type === "f64") return new Double(result);
    if (type === "i64") return new Signed(result, at);
    if (type === "f32") return Math.fround(result);
    if (result < 0n || result > MAX_INT) throw new Diagnostic(at, "integer overflow");
    return result;
}

function indexOfSequence(value, index) {
    if (value instanceof Uint8Array) return index < value.length ? BigInt(value[Number(index)]) : undefined;
    return value[Number(index)];
}

function sliceOf(value, start, end, inclusive) {
    const sequence = typeof value === "string" ? utf8.encode(value) : value;
    const stop = end == null ? BigInt(sequence.length) : end + (inclusive ? 1n : 0n);
    if (start > stop || stop > sequence.length) return;
    if (typeof value !== "string") return sequence.slice(Number(start), Number(stop));
    // Even an empty range must start and end on scalar boundaries.
    for (const offset of [start, stop]) if ((sequence[Number(offset)] & 192) === 128) return;
    return decode.decode(sequence.subarray(Number(start), Number(stop)));
}

class Scope {
    constructor(parent, generics, args) {
        this.parent = parent;
        this.returnType = parent?.returnType;
        this.breakType = parent?.breakType;
        this.tryKind = parent?.tryKind;
        this.locals = new Map();
        this.types = generics?.length
            ? new Map(generics.map(({name, bound}, i) => [name, args?.[i] || typeVariable(bound)]))
            : parent?.types;
    }
    // A generic factory may have no argument from which to infer its output.
    // Bind only this invocation's open slots, never shared AST annotations.
    inferResult(result, expected) {
        if (!expected?.name || !result) return;
        const slot = this.types?.get(result.name);
        if (slot) {
            if (!slot.name) {
                slot.name = expected.name;
                slot.args = expected.args;
                slot.prefix = expected.prefix;
            }
            return;
        }
        if (result.name !== expected.name) return;
        result.args.forEach((arg, i) => this.inferResult(arg, expected.args?.[i]));
    }
    // Resolve annotations against this invocation, never the shared AST.
    resolve(type, expected, holes) {
        if (!type || (!this.types && !type.partial)) return type;
        // One hole in an alias argument can appear many times in the
        // expansion. Share it within this evaluation, never across calls.
        if (type.partial) {
            holes ||= new Map();
            if (type.name === "_") {
                if (!holes.has(type)) holes.set(type, expected?.name ? expected : typeVariable());
                return holes.get(type);
            }
        }
        if (this.types?.has(type.name)) return this.types.get(type.name);
        if (!type.args.length && !type.result) return type;
        const hint = expected?.name === type.name ? expected : undefined;
        return {...type, args: type.args.map((arg, i) => this.resolve(arg, hint?.args[i], holes)),
            result: this.resolve(type.result, hint?.result, holes)};
    }
    bind(name, value, mutable = false, type) {
        if (name !== "_") this.locals.set(name, {value, mutable, type});
    }
    lookup(name) {
        return this.locals.get(name) ?? this.parent?.lookup(name);
    }
    get(name, at) {
        const local = this.lookup(name);
        if (!local) throw new Diagnostic(at, "unknown value " + name);
        return local;
    }
}

class ReturnValue { constructor(value) { this.value = value; } }
// Function boundaries catch both signals. A local try block catches only ?.
class Propagated extends ReturnValue {}
class BreakValue { constructor(value) { this.value = value; } }
const BREAK = new BreakValue(null), CONTINUE = Symbol("continue");

function bindPattern(vm, scope, pattern, value, mutable = false) {
    if (pattern.choices) return pattern.choices.some(item => bindPattern(vm, scope, item, value, mutable));
    if (!pattern.capture && pattern.binding) { scope.bind(pattern.binding, value, mutable); return true; }
    if (!pattern.capture && pattern.any) return true;
    // Only publish bindings after every child has matched. In particular a
    // failed let-else must preserve the enclosing scope for its failure block.
    const pending = [];
    function matches(p, v) {
        vm.tick(p.at);
        if (p.capture) pending.push([p.capture, v]);
        if (p.any) return true;
        if (p.binding) { pending.push([p.binding, v]); return true; }
        if (p.tuple) {
            requireType(v, TUPLE, p.at);
            if (p.tuple.length !== v.fields.size) throw new Diagnostic(p.at, "tuple pattern has the wrong number of fields");
            return p.tuple.every((part, i) => matches(part, v.fields.get(String(i))));
        }
        if (p.before) {
            requireType(v, "list", p.at);
            const end = v.length - p.after.length;
            if (end < p.before.length || (p.rest === null && end !== p.before.length)) return false;
            if (!p.before.every((item, i) => matches(item, v[i])) ||
                !p.after.every((item, i) => matches(item, v[end + i]))) return false;
            if (p.rest && p.rest !== "_") {
                vm.tick(p.at, end - p.before.length);
                pending.push([p.rest, vm.track(v.slice(p.before.length, end), p.at)]);
            }
            return true;
        }
        if (Object.hasOwn(p, "literal")) return equal(vm, p.literal, v, p.at);
        if (Object.hasOwn(p, "start")) {
            return compare(vm, v, p.start, p.at) >= 0 && compare(vm, v, p.end, p.at) < (p.inclusive ? 1 : 0);
        }
        const local = vm.program.prefix &&
            (vm.program.records.has(p.tag) || vm.program.variants.has(p.tag));
        const tag = local ? vm.program.prefix + "." + p.tag : p.tag;
        if (p.record) {
            if (!(v instanceof RecordValue) || v.name !== tag) return false;
        } else {
            if (!(v instanceof Variant) || v.tag !== tag) return false;
            if (p.items.length !== v.items.length) throw new Diagnostic(p.at, "wrong number of bindings for " + p.tag);
            if (!p.items.every((item, i) => matches(item, v.items[i]))) return false;
        }
        if (!p.rest && p.fields.length !== v.fields.size) throw new Diagnostic(p.at, "wrong number of fields for " + p.tag);
        for (const {name, at, value: child} of p.fields) {
            if (!v.fields.has(name)) throw vm.unknown("field", name, at, v.fields.keys());
            if (!matches(child, v.fields.get(name))) return false;
        }
        return true;
    }
    if (!matches(pattern, value)) return false;
    for (const [name, item] of pending) {
        const type = mutable ? typeVariable() : undefined;
        if (type) typeCheck(vm, item, type, pattern.at);
        scope.bind(name, item, mutable, type);
    }
    return true;
}
