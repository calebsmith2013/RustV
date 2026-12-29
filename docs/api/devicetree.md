# Read and build devicetree blobs

Import `use std devicetree;` to read the flattened devicetree (DTB) that ARM, RISC-V and PowerPC firmware pass to a kernel. A blob describes memory, processors, buses and devices with their addresses and interrupts. QEMU saves the blob of a virtual machine with `-machine virt,dumpdtb=virt.dtb`, and `dtc -I dtb -O dts` prints it as source. Parsing follows chapter 5 of the [Devicetree Specification v0.4](https://github.com/devicetree-org/devicetree-specification/releases/tag/v0.4) and checks every offset, alignment, name and nesting level before returning a tree. The [module is written in RustV](../../core/devicetree/devicetree.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly.

## Find memory and the console

A canonical path starts at `/` and spells every node name in full, such as `/memory@80000000`. `find` also accepts a component without its unit address when the name is unique enough, and a path that starts with an alias from `/aliases`. The example builds a small board so it runs anywhere. In a real tool, read the bytes with [`fs.read_bounded`](fs.md#compare-whole-file-reads) instead.

```rustv
use std devicetree as dt;
use std encoding;

fn main() -> result<unit> {
    let cells = dt.encode_cells([2])?;
    let blob = dt.encode([
        dt.Entry("/", [dt.Property("#address-cells", cells), dt.Property("#size-cells", cells)]),
        dt.Entry("/chosen", [dt.Property("bootargs", dt.encode_strings(["console=ttyS0 root=/dev/vda"])?)]),
        dt.Entry("/aliases", [dt.Property("serial0", dt.encode_strings(["/soc/serial@10000000"])?)]),
        dt.Entry("/memory@80000000", [dt.Property("device_type", dt.encode_strings(["memory"])?),
            dt.Property("reg", dt.encode_regions([dt.Region(0x80000000, 0x10000000)], 2, 2)?)]),
        dt.Entry("/soc", [dt.Property("#address-cells", cells), dt.Property("#size-cells", cells)]),
        dt.Entry("/soc/serial@10000000", [dt.Property("compatible", dt.encode_strings(["ns16550a"])?),
            dt.Property("reg", dt.encode_regions([dt.Region(0x10000000, 0x100)], 2, 2)?)])],
        list<dt.Region>(), 0)?;

    let tree = dt.parse(blob)?;
    for ram in dt.memory(tree)? {
        print(f"RAM at 0x{encoding.hex_int(ram.address)}, {ram.size / 1048576} MiB");
    }
    print(option_unwrap_or(dt.bootargs(tree), "no command line"));
    let console = option_ok_or(dt.find(tree, "serial0"), "no serial0 alias")?;
    let uart = dt.regions(tree, console)?;
    print(f"{console} at 0x{encoding.hex_int(uart[0].address)}");
    print(text_join(dt.compatible(tree, "ns16550a"), ", "));
    print(option_unwrap_or(dt.find(tree, "/memory"), "no memory node"));
    ok(())
}
```

```text
RAM at 0x80000000, 256 MiB
console=ttyS0 root=/dev/vda
/soc/serial@10000000 at 0x10000000
/soc/serial@10000000
/memory@80000000
```

Change the alias to `/soc/serial@20000000` and `find` returns `none()`, so the program stops with `no serial0 alias`.

### `devicetree.parse`

`parse(bytes blob) -> result<devicetree.Tree>` accepts versions 16 and 17 and ignores bytes after the size in the header. It rejects overlapping or misaligned blocks, a named or repeated root, unknown tokens, names with a slash or control character, repeated sibling or property names, properties after a subnode, more than 64 levels or 65,536 nodes and blobs over 64 MiB.

### `devicetree.find`

`find(devicetree.Tree tree, text path) -> option<text>` returns the canonical path. An exact path wins. Otherwise each component matches a full name or, without `@`, the first sibling with that name before its unit address. A path without a leading slash starts with an alias.

### `devicetree.memory`

`memory(devicetree.Tree tree) -> result<list<devicetree.Region>>` collects the `reg` ranges of enabled nodes whose `device_type` is `memory`, in document order.

### `devicetree.bootargs`

`bootargs(devicetree.Tree tree) -> option<text>` returns the single string in `/chosen/bootargs`.

### `devicetree.regions`

`regions(devicetree.Tree tree, text path) -> result<list<devicetree.Region>>` decodes a node's `reg` property with the parent's `#address-cells` and `#size-cells`, which default to 2 and 1. A node without `reg` gives an empty list. Addresses and sizes can use up to two cells each.

### `devicetree.compatible`

`compatible(devicetree.Tree tree, text value) -> list<text>` lists every node whose `compatible` string list contains the value, in document order.

## Walk nodes and properties

Each node has properties followed by child nodes. A `phandle` property gives a node a number that other nodes use to refer to it, for example an `interrupt-parent`. Property values are raw bytes; decode them with `cells` or `strings` according to the binding.

```rustv
use std devicetree as dt;

fn main() -> result<unit> {
    let okay = dt.encode_strings(["okay"])?;
    let blob = dt.encode([
        dt.Entry("/cpus/cpu@0", [dt.Property("device_type", dt.encode_strings(["cpu"])?), dt.Property("status", okay)]),
        dt.Entry("/cpus/cpu@1", [dt.Property("device_type", dt.encode_strings(["cpu"])?),
            dt.Property("status", dt.encode_strings(["disabled"])?)]),
        dt.Entry("/soc/plic@c000000", [dt.Property("phandle", dt.encode_cells([3])?),
            dt.Property("compatible", dt.encode_strings(["sifive,plic-1.0.0", "riscv,plic0"])?)]),
        dt.Entry("/soc/serial@10000000", [dt.Property("interrupt-parent", dt.encode_cells([3])?),
            dt.Property("interrupts", dt.encode_cells([10])?)])],
        [dt.Region(0x80000000, 0x200000)], 1)?;

    let tree = dt.parse(blob)?;
    let h = dt.header(tree);
    print(f"version {h.version}, boot CPU {h.boot_cpu}, {h.size} bytes");
    print(f"{list_len(dt.paths(tree))} nodes, {list_len(dt.reserved(tree))} reserved range");
    for cpu in dt.children(tree, "/cpus")? { print(f"{cpu} enabled: {dt.enabled(tree, cpu)}"); }
    let link = option_ok_or(dt.property(tree, "/soc/serial@10000000", "interrupt-parent"), "no parent")?;
    let controller = option_ok_or(dt.phandle(tree, dt.cells(link)?[0]), "unknown phandle")?;
    print(controller);
    for p in dt.properties(tree, controller)? {
        if p.name == "compatible" { print(text_join(dt.strings(p.value)?, " | ")); }
    }
    ok(())
}
```

```text
version 17, boot CPU 1, 430 bytes
7 nodes, 1 reserved range
/cpus/cpu@0 enabled: true
/cpus/cpu@1 enabled: false
/soc/plic@c000000
sifive,plic-1.0.0 | riscv,plic0
```

The encoder created the root, `/cpus` and `/soc` automatically, which is why there are seven nodes.

### `devicetree.header`

`header(devicetree.Tree tree) -> devicetree.Header` returns the version, last compatible version, physical ID of the boot CPU and total size from the header.

### `devicetree.paths`

`paths(devicetree.Tree tree) -> list<text>` lists every canonical path in document order, starting with `/`.

### `devicetree.reserved`

`reserved(devicetree.Tree tree) -> list<devicetree.Region>` returns the memory reservation block, which firmware uses for ranges a kernel must not allocate.

### `devicetree.children`

`children(devicetree.Tree tree, text path) -> result<list<text>>` lists the direct children of a node in document order. An unknown path returns an error.

### `devicetree.enabled`

`enabled(devicetree.Tree tree, text path) -> bool` is true when a node exists and its `status` is absent, `okay` or `ok`.

### `devicetree.property`

`property(devicetree.Tree tree, text path, text name) -> option<bytes>` returns one raw property value, or `none()` when the node or property is missing. An empty value marks a boolean property that is present.

### `devicetree.phandle`

`phandle(devicetree.Tree tree, int handle) -> option<text>` finds the node whose `phandle` or legacy `linux,phandle` property holds the handle. Zero and `0xffffffff` are never valid handles.

### `devicetree.cells`

`cells(bytes value) -> result<list<int>>` splits a value into big-endian 32-bit cells. The length must be a multiple of four.

### `devicetree.properties`

`properties(devicetree.Tree tree, text path) -> result<list<devicetree.Property>>` returns a node's properties in blob order.

### `devicetree.strings`

`strings(bytes value) -> result<list<text>>` splits a NUL-terminated string list such as `compatible`. An empty value gives an empty list. A missing final NUL or invalid UTF-8 is an error.

## Edit and write a blob

`entries` converts a tree into editable nodes. `encode` writes version 17 with the reservation block, structure block and a string table that stores each property name once. Parents that are not listed are created without properties. Use it to add a command line or memory node before booting a kernel under QEMU or U-Boot.

```rustv
use std devicetree as dt;

fn main() -> result<unit> {
    let two = dt.encode_cells([2])?;
    let original = dt.encode([
        dt.Entry("/", [dt.Property("#address-cells", two), dt.Property("#size-cells", two)]),
        dt.Entry("/chosen", [dt.Property("bootargs", dt.encode_strings(["quiet"])?)])],
        list<dt.Region>(), 0)?;

    let mut nodes = list<dt.Entry>();
    for node in dt.entries(dt.parse(original)?) {
        if node.path == "/chosen" {
            push(nodes, dt.Entry(node.path, [dt.Property("bootargs", dt.encode_strings(["console=ttyAMA0"])?)]));
        } else {
            push(nodes, node);
        }
    }
    push(nodes, dt.Entry("/memory@40000000", [
        dt.Property("device_type", dt.encode_strings(["memory"])?),
        dt.Property("reg", dt.encode_regions([dt.Region(0x40000000, 0x20000000)], 2, 2)?)]));
    let blob = dt.encode(nodes, [dt.Region(0x40000000, 0x100000)], 0)?;

    let tree = dt.parse(blob)?;
    print(option_unwrap_or(dt.bootargs(tree), ""));
    print(text_join(dt.paths(tree), " "));
    print(f"{dt.memory(tree)?[0].size >> 20} MiB, first {dt.reserved(tree)[0].size >> 10} KiB reserved");
    print(f"{is_err(dt.encode_cells([0x100000000]))} {is_err(dt.encode([dt.Entry(\"/a/\", [])], [], 0))}");
    ok(())
}
```

```text
console=ttyAMA0
/ /chosen /memory@40000000
512 MiB, first 1024 KiB reserved
true true
```

Encoding the entries of a parsed tree with its reservations and boot CPU reproduces a blob written by `encode` byte for byte.

### `devicetree.Entry`

`Entry(text path, list<devicetree.Property> properties)` names one node by its canonical path and lists its properties in output order.

### `devicetree.Property`

`Property(text name, bytes value)` is one named value. Names are 1 to 255 printable ASCII bytes without a slash.

### `devicetree.Region`

`Region(int address, int size)` is a physical range in a memory reservation or a decoded `reg` property.

### `devicetree.entries`

`entries(devicetree.Tree tree) -> list<devicetree.Entry>` lists every node in document order with its properties, ready for `encode`.

### `devicetree.encode`

`encode(list<devicetree.Entry> nodes, list<devicetree.Region> reserved, int boot_cpu) -> result<bytes>` writes a blob. Children follow the order in which their paths first appear. It rejects malformed paths, repeated nodes or property names, a reservation at address zero with size zero, ranges that wrap and a boot CPU ID above 32 bits.

### `devicetree.encode_cells`

`encode_cells(list<int> values) -> result<bytes>` writes 32-bit big-endian cells. A value above `0xffffffff` is an error.

### `devicetree.encode_strings`

`encode_strings(list<text> values) -> result<bytes>` writes each string followed by a NUL byte. A string that contains NUL is an error.

### `devicetree.encode_regions`

`encode_regions(list<devicetree.Region> regions, int address_cells, int size_cells) -> result<bytes>` writes a `reg` value. Each count can be 0 to 2, and at least one must be nonzero. A value that does not fit its cells is an error.
