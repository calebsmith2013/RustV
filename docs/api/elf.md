# Read and build ELF files

Use `std elf` to inspect program headers and symbols, plan static loads, create ELF64 objects or read members of a static library. All operations work on bytes. Reading a file never executes it. See the [System V ABI](https://gabi.xinuos.com/elf/02-eheader.html) for the numeric fields.

## Describe an object file

Build a relocatable x86-64 object with a single global function and an external reference. The displacement in the instruction is a signed 32-bit PC-relative relocation. Both the input section numbers and symbol numbers start at one.

```rustv playground
use std elf;
use std encoding;

fn main() -> result<unit> {
    let body = elf.Part(".text", 6, 16, hex"e800000000c3", 0);
    let start = elf.Symbol("start", 1, 2, 0, 1, 0, 6);
    let target = elf.Symbol("target", 1, 2, 0, 0, 0, 0);
    let patch = elf.Relocation(1, 1, 2, 4, some(-4i64));
    let file = elf.relocatable64(62, true, [body], [start, target], [patch])?;
    let obj = elf.parse(file)?;
    let h = elf.header(obj);
    let parts = elf.sections(obj);
    let table = option_ok_or(elf.find(obj, ".symtab"), "missing symbols")?;
    let symbols = elf.symbols(obj, table)?;
    let refs = option_ok_or(elf.find(obj, ".rela.text"), "missing relocations")?;
    let fix = elf.relocations(obj, refs)?[0];
    print(f"ELF{h.bits} / machine {h.machine}");
    print(parts[1].name + " " + encoding.hex(elf.contents(obj, 1)?));
    print(symbols[1].name + " calls " + symbols[fix.symbol].name);
    ok(())
}
```

```text
ELF64 / machine 62
.text e800000000c3
start calls target
```

### `elf.Part`

Describe an object section. Combine writable (1), allocated (2) and executable (4) flags. A writable executable section is rejected. Use initialized bytes or a zero-filled reservation. Alignment can be zero or a power of two through 4,096.

### `elf.Symbol`

Supply the ELF binding, type, visibility, section number, section-relative value and size after the name. Local symbols precede global symbols. An undefined symbol has section and value zero.

### `elf.Relocation`

Refer to a target section and byte offset, a symbol number, machine-specific relocation kind and optional signed addend. The writer requires an explicit addend.

### `elf.relocatable64`

Write a little- or big-endian ELF64 relocatable object with up to 4,096 input sections, 262,143 symbols and 262,144 RELA relocations. The writer adds null entries, a shared string table, a symbol table and relocation sections. It checks structural bounds. The target linker decides which relocation kinds it can apply.

### `elf.parse`

Read an ELF32 or ELF64 file in either byte order, up to 128 MiB. Validate the header, section extents, program extents and alignments. Limit each header table to 65,535 entries. Symbol and relocation records are checked when requested. The reader expects UTF-8 names of up to 4,096 bytes.

### `elf.header`

Get the file class, byte order, ABI, kind, machine, entry and flags.

### `elf.sections`

Read section headers in file order. A stripped executable can have none.

### `elf.find`

Return the first section index matching the exact name.

### `elf.contents`

Read the stored bytes for a section index. Null and NOBITS sections have no file data. Use the header’s `size` for the in-memory extent.

### `elf.symbols`

Read a static or dynamic symbol table and follow its link to the string table. The result keeps the null symbol at index zero. Extended symbol section indices are unsupported.

### `elf.relocations`

Decode REL or RELA entries after checking their symbol indices and section references. An implicit addend is `none()`. Tables of symbols or relocations can have up to 262,144 entries each.

## Name addresses in a crash report

Turn an instruction pointer from a fault handler or a backtrace into `function+offset/size`, the format Linux uses for kernel stack traces. `symbol_map` reads the static symbol table, or the dynamic one when the file is stripped, keeps defined functions, objects and untyped labels, and sorts them by address. In an executable the values are virtual addresses; in a relocatable object they are offsets within their section.

```rustv playground
use std elf;

fn main() -> result<unit> {
    let code = elf.Part(".text", 6, 16, hex"5589e5c9c3cccccccccccccccccccccc31c0c3f4ebfd", 0);
    let file = elf.relocatable64(62, true, [code], [
        elf.Symbol("idle", 0, 0, 0, 1, 0x13, 0),
        elf.Symbol("kmain", 1, 2, 0, 1, 0, 5),
        elf.Symbol("reset", 1, 2, 0, 1, 0x10, 3),
    ], list<elf.Relocation>())?;
    let map = elf.symbol_map(elf.parse(file)?)?;
    for address in [0x3, 0x8, 0x12, 0x14] { print(elf.describe(map, address)); }
    if let some(found) = elf.symbolize(map, 0x11) {
        let (symbol, offset) = found;
        print(f"{symbol.name} at offset {offset}");
    }
    ok(())
}
```

```text
kmain+0x3/0x5
0x8
reset+0x2/0x3
idle+0x1
reset at offset 1
```

### `elf.symbol_map`

`symbol_map(elf.Object obj) -> result<list<elf.Symbol>>` returns named functions, objects and untyped symbols defined in a section, sorted by value. At one value, global symbols come before weak ones and weak before local ones. It skips undefined, absolute, common, section, file and thread-local symbols, plus `$x`-style mapping symbols and `.L` local labels. A file without a symbol table gives an empty list.

### `elf.symbolize`

`symbolize(list<elf.Symbol> map, int address) -> option<(elf.Symbol, int)>` finds the closest symbol at or below `address` in a map from `symbol_map` and returns it with the offset. A symbol with a size covers only its own bytes, so addresses in padding after a function return `none()`. A symbol without a size, such as an assembly label, extends to the next symbol.

### `elf.describe`

`describe(list<elf.Symbol> map, int address) -> text` formats the result of `symbolize` as `name+0xoffset/0xsize`, or `name+0xoffset` for a symbol without a size. Addresses without a symbol print as hexadecimal.

## Plan a static image

Give a page-aligned virtual address to each segment. Here the program has three code bytes and a data page that begins with a two-byte tag. The remaining bytes cost space in memory only.

```rustv playground
use std elf;
use std bytes as buf;

fn main() -> result<unit> {
    let code = elf.Mapping(4096, 5, hex"31c0c3", 0);
    let data = elf.Mapping(8192, 6, b"RV", 4094);
    let file = elf.executable64(62, true, 4096, [data, code])?;
    let obj = elf.parse(file)?;
    let plan = elf.plan(obj, 0, 8192)?;
    print(f"{list_len(elf.segments(obj))} segments");
    print(f"{buf.len(file)} file bytes, {plan.size} mapped bytes");
    print(int_text(plan.mappings[1].zero_fill));
    ok(())
}
```

```text
2 segments
8194 file bytes, 4099 mapped bytes
4094
```

### `elf.Mapping`

Describe a virtual address, segment permissions, initialized bytes and a zero-filled tail. Program segment flags are read (4), write (2) and execute (1). Section flags have different meanings.

### `elf.executable64`

Write a static ELF64 executable with 1 to 4,096 page-aligned, nonempty load segments. The writer sorts the mappings, sets physical addresses to the virtual addresses and omits section headers. It requires a valid entry and disjoint ranges.

### `elf.segments`

Get the program headers including byte offsets, file lengths, memory sizes and permissions.

### `elf.plan`

Check a static executable at its requested address or a position-independent image with a load bias. Reject overlaps, address wrap, excess mapped bytes, writable executable segments, dynamic loaders, interpreters and thread-local storage. The entry must land in file-backed executable data. The caller chooses a memory budget and remains responsible for machine and address-space policy.

## Inspect a static library

A traditional `ar` archive aligns each member to an even byte. This example has one three-byte entry and its padding byte.

```rustv playground
use std elf;
use std buffer;
use std bytes;
use std encoding;

fn main() -> result<unit> {
    let header = buffer.build(60, 32, [
        buffer.Patch(0, b"one/"), buffer.Patch(48, b"3"),
        buffer.Patch(58, hex"600a")
    ])?;
    let archive = bytes.join([b"!<arch>\n", header, b"abc\n"], b"");
    let entries = elf.archive(archive)?;
    print(entries[0].name + " = " + encoding.text(entries[0].data)?);
    ok(())
}
```

```text
one = abc
```

### `elf.archive`

Read up to 65,536 member headers from an archive of at most 128 MiB. Support short names, GNU string tables and BSD inline names. Skip symbol directories and alignment bytes. Thin archives and external file references are unsupported.
