// SPDX-License-Identifier: GPL-3.0-only
// All callbacks run in this interpreter, using the caller's limits. A
// short-circuit operation never evaluates the rest of the list.
function sequenceBindings(vm, def) {
    def("seq.generate", "int fn1", (count, make, at) => {
        if (count > MAX_ITEMS) return err("seq.generate cannot allocate the requested list");
        const items = vm.track(new Array(Number(count)), at);
        for (let i = 0; i < items.length; i++) items[i] = make(BigInt(i));
        return ok(items);
    });
    def("seq.cycle_at", "list int", (items, index) =>
        items.length ? some(items[Number(index % BigInt(items.length))]) : none);
    function partitionPoint(items, test) {
        let lo = 0, hi = items.length;
        while (lo < hi) {
            const mid = lo + Math.floor((hi - lo) / 2);
            if (test(items[mid])) lo = mid + 1;
            else hi = mid;
        }
        return lo;
    }
    def("seq.partition_point", "list fn1", (items, test, at) =>
        BigInt(partitionPoint(items, item => requireType(test(item), "bool", at))));
    function bound(items, value, at, upper) {
        checkOrdered(vm, value, at);
        return partitionPoint(items, item => {
            const order = compare(vm, item, value, at);
            return upper ? order <= 0 : order < 0;
        });
    }
    def("seq.lower_bound", "list *", (items, value, at) => BigInt(bound(items, value, at, false)));
    def("seq.upper_bound", "list *", (items, value, at) => BigInt(bound(items, value, at, true)));
    def("seq.binary_search", "list *", (items, value, at) => {
        const i = bound(items, value, at, false);
        return i < items.length && compare(vm, items[i], value, at) === 0 ? some(BigInt(i)) : none;
    });
    function merge(left, right, key, at) {
        if (left.length && right.length) requireType(right[0], kind(left[0]), at);
        const length = left.length + right.length;
        vm.tick(at, length);
        if (key) vm.allocate(at, length * 8);
        const keys = items => {
            if (key) items = items.map(item => key(item));
            for (const item of items) checkOrdered(vm, item, at);
            return items;
        };
        const a = keys(left), b = keys(right), out = [];
        let i = 0, j = 0;
        while (i < a.length || j < b.length) {
            if (j === b.length || (i < a.length && compare(vm, a[i], b[j], at) <= 0)) out.push(left[i++]);
            else out.push(right[j++]);
        }
        return out;
    }
    def("seq.merge", "list list", (left, right, at) => merge(left, right, null, at));
    def("seq.merge_by", "list list fn1", merge);
    def("seq.rotated", "list i64", (items, distance, at) => {
        if (items.length < 2) return items;
        // Negative slice offsets rotate right, including at i64::MIN.
        const shift = Number(distance.value % BigInt(items.length));
        if (!shift) return items;
        vm.tick(at, items.length);
        return items.slice(shift).concat(items.slice(0, shift));
    });
    def("seq.step_by", "list int", (items, step, at) => {
        if (step === 0n) return err("seq.step_by needs a positive step");
        if (step === 1n || items.length < 2) return ok(items);
        const output = [], stride = step >= items.length ? items.length : Number(step);
        for (let i = 0; i < items.length; i += stride) output.push(items[i]);
        vm.tick(at, output.length);
        return ok(vm.track(output, at));
    });
    def("seq.interleave", "list list", (left, right, at) => {
        if (!left.length) return right;
        if (!right.length) return left;
        requireType(right[0], kind(left[0]), at);
        vm.tick(at, left.length + right.length);
        const output = [];
        for (let i = 0; i < left.length || i < right.length; i++) {
            if (i < left.length) output.push(left[i]);
            if (i < right.length) output.push(right[i]);
        }
        return output;
    });
    def("seq.intersperse", "list *", (items, separator, at) => {
        if (!items.length) return items;
        requireType(separator, kind(items[0]), at);
        vm.tick(at, items.length);
        const output = [];
        for (const item of items) {
            if (output.length) output.push(separator);
            output.push(item);
        }
        return output;
    });
    def("seq.map", "list fn1", (items, transform) => items.map(value => transform(value)));
    def("seq.map_indexed", "list fn2", (items, transform) =>
        items.map((value, i) => transform(BigInt(i), value)));
    def("seq.filter_map_indexed", "list fn2", (items, choose, at) => {
        const output = [];
        for (const [i, item] of items.entries()) {
            const result = requireType(choose(BigInt(i), item), "option", at);
            if (result.tag === "some") output.push(result.items[0]);
        }
        return output;
    });
    function tryMap(items, transform, at) {
        const output = [];
        for (const [i, item] of items.entries()) {
            const result = requireType(transform(item, i), "result", at);
            if (result.tag === "err") return result;
            output.push(result.items[0]);
        }
        return ok(vm.track(output, at));
    }
    def("seq.try_map", "list fn1", (items, transform, at) =>
        tryMap(items, item => transform(item), at));
    def("seq.try_map_indexed", "list fn2", (items, transform, at) =>
        tryMap(items, (item, i) => transform(BigInt(i), item), at));
    def("seq.try_for_each", "list fn1", (items, visit, at) => {
        for (const item of items) {
            const result = requireType(visit(item), "result", at);
            if (result.tag === "err") return result;
            requireType(result.items[0], "unit", at);
        }
        return ok(null);
    });
    // Both search and filtering distinguish a skipped item from an error.
    function tryChoose(items, choose, at, {predicate = false, first = false} = {}) {
        const output = [];
        for (const [i, item] of items.entries()) {
            const result = requireType(choose(item, i), "result", at);
            if (result.tag === "err") return result;
            const value = result.items[0];
            if (predicate ? !requireType(value, "bool", at) : requireType(value, "option", at).tag === "none") continue;
            const selected = predicate ? item : value.items[0];
            if (first) return ok(some(selected));
            output.push(selected);
        }
        return ok(first ? none : vm.track(output, at));
    }
    def("seq.try_filter", "list fn1", (items, keep, at) =>
        tryChoose(items, item => keep(item), at, {predicate: true}));
    def("seq.try_filter_map", "list fn1", (items, choose, at) =>
        tryChoose(items, item => choose(item), at));
    def("seq.try_filter_map_indexed", "list fn2", (items, choose, at) =>
        tryChoose(items, (item, i) => choose(BigInt(i), item), at));
    def("seq.try_find", "list fn1", (items, test, at) =>
        tryChoose(items, item => test(item), at, {predicate: true, first: true}));
    def("seq.try_find_map", "list fn1", (items, choose, at) =>
        tryChoose(items, item => choose(item), at, {first: true}));
    def("seq.filter", "list fn1", (items, keep, at) =>
        items.filter(value => requireType(keep(value), "bool", at)));
    def("seq.filter_map", "list fn1", (items, choose, at) => {
        const output = [];
        for (const item of items) {
            const result = requireType(choose(item), "option", at);
            if (result.tag === "some") output.push(result.items[0]);
        }
        return output;
    });
    function flatMap(items, expand, at) {
        const output = [];
        for (const item of items) {
            const group = requireType(expand(item), "list", at);
            // Check before expanding repeated references to a large list.
            if (output.length + group.length > MAX_ITEMS) throw new Diagnostic(at, "collection is too large for the playground");
            vm.tick(at, 1 + group.length);
            for (const entry of group) output.push(entry);
        }
        return output;
    }
    def("seq.flatten", "list", (items, at) => flatMap(items, value => value, at));
    def("seq.chunks", "list int", (items, width, at) => {
        if (width === 0n) return err("seq.chunks needs a positive width");
        const rows = [], size = width > MAX_ITEMS ? MAX_ITEMS : Number(width);
        vm.tick(at, items.length);
        for (let i = 0; i < items.length; i += size) rows.push(vm.track(items.slice(i, i + size), at));
        return ok(vm.track(rows, at));
    });
    def("seq.windows", "list int", (items, width, at) => {
        if (width === 0n) return err("seq.windows needs a positive width");
        if (width > items.length) return ok([]);
        const rows = [], size = Number(width);
        for (let i = 0; i + size <= items.length; i++) {
            vm.tick(at, size);
            rows.push(vm.track(items.slice(i, i + size), at));
        }
        return ok(vm.track(rows, at));
    });
    def("seq.chunk_by", "list fn1", (items, key, at) => {
        let previous;
        const groups = [];
        vm.allocate(at, items.length * 8);
        for (const item of items) {
            const next = key(item);
            if (!groups.length || !equal(vm, previous, next, at)) groups.push([]);
            groups.at(-1).push(item);
            previous = next;
        }
        return groups;
    });
    def("seq.pairwise", "list fn2", (items, combine) => {
        const output = [];
        for (let i = 1; i < items.length; i++) output.push(combine(items[i - 1], items[i]));
        return output;
    });
    def("seq.flat_map", "list fn1", flatMap);
    function pairs(n, make, at) {
        vm.tick(at, n);
        vm.allocate(at, n * 48);
        return Array.from({length: n}, (_, i) => tupleValue(make(i)));
    }
    def("seq.enumerate", "list", (items, at) => pairs(items.length, i => [BigInt(i), items[i]], at));
    def("seq.zip", "list list", (a, b, at) => pairs(Math.min(a.length, b.length), i => [a[i], b[i]], at));
    def("seq.zip_exact", "list list", (a, b, at) => a.length !== b.length
        ? err("seq.zip_exact needs equal lengths, got " + a.length + " and " + b.length)
        : ok(vm.track(pairs(a.length, i => [a[i], b[i]], at), at)));
    def("seq.unzip", "list", (items, at) => {
        const left = [], right = [];
        vm.tick(at, items.length);
        for (const item of items) {
            if (kind(item) !== TUPLE || item.fields.size !== 2) throw new Diagnostic(at, "seq.unzip expects a list of pairs");
            left.push(item.fields.get("0"));
            right.push(item.fields.get("1"));
        }
        return tupleValue([vm.track(left, at), vm.track(right, at)]);
    });
    def("seq.zip_longest", "list list fn2", (left, right, combine) => {
        const output = [];
        for (let i = 0; i < Math.max(left.length, right.length); i++)
            output.push(combine(opt(left[i]), opt(right[i])));
        return output;
    });
    def("seq.zip_with", "list list fn2", (left, right, combine) => {
        const output = [];
        for (let i = 0; i < Math.min(left.length, right.length); i++) output.push(combine(left[i], right[i]));
        return output;
    });
    def("seq.fold", "list * fn2", (items, initial, step, at) => {
        let state = initial;
        for (const item of items) state = requireType(step(state, item), kind(initial), at);
        return state;
    });
    def("seq.reduce", "list fn2", (items, step, at) => {
        if (!items.length) return none;
        let state = items[0];
        for (let i = 1; i < items.length; i++) {
            state = requireType(step(state, items[i]), kind(items[0]), at);
        }
        return some(state);
    });
    function extreme(order) {
        return (items, key, at) => {
            if (!items.length) return none;
            let best, bestKey;
            for (let i = 0; i < items.length; i++) {
                const candidate = key(items[i]);
                checkOrdered(vm, candidate, at);
                if (!i || order * compare(vm, candidate, bestKey, at) > 0) {
                    best = items[i];
                    bestKey = candidate;
                }
            }
            return some(best);
        };
    }
    def("seq.min_by", "list fn1", extreme(-1));
    def("seq.max_by", "list fn1", extreme(1));
    def("seq.scan", "list * fn2", (items, initial, step, at) => {
        let state = initial;
        const output = [];
        for (const item of items) {
            state = requireType(step(state, item), kind(initial), at);
            output.push(state);
        }
        return output;
    });
    def("seq.try_fold", "list * fn2", (items, initial, step, at) => {
        let state = initial;
        for (const item of items) {
            const result = requireType(step(state, item), "result", at);
            if (result.tag === "err") return result;
            state = requireType(result.items[0], kind(initial), at);
        }
        return ok(state);
    });
    const predicate = (test, at) => item => requireType(test(item), "bool", at);
    def("seq.find", "list fn1", (items, test, at) => opt(items.find(predicate(test, at))));
    def("seq.find_map", "list fn1", (items, choose, at) => {
        for (const item of items) {
            const option = requireType(choose(item), "option", at);
            if (option.tag === "some") return option;
        }
        return none;
    });
    const prefixLength = (items, test, at) => {
        let end = 0;
        while (end < items.length && requireType(test(items[end]), "bool", at)) end++;
        return end;
    };
    def("seq.take_while", "list fn1", (items, test, at) => items.slice(0, prefixLength(items, test, at)));
    def("seq.drop_while", "list fn1", (items, test, at) => items.slice(prefixLength(items, test, at)));
    def("seq.rposition", "list fn1", (items, test, at) => {
        for (let i = items.length - 1; i >= 0; i--)
            if (requireType(test(items[i]), "bool", at)) return some(BigInt(i));
        return none;
    });
    def("seq.partition", "list fn1", (items, test, at) => {
        const yes = [], no = [];
        for (const item of items) (requireType(test(item), "bool", at) ? yes : no).push(item);
        return new RecordValue("seq.Partition", [["matched", vm.track(yes, at)], ["rest", vm.track(no, at)]]);
    });
    def("seq.position", "list fn1", (items, test, at) => {
        const index = items.findIndex(predicate(test, at));
        return index < 0 ? none : some(BigInt(index));
    });
    def("seq.any", "list fn1", (items, test, at) => items.some(predicate(test, at)));
    def("seq.all", "list fn1", (items, test, at) => items.every(predicate(test, at)));

    // Compute keys exactly once in source order. The stable sort keeps
    // equal keys together without changing the order within each group.
    function byKey(items, key, at, visit) {
        vm.allocate(at, items.length * 24);
        const keys = items.map((item, index) => {
            const value = key(item);
            checkOrdered(vm, value, at);
            return {value, index};
        });
        keys.sort((a, b) => compare(vm, a.value, b.value, at));
        for (let i = 0; i < keys.length; i++) {
            const {value, index} = keys[i];
            visit(value, index, !i || compare(vm, keys[i - 1].value, value, at) !== 0);
        }
    }
    function uniqueBy(items, key, at) {
        const first = new Uint8Array(items.length);
        byKey(items, key, at, (_, index, fresh) => { first[index] = fresh; });
        return items.filter((_, index) => first[index]);
    }
    def("seq.unique", "list", (items, at) => uniqueBy(items, value => value, at));
    def("seq.unique_by", "list fn1", uniqueBy);
    def("seq.group_by", "list fn1", (items, key, at) => {
        const groups = [];
        vm.allocate(at, items.length * 8);
        byKey(items, key, at, (id, index, fresh) => {
            if (fresh) groups.push([id, []]);
            groups.at(-1)[1].push(items[index]);
        });
        return new OrderedMap(groups);
    });
    def("seq.count_by", "list fn1", (items, key, at) => {
        const counts = [];
        byKey(items, key, at, (id, _, fresh) => {
            if (fresh) counts.push([id, 0n]);
            counts.at(-1)[1]++;
        });
        return new OrderedMap(counts);
    });
}
