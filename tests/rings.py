# SPDX-License-Identifier: GPL-3.0-only
"""Check bounded rings and bitsets against independent deque and set operations."""
from collections import deque
from pathlib import Path
import tempfile

from library_reference import run_reference
from module_examples import ROOT, STAGES, program

SIZES = [0, 1, 31, 63, 64, 65, 127, 128, 129, 255, 1024]
CHECK = """use std collections as c;

fn fingerprint(list<int> values) -> int {
    let mut result = 0;
    for value in values { result = (result * 31 + value) % 10000019; }
    result
}

fn main() -> result<unit> {
    let mut state = 8317;
    let mut ring = c.ring::<int>(3);
    for _ in 0..1500 {
        state = (state * 48271) % 2147483647;
        let action = state % 9;
        let n = state % 17;
        let mut event = 999;
        if action < 4 {
            let (old, next) = c.ring_push(ring, n);
            event = option_unwrap_or(old, 999);
            ring = next;
        } else if action == 4 {
            if let some((old, next)) = c.ring_pop(ring) { event = old; ring = next; }
        } else if action == 5 {
            ring = c.ring_resize(ring, n);
        } else if action == 6 {
            ring = c.ring_extend(ring, [n, n + 1, n + 2]);
        } else {
            event = option_unwrap_or(c.ring_get(ring, n), 999);
        }
        if list_len(ring.slots) > ring.capacity { return err("unbounded"); }
        print(f"{event} {ring.count} {fingerprint(c.ring_values(ring))}");
    }
    for size in SIZES {
        let mut bits = c.bitset(size);
        for _ in 0..100 {
            state = (state * 48271) % 2147483647;
            let i = state % (size + 1);
            if state % 3 == 0 {
                bits = option_unwrap_or(c.bit_toggle(bits, i), bits);
            } else if state % 3 == 1 {
                bits = option_unwrap_or(c.bit_set(bits, i, state % 2 == 0), bits);
            } else {
                bits = c.bit_complement(bits);
            }
            let other = option_unwrap_or(c.bitset_from(size, [i]), c.bitset(size));
            let either = option_ok_or(c.bit_union(bits, other), "union")?;
            let both = option_ok_or(c.bit_intersection(bits, other), "intersection")?;
            let alone = option_ok_or(c.bit_difference(bits, other), "difference")?;
            let diff = option_ok_or(c.bit_xor(bits, other), "xor")?;
            for part in [bits, either, both, alone, diff] {
                print(f"{c.bit_count(part)} {fingerprint(c.bit_indices(part))}");
            }
        }
    }
    ok(())
}
""".replace("SIZES", str(SIZES))


def fingerprint(values):
    result = 0
    for value in values:
        result = (result * 31 + value) % 10000019
    return result


def expected():
    state = 8317
    ring = deque(maxlen=3)
    for _ in range(1500):
        state = state * 48271 % 2147483647
        action, n = state % 9, state % 17
        event = 999
        if action < 4:
            if len(ring) == ring.maxlen:
                event = ring[0] if ring else n
            ring.append(n)
        elif action == 4:
            if ring:
                event = ring.popleft()
        elif action == 5:
            ring = deque(ring, maxlen=n)
        elif action == 6:
            ring.extend((n, n + 1, n + 2))
        elif n < len(ring):
            event = ring[n]
        yield f"{event} {len(ring)} {fingerprint(ring)}\n"
    for size in SIZES:
        bits = set()
        for _ in range(100):
            state = state * 48271 % 2147483647
            i = state % (size + 1)
            other = {i} if i < size else set()
            if state % 3 == 0:
                bits ^= other
            elif state % 3 == 1:
                if state % 2:
                    bits -= other
                else:
                    bits |= other
            else:
                bits = set(range(size)) - bits
            for subset in (bits, bits | other, bits & other, bits - other, bits ^ other):
                yield f"{len(subset)} {fingerprint(sorted(subset))}\n"


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    program(work, ROOT / "tests/rings.rv", "9 2 3\n")
    source = work / "random.rv"
    source.write_text(CHECK)
    program(work, source, "".join(expected()))
    run_reference(STAGES[-1], work, "collections", {
        "Keep the newest samples": "a\nb c d\nb\nc d\nc\n",
        "Pack flags into words": "3 1 true\n63\n64\nfalse 69\n",
    })
print("1,500 ring operations, 5,500 bitset comparisons, snapshots and reference examples passed")
