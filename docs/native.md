# Call RustV from C and C++

Move a calculation into RustV while keeping a C application in charge of the window. The compiler can generate both a static archive and a C header from the same RustV files. This works in the core Linux SDK and the LanternEngine SDK.

## Animate a marker

The [glide example](../examples/embedded/glide.rv) moves a point from a start position to a target. It accelerates at the beginning and slows down near the end. A C game can supply the elapsed fraction of the animation on each frame.

```rustv
copy struct Point(f32 x, f32 y);

fn ease(f32 t) -> f32 {
    let s = clamp(t, 0.0, 1.0);
    return s * s * (3.0 - 2.0 * s);
}

export fn glide(Point start, Point target, f32 progress) -> Point {
    let s = ease(progress);
    return Point(start.x + (target.x - start.x) * s,
                 start.y + (target.y - start.y) * s);
}
```

Use the compiler in the RustV tree for the following commands. In an installed SDK, run `./rustv1` in place of `build/rustv1`. A C compiler is needed to compile the host.

```sh
mkdir -p out
build/rustv1 emit-header examples/embedded/glide.rv -o out/glide.h
build/rustv1 build-lib examples/embedded/glide.rv -o out/glide.a
cc -std=c99 -Iout examples/embedded/glide.c out/glide.a -lm -o out/glide
out/glide
```

The [C program](../examples/embedded/glide.c) calls `rv_glide` five times. It prints these pixel coordinates.

```text
16 8
26 13
48 24
70 35
80 40
```

For a C++ caller, include the same header. It supplies `extern "C"`. For multiple source files, pass all of them to both commands. Regenerate the header with the archive when you change a signature. Repeating `emit-header` with the same declarations preserves the file modification time.

## Choose a public interface

Write `export fn` on functions you intend to call. Helpers such as `ease` stay internal. The compiler prefixes the external names of functions and records with `rv_` and field names with `p_`. Choose distinct names across libraries in the same process. A record crossing this boundary needs a nonempty `copy struct` with fields from the table below.

| RustV type | Generated C type |
| --- | --- |
| `int` | `uint64_t` |
| `i64` | `int64_t` |
| `u8`, `u16`, `u32` | `uint8_t`, `uint16_t`, `uint32_t` |
| `i8`, `i16`, `i32` | `int8_t`, `int16_t`, `int32_t` |
| `f32` | `float` |
| `f64` | `double` |
| `bool` parameter or record field | `bool` |
| `bool` return value | `uint8_t` containing exactly 0 or 1 |
| `unit` as a return type | `void` |
| `copy struct Point(...)` | `rv_Point` with C layout |

Records pass by value. Nested records appear in the header before their first use. Avoid hand-written packing rules or changing the layout with preprocessor options. Keep text, collections, enums and ownership inside the host. Translate optional results into a flag and a value if the caller needs both.

## Build and runtime

`build-lib` builds optimized, synchronous code with checked integer arithmetic. No Rust project, package registry or task executor is needed by the C program. The build still uses the Rust backend. The Linux SDK bundles that backend. Link with `-lm` for math functions.

