# SPDX-License-Identifier: GPL-3.0-only
"""Compare hash tables against Python dictionaries in insertion order."""
from pathlib import Path
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, program


def oracle(rounds):
    state = 217
    table = {}
    for _ in range(rounds):
        state = state * 48271 % 2147483647
        op = state % 7
        k = (state // 7) % 173
        value = state % 101
        event = 999
        if op < 3:
            table[k] = value
        elif op == 3:
            event = table.pop(k, 999)
        elif op == 4:
            table.pop(k, None)
        elif op == 5:
            event = table.get(k, 999)
        checksum = 0
        for key, item in table.items():
            checksum = (checksum * 257 + 101 * key + item) % 10000019
        yield f"{event} {len(table)} {checksum}\n"


GENERATED = """use std collections as c;

fn main() -> result<unit> {
    let mut state = 217;
    let mut table = c.hash_map::<int, int>();
    for _ in 0..ROUNDS {
        state = state * 48271 % 2147483647;
        let op = state % 7;
        let key = (state / 7) % 173;
        let value = state % 101;
        let mut event = 999;
        if op < 3 {
            table = c.hash_put(table, key, value);
        } else if op == 3 {
            let (old, next) = c.hash_take(table, key);
            event = option_unwrap_or(old, 999);
            table = next;
        } else if op == 4 {
            table = c.hash_remove(table, key);
        } else if op == 5 {
            event = option_unwrap_or(c.hash_get(table, key), 999);
        } else {
            table = c.hash_compact(table);
        }
        let mut checksum = 0;
        let entries = c.hash_entries(table);
        for (k, v) in entries {
            checksum = (checksum * 257 + 101 * k + v) % 10000019;
        }
        let n = table.count;
        if list_len(entries) != n || list_len(table.links) != list_len(table.rows) ||
            list_len(table.rows) > 3 * n + 2 { return err("storage"); }
        print(f"{event} {n} {checksum}");
    }
    ok(())
}
"""

with TemporaryDirectory(prefix="RustV hash tables ") as folder:
    work = Path(folder)
    program(work, ROOT / "tests/hash_tables.rv", "hash tables ok\n")
    source = work / "generated.rv"
    source.write_text(GENERATED.replace("ROUNDS", "3200"), encoding="utf-8")
    program(work, source, "".join(oracle(3200)))
    run_reference(STAGES[-1], work, "collections", {
        "Keep keys in insertion order": "green red\n9\nblue green red\n",
        "Combine hash sets": "red green blue\ngreen\nred\n2\n",
    })
print("3,200 ordered dictionary comparisons, collision chains, snapshots and hash set algebra passed")
