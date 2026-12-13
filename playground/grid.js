// SPDX-License-Identifier: GPL-3.0-only
// Called after generic argument checking. Keep small boards and structural
// values in the interpreter. Large scalar boards can use the compiled copy
// of core/grid.rv with a compact, per-call encoding of cell equality.
function gridTraversal(vm, name, args, at) {
    if (name !== "region" && name !== "regions" && name !== "flood_fill" &&
        name !== "neighbor_counts" && name !== "routes_to") return;
    const [board, x, y, ink] = args;
    const cells = board.fields.get("cells");
    const width = board.fields.get("width"), height = board.fields.get("height");
    if (cells.length < 64 || width * height !== BigInt(cells.length)) return;
    const wasm = vm.wasm, w = Number(width);
    if (name === "routes_to") {
        const goal = args[1], gx = goal.fields.get("x"), gy = goal.fields.get("y");
        if (gx >= width || gy >= height) return none;
        vm.tick(at, cells.length * 4);
        vm.allocate(at, cells.length * 3);
        const ptr = wasm.sdk_request(cells.length);
        new Uint8Array(wasm.memory.buffer, ptr, cells.length).set(cells);
        const size = wasm.grid_routes_to(w, Number(gx), Number(gy));
        if (size === 0) return none;
        if (size !== cells.length * 2) throw new Diagnostic(at, "invalid route search");
        const costs = new DataView(wasm.memory.buffer, wasm.sdk_response(), size);
        const values = Array.from(cells, (_, i) => {
            const value = costs.getUint16(i * 2, true);
            return value === 0xffff ? MAX_INT : BigInt(value);
        });
        const field = vm.invoke("Grid", [width, height, vm.track(values, at)], at);
        return some(vm.invoke("Routes", [goal, field], at));
    }
    if (name === "neighbor_counts") {
        vm.tick(at, cells.length * 4);
        vm.allocate(at, cells.length * 2);
        // Equality can itself use the SDK buffer. Complete all comparisons
        // before reserving the request for the count.
        const mask = Uint8Array.from(cells, cell => equal(vm, cell, args[1], at));
        const ptr = wasm.sdk_request(mask.length);
        new Uint8Array(wasm.memory.buffer, ptr, mask.length).set(mask);
        if (wasm.grid_neighbor_counts(w) !== cells.length) throw new Diagnostic(at, "invalid grid count");
        const counts = new Uint8Array(wasm.memory.buffer, wasm.sdk_response(), cells.length);
        return ok(board.with("cells", vm.track(Array.from(counts, BigInt), at)));
    }
    if (!["int", "bool", "text", "i64", "f32", "f64"].includes(kind(cells[0]))) return;
    if (name !== "regions" && (x >= width || y >= height)) return;
    const seed = name === "regions" ? -1 : Number(y * width + x);
    if (name === "flood_fill" && equal(vm, cells[seed], ink, at)) return some(board);

    vm.tick(at, cells.length * 4);
    vm.allocate(at, cells.length * 16);
    const ptr = wasm.sdk_request(2 * cells.length);
    const input = new DataView(wasm.memory.buffer, ptr, 2 * cells.length);
    const classes = new Map();
    for (let i = 0; i < cells.length; i++) {
        const item = cells[i];
        const key = item instanceof Signed || item instanceof Double ? item.value : item;
        // Keep all 64 bits of integer keys. NaN compares unequal even to
        // another NaN, so its class contains only its own index.
        if (!Number.isNaN(key) && !classes.has(key)) classes.set(key, i);
        input.setUint16(i * 2, classes.get(key) ?? i, true);
    }

    const size = wasm.grid_regions(w, seed);
    if (size < 0) throw new Diagnostic(at, "invalid grid search");
    const out = new DataView(wasm.memory.buffer, wasm.sdk_response(), size);
    let offset = 0;
    function read() {
        const n = out.getUint16(offset, true);
        offset += 2;
        return n;
    }
    if (name === "flood_fill") {
        const copy = vm.track(cells.slice(), at);
        for (let n = read(); n; n--) copy[read()] = ink;
        return some(board.with("cells", copy));
    }
    const groups = [];
    while (offset < size) {
        const group = vm.track(new Array(read()), at);
        vm.allocate(at, group.length * 32);
        for (let j = 0; j < group.length; j++) {
            const i = read();
            group[j] = new RecordValue("grid.Cell", [["x", BigInt(i % w)], ["y", BigInt(Math.floor(i / w))]]);
        }
        groups.push(group);
    }
    return name === "regions" ? vm.track(groups, at) : groups[0];
}