You can use arithmetic, loops, branching, private functions, records and `use std math;`. Use `math.integer` for exact conversion or `math.truncate_u64` to drop fractional units after checking the range. Format numbers in the host application because `math.fixed64` allocates text. Range-check untrusted numbers before arithmetic. A panic such as integer division by zero aborts the host process. Use `math.checked_div` and handle `none()` for a zero divisor or signed overflow. The [integer overflow operations](api/math.md#choose-an-overflow-policy) and [bit operations](api/math.md#shift-and-rotate-a-word) also work in freestanding code.

The [native interface tests](../tests/interop/native_library.py) build and run C99 and C++17 callers with all three compiler stages. Run `make check-bootstrap` from the source tree. Use `emit-sync` for a [Rust host with callbacks](embedded.md). In that mode exported functions are ordinary synchronous module functions. The browser playground runs application code and cannot link native archives.

Programs using only the built-in byte or typed buffer operations can
compile without the OS and image kernels. Import `native` as usual.
Calls such as `native.read_uint`, record types such as `native.JsonToken`
and image decoders bring in their supporting code automatically.

## Keep fixed arrays local

Both `build-lib` and `emit-sync --slices` support local [fixed-size arrays](language.md#fixed-size-arrays). A kernel can keep a small histogram on the stack, including when building without an allocator.

```rustv
use native;

export fn nibble_count(native.View input, int nibble) -> int {
    let mut counts = array[0; 16];
    for i in 0..native.length(input) {
        counts[native.u8(input, i) >> 4] += 1;
    }
    let some(n) = array_get(counts, nibble) else { return 0; };
    return n;
}
```

Array lengths are part of the type. Use ordinary indexing for a known in-bounds position and `array_get` for input from a caller. Pass a borrowed buffer across the C or Rust boundary. `array_to_list` needs a hosted runtime. For variable storage in a native call, [initialize a local heap](api/native.md#allocate-temporary-buffers-in-a-workspace) in a separate buffer.

The [firmware table readers](api/native.md#inspect-a-firmware-snapshot) also work on borrowed views. You can validate a captured ACPI table from a file on the host and call the same reader in a freestanding kernel.

Use the [PCI readers](api/native.md#inspect-a-pci-inventory) on borrowed configuration snapshots to decode device IDs, bridge windows, BARs and interrupt capabilities. The [kernel guide](kernels.md#collect-pci-devices) shows how to obtain them from firmware.

## Borrow a byte buffer

A host can pass image rows, sample data or arrays of C points to a native library. Include `use native;` in each file that uses the memory helpers. Pass borrowed windows directly as `native.View` or `native.Buffer`. The compiler rejects them in exported record fields. A function with no borrowed parameters can also [return a static view](#return-a-read-only-table).

```rustv
use native;

export fn brighten(native.Buffer row, int amount) {
    let source = native.view(row);
    let gain = if amount > 255 { 255 } else { amount };
    for i in 0..native.length(source) {
        let value = native.u8(source, i) + gain;
        let channel = if value > 255 { 255 } else { value };
        native.put_u8(row, i, channel);
    }
}
```

In C, initialize a buffer with a pointer and its byte count. The caller owns the bytes throughout the call.

```c
uint8_t samples[] = {0, 80, 240};
RustV_Buffer row = {samples, sizeof samples};
rv_brighten(row, 24);
/* samples now holds 24, 104 and 255 */
```

- `RustV_View` carries a `const uint8_t *` and a `uint64_t` byte count. `RustV_Buffer` has a writable pointer. Use `native.view(buffer)` to read back the same bytes.
- `native.length(view)` and `native.capacity(buffer)` count bytes. Null pointers and lengths above the target's signed pointer range have length zero.
- Read at a byte offset with `native.u8(view, i)`. The other suffixes are `i8`, `u16`, `i16`, `u24`, `i24`, `u32`, `i32`, `u64`, `i64`, `f32` and `f64`. Unsigned reads return `int`, signed reads return `i64`, and floating-point reads return the indicated precision. Multi-byte values use the host's byte order. Unaligned reads and writes are supported.
- The packed forms read or write exactly three bytes. `native.u24(view, offset)` reads a packed RGB word. `native.i24(view, offset)` sign-extends a two’s-complement 24-bit sample to `i64`. The last pixel or sample needs no padding. `native.put_u24` and `native.put_i24` store the low 24 bits in host byte order.
- `native.little_endian()` tells you the target's byte order. To read big-endian sensor data, call `native.u16(view, i)` and apply `math.swap_bytes16` to the result on little-endian machines.
- Write using the corresponding `native.put_u8(buffer, i, value)` form. Integer writes keep the low bits of the destination width. Out-of-bounds reads return zero. Out-of-bounds writes return false and leave the entire buffer unchanged.
- The host must supply a live allocation covering the advertised length, initialized bytes for reads and writable space for stores. Keep other threads from touching bytes that may be modified. Bounds checks cannot verify a pointer's provenance or the allocation size. Overlapping spans are allowed within a call, so a write is visible to the next read.

For packed binary formats, use [explicit byte orders and bit fields](api/native.md#read-packed-fields-without-a-heap). These functions return an option for reads and reject writes that would truncate a high bit. [Surface operations](api/native.md#draw-on-a-linear-framebuffer) work with a pixel pitch and a borrowed byte buffer. The same helpers work in [freestanding kernels](kernels.md), static libraries and synchronous slice modules.

## Match a byte signature

In a file with `use native;`, `b"..."` and `hex"..."` denote read-only `native.View` values. They borrow static data and need no allocator. The first form uses UTF-8 and the second takes pairs of hexadecimal digits. Neither appends a zero byte.

```rustv
use native;

export fn is_png(native.View image) -> bool {
    return native.equal(native.slice(image, 0, 8), hex"89504e470d0a1a0a");
}

export fn left_stick(native.View axis) -> bool {
    return native.equal_ascii_case(axis, b"leftx");
}
```

`native.equal` checks the length and every byte. `native.equal_ascii_case` ignores case for the 26 English letters and compares all other bytes exactly. These operations work on arbitrary binary data including embedded zeros. Use `native.copy` to write a literal to a caller’s buffer.

## Borrow typed arrays

For samples, weights or token IDs, pass an array directly. All lengths,
offsets and region sizes in the typed APIs count elements. A C caller
initializes the two fields `data` and `count`. The pointer must refer to
initialized elements of the indicated type and remain valid throughout
the call. The caller grants the function exclusive access to buffers
for writing. A null pointer or a count whose byte length exceeds the
addressable range is treated as empty.

| RustV input and output | C element | Rust input and output |
| --- | --- | --- |
| `native.F32View`, `native.F32Buffer` | `float` | `&[f32]`, `&mut [f32]` |
| `native.F64View`, `native.F64Buffer` | `double` | `&[f64]`, `&mut [f64]` |
| `native.U32View`, `native.U32Buffer` | `uint32_t` | `&[u32]`, `&mut [u32]` |

For example, `RustV_F32View input = { samples, 256 };` lends 256 samples.
Use `native.f32_get(input, 1)` to read the second sample. The generated
Rust interface accepts a slice of the same samples, with no conversion or
allocation. Writable regions can overlap inside RustV. A view of a buffer
always reads its latest contents. Only private helpers may return borrowed
arrays. See the [typed array examples](api/native.md#scale-a-row-of-samples).

## Return a read-only table

A color filter, audio curve or set of sprite indices can live inside the library. Use `native.table_f32` for a fixed array of floats. Every call sees the same data without an allocation or a copy.

```rustv
use native;

export fn weights(bool soften) -> native.View {
    if soften { return native.table_f32(0.25, 0.5, 0.25); }
    return native.table_f32(0.0, 1.0, 0.0);
}
```

Each table needs one or more numeric literals. The suffix can be `u8`, `i8`, `u16`, `i16`, `u32`, `i32`, `u64`, `i64`, `f32` or `f64`. For example, `native.table_i16(-32768, 0, 32767)` contains six bytes. Values must fit. Use a decimal point for floating-point values. Table elements use the target’s byte order.

An exported function returning `native.View` may take scalars and value records. It cannot take a view or buffer. A byte literal or a slice of a table works too. A writable buffer can never be returned across this boundary.

In C, `rv_weights(true)` returns a `RustV_View`. Its `size` counts bytes. Its data stays valid until the library unloads. Never write or free it. A complete numeric table has the natural alignment of its element type. For a slice at an arbitrary offset, read with `memcpy`.

```c
RustV_View weights = rv_weights(true);
if (weights.size == 3 * sizeof(float)) {
    const float *values = (const float *)weights.data;
    printf("%.2f\n", values[1]);  /* 0.50 */
}
```

With `emit-sync --slices`, the Rust function returns `&'static [u8]`. For example, `f32::from_ne_bytes(rv_weights(true)[4..8].try_into().unwrap())` reads the middle weight.

## Work with a whole row

Use a smaller window into a buffer to keep a drawing operation inside a row. The window borrows the original memory. Changes are visible immediately.

```rustv
use native;

export fn paint_strip(native.Buffer pixels, int start) -> bool {
    let row = native.region(pixels, start, 32);
    // Eight 32-bit pixels with a two-pixel highlight.
    if !native.fill_u32(row, 0, 8, 0x142d48ff) { return false; }
    if !native.fill_u32(row, 4, 2, 0xffcb77ff) { return false; }
    return native.copy(row, 20, native.view(row), 4, 8);
}
```

| Operation | Effect |
| --- | --- |
| `native.slice(view, offset, bytes)` | Read-only window, empty if the range is invalid |
| `native.region(buffer, offset, bytes)` | Writable window with the same bounds rule |
| `native.copy(dst, to, src_view, from, bytes)` | Move a range, preserving the original source bytes even when the spans overlap |
| `native.swap(buffer, a, b, bytes)` | Exchange two disjoint ranges in one buffer. Identical ranges succeed. Partial overlap fails. |
| `native.fill_u32(buffer, offset, count, value)` | Repeat a value `count` times. Other widths are `u8`, `u16`, `u24` and `u64`. |

Offsets and window lengths always count bytes. A fill counts elements. For example, `fill_u24` with count 10 writes 30 bytes using the low 24 bits of the value in native byte order. These operations accept unaligned addresses. Copy, swap and fill check the entire range before writing, return false on failure and accept a zero count at the end of a buffer.

## Convert a row of words

Use `native.map_words` to change the format of a row in one pass. A word is a group of 1 to 8 bytes in the host's byte order. This example copies visible pixels to an RGB565 surface and skips pixels whose alpha is zero. Change the input colors to try a different conversion.

```rustv
use native;

fn to_565(int rgba, int minimum) -> option<int> {
    if (rgba & 255) < minimum { return none(); }
    let r = (rgba >> 27) & 31;
    let g = (rgba >> 18) & 63;
    let b = (rgba >> 11) & 31;
    return some((r << 11) | (g << 5) | b);
}

export fn stripe(native.Buffer output) -> bool {
    let row = native.table_u32(0xffffffff, 0x00000000, 0xff0000ff);
    return native.map_words(row, 4, output, 2, 1, to_565);
}
```

Pass six writable bytes initialized to zero. Read back three native-endian 16-bit values. White becomes `0xffff`, transparent leaves the middle word at `0x0000` and red becomes `0xf800`.

The arguments are the input view, bytes per input word, output buffer, bytes per output word, a value shared by every call and the conversion function. Here `1` is the minimum alpha. Use a `copy struct` for several settings. The function takes an `int` word and the settings. Return an `int` to write every word or `option<int>` to skip a write with `none()`. Only the low bytes that fit in the output word are stored.

The two spans must contain the same number of whole words. Invalid widths or lengths return `false` before calling the converter or writing anything. Two empty spans with valid widths succeed. Use `native.slice` and `native.region` to leave padding outside the row.

Conversion proceeds from the first word to the last. An in-place conversion of equal widths reads each word before replacing it. When partially overlapping spans share bytes, a later read can see an earlier write. Use separate buffers for expansion.

## Mix two rows

Use `native.combine_words` when the old output matters. Here a row of four eight-bit light levels fades halfway toward a new row. In a host program, pass four initialized bytes set to 10. The new values are 5, 37, 69 and 132.

```rustv
use native;

fn mix(int sample, int old, int percent) -> int {
    return (sample * percent + old * (100 - percent)) / 100;
}

export fn fade(native.Buffer lights) -> bool {
    let target = native.table_u8(0, 64, 128, 255);
    return native.combine_words(target, 1, lights, 1, 50, mix);
}
```

The callback receives the next input word, the current output word and your settings, in that order. Initialize all output bytes before calling it, including bytes a callback might skip with `none()`. The same widths, bounds, byte order and forward traversal rules apply as for `map_words`. Each callback sees both complete words before the result is stored. Use `map_words` for a write-only destination.

## Call from a safe Rust host

Use `emit-sync --slices` on the same source files you pass to `build-lib`. This form generates a Rust module for a desktop application or a WebAssembly build. It takes `&[u8]` for a `native.View` and `&mut [u8]` for a `native.Buffer`. Only `export fn` entry points and the records in their signatures are visible.

Save the `brighten` example above as `bright.rv`. Create `main.rs` beside it.

```rust
#![forbid(unsafe_code)]
include!("bright.rs");

fn main() {
    let mut row = [0, 80, 240];
    rustv::rv_brighten(&mut row, 24);
    assert_eq!(row, [24, 104, 255]);
}
```

```sh
rustv1 emit-sync --slices bright.rv -o bright.rs
rustc --edition=2021 main.rs -o bright
./bright
```

The generated module depends only on Rust's standard library. The host owns the bytes. To work in place, accept one buffer and call `native.view(buffer)` inside the RustV function. Rust's borrowing rules prevent passing overlapping writable slices as separate arguments. Within a call, views of the same buffer see each other's writes. The generated Rust module uses `Cell` for that shared access and compiles with `forbid(unsafe_code)`.

Private helpers can return a `native.View` backed by a byte literal. They can also return a view or writable region borrowed from their arguments. The generated Rust code limits that borrow to the shortest input lifetime. The [static return rule](#return-a-read-only-table) applies at the exported boundary.

```rustv
use native;

fn digits(bool upper) -> native.View {
    if upper { return b"0123456789ABCDEF"; }
    return b"0123456789abcdef";
}

export fn hex_digit(int nibble, bool upper) -> int {
    return native.u8(digits(upper), nibble & 15);
}
```

The same slice wrapper works inside a `#![no_std]` Rust crate when all
operations are available in `core`. Byte windows, typed buffers, integer
arithmetic, floating-point bit conversions and comparisons need no allocator
or external library. Scalar `math` functions including `math.sqrt64`,
`math.sin`, `math.ln64` and `math.pow64` also work in a `no_std` slice
library. Both native interfaces use the RustV square root for the built-in
`sqrt`, including libraries that do not import `math`.

Use ordinary `emit-sync` for application callbacks with strings, collections and LanternEngine types. The `--slices` option follows the stricter native-library interface and supports `use native;` and `use std math;`.
