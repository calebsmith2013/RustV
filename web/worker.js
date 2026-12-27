// SPDX-License-Identifier: GPL-3.0-only
// This worker hosts the compiled application. There is no RustV source
// parser or interpreter in a WebAssembly export.
"use strict";

function compiledGame(binary) {
    const module = new WebAssembly.Module(binary);
    if (WebAssembly.Module.imports(module).length) throw new Error("A web program cannot require host imports.");
    const wasm = new WebAssembly.Instance(module, {}).exports;
    const encode = new TextEncoder(), decode = new TextDecoder("utf-8", {fatal: true});
    let buttons, stdout = "", stderr = "";
    return input => {
        const first = input.type !== "step";
        const event = first ? {args: input.args, stdin: input.stdin, replay: input.replay, record: !!input.record,
            saves: input.saves} : {...input.devices};
        if (first) stdout = stderr = "";
        if (event.pad) {
            const pad = event.pad;
            // A quick tap can have a pressed edge and no held buttons.
            event.pad = {...pad, buttons: buttons.filter((_, i) => pad.buttons?.[i])};
        }
        if (!first) {
            if (Number.isFinite(event.dt)) event.dt = Math.max(0, Math.min(60, event.dt));
            else delete event.dt;
        }
        function submit(value) {
            const data = encode.encode(value);
            const slot = wasm.reserve(data.length);
            if (!slot) throw new Error("The program input is too large.");
            // Reserving a slot and running a callback can each grow linear memory.
            new Uint8Array(wasm.memory.buffer, slot, data.length).set(data);
        }
        let rejected = false;
        // Do not put snapshots in devices. That object can be recorded.
        if (!first && typeof input.saves === "string") {
            submit(input.saves);
            rejected = !wasm.refresh_saves?.();
        }
        submit(JSON.stringify(event));
        const length = first ? wasm.start() : wasm.step();
        const header = wasm.message();
        const result = JSON.parse(decode.decode(new Uint8Array(wasm.memory.buffer, header, length)));
        if (result.error) return result;
        if (first) buttons = result.buttons;
        stdout += result.stdout || "";
        stderr += result.stderr || "";
        const {width, height, samples, game, status} = result;
        let frame;
        if (!result.console) {
            if (!width || !height) throw new Error("The program ended before drawing a frame.");
            const pixels = wasm.pixels();
            frame = {width, height,
                data: new Uint8ClampedArray(wasm.memory.buffer, pixels, width * height * 4).slice()};
        }
        const effects = [];
        if (samples) {
            const slot = wasm.samples();
            effects.push({kind: "stereo", segment: result.segment,
                data: new Float32Array(wasm.memory.buffer, slot, samples).slice()});
        }
        let file;
        if (result.file) {
            const [name, length] = result.file;
            const ptr = wasm.file_bytes();
            file = {name, data: new Uint8Array(wasm.memory.buffer, ptr, length).slice()};
        }
        if (game) game.mixed = true;
        return {frame, game, effects, stdout, stderr, status, recorded: result.recorded,
            ...(result.saves && {saves: result.saves}), ...((rejected || result.invalid_saves) && {invalidSaves: true}),
            ...(result.still && {still: true}), ...(file && {file})};
    };
}

if (typeof module !== "undefined" && module.exports) {
    module.exports = {compiledGame, compiledProgram: compiledGame};
} else {
    let game;
    self.onmessage = ({data}) => {
        try {
            if (data.binary) game = compiledGame(data.binary);
            const result = game(data);
            const transfer = result.frame ? [result.frame.data.buffer, ...result.effects.map(e => e.data.buffer)] : [];
            if (result.file) transfer.push(result.file.data.buffer);
            self.postMessage(result, transfer);
        } catch (error) {
            const message = error instanceof WebAssembly.RuntimeError ?
                "The program stopped. Check arithmetic, indexes and memory use." :
                error.message || "The browser could not start the program.";
            self.postMessage({error: message});
        }
    };
}
