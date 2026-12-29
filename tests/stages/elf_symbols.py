# SPDX-License-Identifier: GPL-3.0-only
"""Compare elf.symbol_map and elf.describe with GNU nm and addr2line.

Random assembly with global, weak and local functions, unsized labels,
objects and gaps is linked with GNU ld for x86-64 and i386. nm reads the
symbols independently; addr2line names the function around each address.
"""
from pathlib import Path
import random
import subprocess
import tempfile

from module_examples import STAGES, SUFFIX

CLIENT = r'''
use std elf;
use std encoding;
use std io;

fn main() -> result<unit> {
    loop {
        let some(line) = io.read_line()? else { break; };
        let fields = text_split(line, " ");
        let map = elf.symbol_map(elf.parse(encoding.unhex(fields[0])?)?)?;
        let mut parts = [text_join([for s in map { f"{s.name}:{encoding.hex_int(s.value)}:{s.size}" }], ",")];
        for word in text_split(fields[1], ",") {
            let address = parse_int(word)?;
            push(parts, elf.describe(map, address));
        }
        print(text_join(parts, "|"));
    }
    ok(())
}
'''


def program(rng, index):
    lines = [".text", ".globl _start", "_start:", ".skip 4, 0x90"]
    functions = []
    for k in range(rng.randrange(3, 14)):
        name = f"fn{index}_{k}"
        kind = rng.choice(["global", "global", "weak", "local", "label"])
        if rng.random() < 0.4:
            lines.append(f".p2align {rng.choice([2, 4, 5])}, 0xcc")
        if kind == "global":
            lines.append(f".globl {name}")
        elif kind == "weak":
            lines.append(f".weak {name}")
        if kind != "label":
            lines.append(f".type {name}, @function")
        lines.append(f"{name}:")
        if kind == "global" and rng.random() < 0.3:
            alias = f"alias{index}_{k}"
            # An unsized weak alias shares the start of the sized function.
            lines += [f".weak {alias}", f".type {alias}, @function", f"{alias}:"]
            functions.append(alias)
        size = rng.randrange(1, 90)
        lines.append(f".skip {size}, 0x90")
        if kind != "label":
            lines.append(f".size {name}, {size}")
        functions.append(name)
        if rng.random() < 0.3:
            lines.append(f".Llocal{index}_{k}:")
            lines.append(f".skip {rng.randrange(1, 9)}, 0xcc")
    lines += [".data", f".globl table{index}", f".type table{index}, @object", f"table{index}:",
              f".skip {rng.randrange(1, 64)}", f".size table{index}, .-table{index}"]
    return "\n".join(lines) + "\n"


def nm_symbols(path):
    out = subprocess.check_output(["nm", "-n", "-S", "--defined-only", path], encoding="utf-8")
    symbols = []
    kinds = {}
    for line in out.splitlines():
        parts = line.split()
        if len(parts) == 4:
            value, size, kind, name = parts
            size = int(size, 16)
        else:
            value, kind, name = parts
            size = 0
        if kind in "aAuUN" or name.startswith("$") or name.startswith(".L"):
            continue
        kinds[name] = kind
        rank = 1 if kind in "wWvV" else 2 if kind.islower() else 0
        symbols.append((int(value, 16), rank, name, size))
    return sorted(symbols), {name for _, _, name, _ in symbols if kinds[name] in "tTwW"}


def describe(symbols, address):
    starts = [s for s in symbols if s[0] <= address]
    if not starts:
        return f"0x{address:x}"
    base = max(s[0] for s in starts)
    for value, _, name, size in symbols:
        if value == base and (size == 0 or address - base < size):
            text = f"{name}+0x{address - base:x}"
            return text + (f"/0x{size:x}" if size else "")
    return f"0x{address:x}"


def addr2line(path, addresses):
    out = subprocess.check_output(["addr2line", "-f", "-e", path] + [f"{a:x}" for a in addresses],
                                  encoding="utf-8").splitlines()
    return out[0::2]


def build(folder, rng, index, bits):
    source = folder / f"p{index}.s"
    obj = folder / f"p{index}.o"
    exe = folder / f"p{index}"
    source.write_text(program(rng, index))
    flags = ["--64"] if bits == 64 else ["--32"]
    emulation = "elf_x86_64" if bits == 64 else "elf_i386"
    subprocess.run(["as", *flags, "-o", obj, source], check=True)
    subprocess.run(["ld", "-m", emulation, "-z", "noseparate-code", "-o", exe, obj], check=True)
    return exe


def test(folder):
    rng = random.Random(0x7F454C46)
    source = folder / "symbols.rv"
    client = folder / ("symbols" + SUFFIX)
    source.write_text(CLIENT, encoding="utf-8")
    cases = []
    checked = 0
    for index in range(40):
        exe = build(folder, rng, index, 64 if index % 4 else 32)
        symbols, code = nm_symbols(exe)
        low = symbols[0][0]
        high = symbols[-1][0] + 128
        addresses = sorted({rng.randrange(max(low - 32, 0), high) for _ in range(24)} | {s[0] for s in symbols})
        expected = [",".join(f"{name}:{value:x}:{size}" for value, _, name, size in symbols)]
        expected += [describe(symbols, a) for a in addresses]
        # addr2line must agree on the function name inside sized functions
        # whose start is not shared with an alias.
        inside = [a for a in addresses if describe(symbols, a).count("/") == 1
                  and describe(symbols, a).split("+")[0] in code
                  and sum(1 for s in symbols if s[0] == max(t[0] for t in symbols if t[0] <= a)) == 1]
        names = addr2line(exe, inside) if inside else []
        for a, name in zip(inside, names):
            assert describe(symbols, a).split("+")[0] == name, (exe, hex(a), name, describe(symbols, a))
            checked += 1
        cases.append((exe.read_bytes().hex() + " " + ",".join(str(a) for a in addresses), expected))
    rows = "".join(row + "\n" for row, _ in cases)
    for driver in STAGES:
        subprocess.run([driver, "build", source, "-o", client], check=True, timeout=300)
        output = subprocess.check_output([client], input=rows, encoding="utf-8", timeout=300).splitlines()
        assert len(output) == len(cases), (driver.name, len(output))
        for (row, expected), line in zip(cases, output):
            got = line.split("|")
            assert got == expected, (driver.name, [(a, b) for a, b in zip(expected, got) if a != b][:4])
        print(driver.name, len(cases), "executables matched nm and", checked, "addresses matched addr2line")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp).resolve())
