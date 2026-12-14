function failureResult(failure, rust = "") {
    const message = failure instanceof RangeError ? "The program exceeded the playground's nesting or size limit."
        : failure instanceof Error ? failure.message : "Could not run this program.";
    return {error: message, rust};
}

// The docs build has already checked and tokenized these SDK files with
// this version of the front end. Parse once per worker, on first use.
// No mutable asset or game state lives in this cache.
const bundledLibraries = new Map();
function sdkLibrary(prefix) {
    if (bundledLibraries.has(prefix)) return bundledLibraries.get(prefix);
    const library = new Parser([]);
    library.prefix = prefix;
    // A bundled file can also supply functions used only within the
    // module, such as the pitch arithmetic shared with native sound.
    library.exports = new Set(RUSTV_CALLS[prefix]);
    library.enumNames = new Set();
    for (const file of RUSTV_LIBRARIES[prefix]) {
        const tokens = file.map(([word, level, line, column]) => ({word, level, line, column}));
        const part = new Parser(tokens);
        part.prefix = prefix;
        part.parse(true);
        if (part.jsonRecords.size || part.functions.has("main")) {
            throw new Error(prefix + " helper files can declare only records, enums and functions.");
        }
        for (const module of part.modules) library.modules.add(module);
        for (const [name, params] of part.dataGenerics) library.dataGenerics.set(name, params);
        for (const name of part.noEquality) library.noEquality.add(name);
        for (const group of ["functions", "records", "variants"]) {
            for (const [name, entry] of part[group]) {
                if (library.functions.has(name) || library.records.has(name) || library.variants.has(name)) {
                    throw new Error("Duplicate SDK helper " + prefix + "." + name);
                }
                library[group].set(name, entry);
                if (group === "variants") library.enumNames.add(name.split("::")[0]);
            }
        }
    }
    bundledLibraries.set(prefix, library);
    return library;
}

function takeTrace(vm, result) {
    if (vm?.trace) {
        result.trace = vm.trace.finish(vm);
        vm.trace = null;
    }
    return result;
}

// The current browser output is a snapshot. Never let a transfer detach
// the original bytes, even if a program holds the same buffer for later.
function takeOutput(vm, result) {
    if (vm.invalidSaves) {
        result.invalidSaves = true;
        vm.invalidSaves = false;
    }
    if (vm.checkSaves && vm.takeSaves && !result.error && !result.status) {
        vm.checkSaves = false;
        const saves = vm.takeSaves();
        if (saves) result.saves = saves;
    }
    if (vm.outputFile) {
        result.file = vm.outputFile;
        vm.outputFile = null;
    }
    return result;
}

// The melody editor shares the Lantern renderer. Leave game handles
// alone, even if an unfinished edit cannot be played yet.
function previewMelody({binary, voice, pattern, bpm, wav = false}) {
    const module = binary instanceof WebAssembly.Module ? binary : new WebAssembly.Module(binary);
    const wasm = new WebAssembly.Instance(module).exports;
    const input = utf8.encode(JSON.stringify(["preview-melody", voice, pattern, String(bpm), wav]));
    const ptr = wasm.sdk_request(input.length);
    if (!ptr) throw new Error("Melody input is too large.");
    new Uint8Array(wasm.memory.buffer, ptr, input.length).set(input);
    const size = wasm.sdk_run();
    const reply = JSON.parse(decode.decode(new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), size)));
    if (reply.Err) throw new Error(reply.Err);
    const [rate, length] = reply.Ok;
    const data = new Uint8Array(wasm.memory.buffer, wasm.sdk_audio(), length).slice();
    return {rate, samples: wav ? data : new Float32Array(data.buffer)};
}

