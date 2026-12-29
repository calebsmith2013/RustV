# Read and build Multiboot2 boot information

Import `use std multiboot as mb;` to work with the [Multiboot2 specification](https://www.gnu.org/software/grub/manual/multiboot2/multiboot.html) used by GRUB's `multiboot2` command and by Limine. A kernel image carries a header in its first 32,768 bytes. The loader puts the magic value `0x36d76289` in `EAX` and the physical address of the boot information in `EBX`, then jumps to the kernel in 32-bit protected mode. The boot information lists the command line, loaded modules, the memory map, the framebuffer and firmware tables as tags. QEMU's `-kernel` option only loads the older Multiboot format, so boot a Multiboot2 kernel from a GRUB image instead.

This module checks a header in a built kernel and parses boot information that a kernel has copied out of memory, for example in a test that replays what the loader sent. It also writes both structures so hosted tests can feed a kernel's boot code without a loader. Fields are little-endian. The framebuffer tag uses the layout in GRUB's `multiboot2.h`, which has a 16-bit reserved field and a 16-bit palette size. The [module is written in RustV](../../core/multiboot/multiboot.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly.

## Read the boot information

`parse` checks every tag that this module decodes, so the queries return values without failing. The example writes a small structure first so it runs anywhere.

```rustv
use std multiboot as mb;
use std encoding;

fn main() -> result<unit> {
    let data = mb.encode([
        mb.command_tag("console=ttyS0 root=/dev/vda")?,
        mb.loader_tag("GRUB 2.12")?,
        mb.module_tag(mb.Module(0x200000, 0x2a0000, "initrd"))?,
        mb.basic_memory_tag(mb.BasicMemory(639, 523136))?,
        mb.memory_map_tag([mb.Region(0, 0x9fc00, 1), mb.Region(0x9fc00, 0x400, 2),
            mb.Region(0x100000, 0x1fee0000, 1), mb.Region(0x1ffe0000, 0x20000, 3)])?])?;

    let info = mb.parse(data)?;
    print(option_unwrap_or(mb.command_line(info), ""));
    print(option_unwrap_or(mb.loader_name(info), "unknown loader"));
    for m in mb.modules(info) {
        print(f"{m.command}: {(m.end - m.start) / 1024} KiB at 0x{encoding.hex_int(m.start)}");
    }
    let mut usable = 0;
    for r in mb.memory_map(info) {
        if r.kind == 1 { usable += r.size; }
    }
    print(f"{usable / 1048576} MiB available");
    if let some(basic) = mb.basic_memory(info) {
        print(f"{basic.lower} KiB low memory, {basic.upper / 1024} MiB above 1 MiB");
    }
    ok(())
}
```

```text
console=ttyS0 root=/dev/vda
GRUB 2.12
initrd: 640 KiB at 0x200000
511 MiB available
639 KiB low memory, 510 MiB above 1 MiB
```

Kernels should trust the memory map rather than the basic memory tag. Entries can overlap, so take reserved ranges out of available ones before handing pages to an allocator.

### `multiboot.parse`

`parse(bytes data) -> result<multiboot.Info>` reads the size in the first word and ignores bytes after it. It rejects a size below 16 bytes or above 64 MiB, tags that overrun the structure or are shorter than 8 bytes, a missing end tag, unterminated or non-UTF-8 strings, modules that end before they start, memory maps with entries smaller than 24 bytes or not a multiple of 8, ranges that wrap past the top of memory, short fixed-size tags and unknown framebuffer types. Unknown tag types are kept as raw bytes.

### `multiboot.command_line`

`command_line(multiboot.Info info) -> option<text>` returns the kernel command line from tag 1.

### `multiboot.loader_name`

`loader_name(multiboot.Info info) -> option<text>` returns the loader name from tag 2.

### `multiboot.modules`

`modules(multiboot.Info info) -> list<multiboot.Module>` lists every module tag in order.

### `multiboot.memory_map`

`memory_map(multiboot.Info info) -> list<multiboot.Region>` decodes the first memory map tag. It honors the entry size in the tag, so loaders that write longer entries still work.

### `multiboot.basic_memory`

`basic_memory(multiboot.Info info) -> option<multiboot.BasicMemory>` returns the legacy lower and upper memory sizes from tag 4.

### `multiboot.Module`

`Module(int start, int end, text command)` is a module loaded at physical addresses `start` up to, but not including, `end`, with its command line.

### `multiboot.Region`

`Region(int address, int size, int kind)` is a memory map entry. Kind 1 is available RAM, 2 is reserved, 3 is reclaimable after reading the ACPI tables, 4 must be preserved across hibernation and 5 is defective memory.

### `multiboot.BasicMemory`

`BasicMemory(int lower, int upper)` gives the KiB of memory below 640 KiB and above 1 MiB, up to the first hole.

## Find the screen and firmware tables

A framebuffer has a pixel layout and a pitch, the number of bytes from one row to the next. `color` packs 8-bit red, green and blue into the value a kernel stores for one pixel. The ACPI tag is a copy of the root system description pointer that the kernel needs to find the other ACPI tables.

```rustv
use std multiboot as mb;
use std encoding;

fn main() -> result<unit> {
    let screen = mb.Framebuffer(0xfd000000, 4096, 1024, 768, 32, 1, [16, 8, 8, 8, 0, 8], []);
    let rsdp = hex"5253442050545220ef424f43485320003412fe1f";
    let info = mb.parse(mb.encode([mb.framebuffer_tag(screen)?, mb.Tag(14, rsdp),
        mb.Tag(12, mb.encode_words([0x7f9e5018, 0])?), mb.Tag(21, mb.encode_words([0x100000])?)])?)?;

    let fb = option_ok_or(mb.framebuffer(info), "no framebuffer")?;
    let orange = mb.color(fb, 255, 128, 0)?;
    let offset = 20 * fb.pitch + 10 * fb.bpp / 8;
    print(f"{fb.width}x{fb.height}: pixel 0x{encoding.hex_int(orange)} at byte {offset}");
    let table = option_ok_or(mb.rsdp(info), "no ACPI tables")?;
    let revision = table[15];
    let rsdt = mb.decode_words(table[16..20])?[0];
    print(f"ACPI revision {revision}, RSDT at 0x{encoding.hex_int(rsdt)}");
    print(f"EFI system table at 0x{encoding.hex_int(option_unwrap_or(mb.efi_system_table(info), 0))}");
    print(f"loaded at 0x{encoding.hex_int(option_unwrap_or(mb.load_base(info), 0))}");
    print(text_join([for t in mb.tags(info) { f"{t.kind}" }], " "));
    ok(())
}
```

```text
1024x768: pixel 0xff8000 at byte 81960
ACPI revision 0, RSDT at 0x1ffe1234
EFI system table at 0x7f9e5018
loaded at 0x100000
8 14 12 21
```

### `multiboot.framebuffer`

`framebuffer(multiboot.Info info) -> option<multiboot.Framebuffer>` decodes the first framebuffer tag.

### `multiboot.color`

`color(multiboot.Framebuffer fb, int red, int green, int blue) -> result<int>` scales each component to its channel width with rounding and shifts it into place. An indexed framebuffer gives the palette entry nearest in RGB space, preferring the lowest index on a tie. It rejects components above 255, EGA text mode, an empty palette and RGB channels that do not fit 64 bits.

### `multiboot.rsdp`

`rsdp(multiboot.Info info) -> option<bytes>` returns the ACPI 2.0 pointer from tag 15 when present, because it holds the 64-bit XSDT address, and otherwise the ACPI 1.0 pointer from tag 14.

### `multiboot.efi_system_table`

`efi_system_table(multiboot.Info info) -> option<int>` returns the 64-bit EFI system table pointer from tag 12, or the 32-bit one from tag 11.

### `multiboot.load_base`

`load_base(multiboot.Info info) -> option<int>` returns the physical address where the loader placed a relocatable image, from tag 21.

### `multiboot.tags`

`tags(multiboot.Info info) -> list<multiboot.Tag>` lists every tag except the end tag, in order, with its raw body.

### `multiboot.Framebuffer`

`Framebuffer(int address, int pitch, int width, int height, int bpp, int kind, list<int> channels, list<int> palette)` describes the screen. Kind 0 is indexed color, with `palette` holding `0xRRGGBB` values. Kind 1 is direct RGB, with `channels` holding the bit position and width of red, green and blue. Kind 2 is EGA text, where width and height count characters.

### `multiboot.Tag`

`Tag(int kind, bytes body)` is one boot information tag without its 8-byte type and size prefix.

## Build boot information for tests

`encode` writes the size, every tag on an 8-byte boundary and the end tag. Use it to give a kernel's boot code the structure a loader would pass. Encoding the tags of a parsed structure reproduces any structure that `encode` wrote.

```rustv
use std multiboot as mb;
use std bytes;

fn main() -> result<unit> {
    let items = [mb.command_tag("init=/sbin/init")?, mb.loader_tag("RustV test loader")?,
        mb.module_tag(mb.Module(0x400000, 0x401000, "font.psf"))?,
        mb.basic_memory_tag(mb.BasicMemory(639, 130048))?,
        mb.memory_map_tag([mb.Region(0, 0x9fc00, 1), mb.Region(0x100000, 0x7f00000, 1)])?,
        mb.framebuffer_tag(mb.Framebuffer(0xb8000, 160, 80, 25, 16, 2, [], []))?];
    let data = mb.encode(items)?;
    let same = mb.tags(mb.parse(data)?) == items;
    print(f"{bytes.len(data)} bytes, read back unchanged: {same}");
    let nul = mb.command_tag("a\0b");
    let backwards = mb.module_tag(mb.Module(2, 1, "x"));
    print(f"{is_err(nul)} {is_err(backwards)}");
    ok(())
}
```

```text
216 bytes, read back unchanged: true
true true
```

### `multiboot.encode`

`encode(list<multiboot.Tag> tags) -> result<bytes>` writes boot information of at most 64 MiB. Tag type 0 is reserved for the end tag and is an error.

### `multiboot.command_tag`

`command_tag(text line) -> result<multiboot.Tag>` writes tag 1. A line containing a NUL byte is an error.

### `multiboot.loader_tag`

`loader_tag(text name) -> result<multiboot.Tag>` writes tag 2. A name containing a NUL byte is an error.

### `multiboot.module_tag`

`module_tag(multiboot.Module item) -> result<multiboot.Tag>` writes tag 3. Addresses must fit 32 bits and `end` must not be below `start`.

### `multiboot.basic_memory_tag`

`basic_memory_tag(multiboot.BasicMemory memory) -> result<multiboot.Tag>` writes tag 4 with two 32-bit sizes.

### `multiboot.memory_map_tag`

`memory_map_tag(list<multiboot.Region> regions) -> result<multiboot.Tag>` writes tag 6 with 24-byte entries, version 0. A range that wraps past the top of memory is an error.

### `multiboot.framebuffer_tag`

`framebuffer_tag(multiboot.Framebuffer fb) -> result<multiboot.Tag>` writes tag 8 at the sizes GRUB uses. Indexed color needs an empty channel list and at most 65,535 palette entries. RGB needs six channel values and no palette. EGA text needs neither.

## Check a kernel image header

GRUB searches the first 32,768 bytes of the file for the magic value `0xe85250d6` on an 8-byte boundary. The header holds the architecture, its own length and a checksum, followed by tags that ask for information, a video mode or an entry point. A tag marked optional may be ignored by a loader that does not support it. In a real tool, read the kernel with [`fs.read_bounded`](fs.md#compare-whole-file-reads).

```rustv
use std multiboot as mb;
use std buffer as b;
use std bytes;

fn main() -> result<unit> {
    let header = mb.encode_header(0, [
        mb.HeaderTag(1, false, mb.encode_words([6, 8])?),
        mb.HeaderTag(5, true, mb.encode_words([1024, 768, 32])?),
        mb.HeaderTag(6, false, b"")])?;
    print(f"{bytes.len(header)}-byte header");

    let image = bytes.concat(b.fill(4096, 0)?, header);
    let found = mb.find_header(image)?;
    print(f"found at {found.offset} for architecture {found.architecture}");
    for tag in found.tags {
        let values = mb.decode_words(tag.body)?;
        let shown = if list_len(values) == 0 { "no fields" } else { text_join([for v in values { f"{v}" }], " ") };
        print(f"tag {tag.kind}, optional {tag.optional}: {shown}");
    }
    let shifted = bytes.concat(b.fill(4, 0)?, header);
    print(f"misaligned header rejected: {is_err(mb.find_header(shifted))}");
    ok(())
}
```

```text
72-byte header
found at 4096 for architecture 0
tag 1, optional false: 6 8
tag 5, optional true: 1024 768 32
tag 6, optional false: no fields
misaligned header rejected: true
```

Header tag 1 requests boot information tags by type, 2 gives load addresses for a non-ELF image, 3 gives the entry point, 4 sets console flags, 5 asks for a framebuffer mode, 6 asks for page-aligned modules, 7 keeps EFI boot services running, 8 and 9 give EFI i386 and amd64 entry points and 10 makes the image relocatable.

### `multiboot.find_header`

`find_header(bytes image) -> result<multiboot.Header>` returns the first header whose checksum matches for architecture 0 (i386) or 4 (32-bit MIPS). Candidates with a wrong checksum are skipped, as GRUB does. It rejects a header that ends after the first 32,768 bytes, is shorter than 24 bytes, has a tag shorter than 8 bytes or has no end tag of exactly 8 bytes.

### `multiboot.encode_header`

`encode_header(int architecture, list<multiboot.HeaderTag> tags) -> result<bytes>` writes the magic value, length, checksum, tags and end tag. It rejects architectures other than 0 and 4, tag types outside 1 to 65,535 and headers over 32,768 bytes.

### `multiboot.encode_words`

`encode_words(list<int> values) -> result<bytes>` writes 32-bit little-endian words for tag bodies. A value above `0xffffffff` is an error.

### `multiboot.decode_words`

`decode_words(bytes data) -> result<list<int>>` reads 32-bit little-endian words. A length that is not a multiple of 4 is an error.

### `multiboot.HeaderTag`

`HeaderTag(int kind, bool optional, bytes body)` is one header tag without its 8-byte prefix. Only bit 0 of the flags, the optional bit, is kept.