// A lesson supplies values, never source code to append to the draft.
// Give every call its own limits, I/O, SDK handles and Wasm memory. Keep
// only a bounded preview of the answer and at most one execution trace.
function checkLesson(program, input, result) {
    const {name, cases} = input.checks;
    if (!Array.isArray(cases) || !cases.length || cases.length > 8 || !/^[a-zA-Z_]\w*$/.test(name)) {
        throw Error("Invalid exercise cases.");
    }
    function literal(value) {
        if (typeof value === "string" || typeof value === "boolean") return value;
        if (Number.isSafeInteger(value) && value >= 0) return BigInt(value);
        if (Array.isArray(value)) return value.map(literal);
        throw Error("Invalid exercise value.");
    }
    const fn = program.functions.get(name);
    const binary = input.binary instanceof WebAssembly.Module ? input.binary : new WebAssembly.Module(input.binary);
    result.checks = cases.map(({args, expected}, i) => {
        if (!fn) return {pass: false, error: "Define a function named " + name + "."};
        const vm = new Runtime(program, {args: [], stdin: ""}, new WebAssembly.Instance(binary).exports);
        const preview = new ExecutionTrace();
        if (input.trace && i === input.traceCase) vm.trace = preview;
        try {
            const actual = vm.invoke(name, args.map(literal), fn.at);
            if (vm.game || vm.stderr) return {pass: false, error: vm.stderr.slice(0, 240) || "Expected a value."};
            return {pass: equal(vm, actual, literal(expected), fn.at), actual: preview.preview(actual)};
        } catch (error) {
            return {pass: false, error: failureResult(error).error.slice(0, 240)};
        } finally {
            takeTrace(vm, result);
        }
    });
}

// A runner has at most one live game. Starting new source always creates
// new WebAssembly memory, globals, interpreter handles and game state.
function createRunner() {
    let game;
    return input => {
        let rust = "", vm;
        try {
            if (input.type === "melody") return previewMelody(input);
            if (input.type === "step") {
                if (!game) throw new Error("This game has stopped. Run the source to start again.");
                vm = game.vm;
                if (input.trace) vm.trace = new ExecutionTrace();
                const result = takeTrace(vm, takeOutput(vm, game.step(input.devices)));
                if (!result.game) game = null;
                return result;
            }
            game = null;
            if (input.type === "dispose") return {};
            if (typeof input.source !== "string" || !Array.isArray(input.args)
                || input.args.some(s => typeof s !== "string") || typeof input.stdin !== "string"
                || input.args.length > 256 || input.args.join(" ").length + input.stdin.length > MAX_INPUT) {
                throw new Error("Use up to 256 arguments and 32 KiB of input.");
            }
            const module = frontend(input.binary, input.source, input.assets);
            rust = module.rust;
            if (input.checkOnly) return {rust};
            const program = new Parser(module.tokens, input.assets).parse();
            vm = new Runtime(program, input, module.wasm);
            if (input.trace && input.traceCase === undefined) vm.trace = new ExecutionTrace();
            const result = takeTrace(vm, takeOutput(vm, vm.run()));
            if (result.game) game = vm.game;
            else if (input.checks && !result.status && !result.stderr) checkLesson(program, input, result);
            return {...result, rust};
        } catch (failure) {
            if (input.type !== "melody") game = null;
            return takeTrace(vm, failureResult(failure, rust));
        }
    };
}

if (typeof module !== "undefined" && module.exports) {
    const operations = () => {
        const builtins = standard({});
        const names = [];
        for (const prefix of Object.keys(RUSTV_LIBRARIES)) {
            const library = sdkLibrary(prefix);
            for (const name of [...library.functions.keys(), ...library.records.keys()]) {
                if (!library.exports.has(name)) continue;
                const full = prefix + "." + name;
                if (builtins.has(full)) throw Error("Duplicate SDK operation " + full);
                names.push(full);
            }
        }
        return [...builtins.keys(), ...MUTATIONS, "sorted_by", "sorted_with", "map", "list", "set",
            "lantern.run", "lantern.sketch", "embed_text", "embed_bytes", ...names].sort();
    };
    // Enum names are valid qualifiers in source, not callable API entries.
    const enums = () => Object.keys(RUSTV_LIBRARIES).flatMap(prefix =>
        [...sdkLibrary(prefix).enumNames].map(name => prefix + "." + name)).sort();
    module.exports = {createRunner, execute: input => createRunner()(input), frontend, operations, enums, CanvasFrame};
} else {
    let binary;
    const run = createRunner();
    self.onmessage = event => {
        binary ??= event.data.binary instanceof WebAssembly.Module
            ? event.data.binary : new WebAssembly.Module(event.data.binary);
        const result = run({...event.data, binary});
        const transfer = result.frame ? [result.frame.data.buffer] : [];
        if (result.samples) transfer.push(result.samples.buffer);
        for (const effect of result.effects || []) {
            if (effect.kind === "stereo") transfer.push(effect.data.buffer);
        }
        if (result.file) transfer.push(result.file.data.buffer);
        self.postMessage(result, transfer);
    };
}
