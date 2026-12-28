# Borrow buffers and numeric arrays from a host

Use `use native;` in synchronous library code. Build these examples with `rustv1 build-lib example.rv -o example.a` and call the exported function from the host. See [Call RustV from C and C++](../native.md) for the header and caller contract. The host owns the allocation, must keep it live and must provide initialized readable data and writable space for stores. Offsets in `View` and `Buffer` count bytes. Multibyte operations support unaligned addresses and use host byte order. Typed numeric windows count elements.

## Compare binary markers

The host supplies a four-byte tag. A matching `RV` prefix may use either ASCII case, and the last two bytes must be zero and one. Try `hex"72760001"` for a match or `hex"52560002"` for a different version. The literals are read-only views in a native module.

```rustv
use native;

export fn recognized(native.View tag) -> bool {
    if native.length(tag) != 4 { return false; }
    let prefix = native.slice(tag, 0, 2);
    let version = native.slice(tag, 2, 2);
    return native.equal_ascii_case(prefix, b"RV") && native.equal(version, hex"0001");
}
```

### `native.equal`

Compare two views for the same length and identical byte contents. Embedded zeros are ordinary bytes. Two empty views compare equal, so check lengths first when an invalid slice must fail.

### `native.equal_ascii_case`

Compare two equally long byte sequences, ignoring case for ASCII letters A through Z. All other bytes must match exactly. There is no Unicode case conversion, text decoding or trailing terminator.

## Iterate UTF-8 in a borrowed byte window

This copies the final Unicode scalar from a host label to the start of a scratch buffer. It returns the number of bytes written. Check the whole input with `utf8_count` when accepting untrusted text. A single lookup only validates the bytes for that scalar.

```rustv
use native;

export fn last_character(native.View label, native.Buffer out) -> int {
    let some(count) = native.utf8_count(label) else { return 0; };
    if count == 0 { return 0; }
    let end = native.length(label);
    let some(start) = native.utf8_previous(label, end) else { return 0; };
    let some(code) = native.utf8_codepoint(label, start) else { return 0; };
    if native.utf8_width(label, start) > native.capacity(out) { return 0; }
    return native.put_utf8(out, 0, code);
}
```

### `native.utf8_width`

Return the length in bytes of the scalar beginning at a byte offset. The result is one to four, or zero if a complete scalar does not begin there. Check for zero before advancing a cursor.

### `native.utf8_codepoint`

Read one Unicode scalar as an optional integer. Embedded NUL produces `some(0)`. Invalid offsets, continuation bytes, truncated or overlong sequences, surrogates and values above U+10FFFF produce `none()`.

### `native.utf8_previous`

Return the starting byte offset of the scalar ending just before the given exclusive offset. Return `none()` at the start, beyond the view or when no valid scalar ends there. A reverse step looks back at most four bytes.

### `native.utf8_count`

Validate the complete view and return the number of Unicode scalars. An empty view yields `some(0)` and invalid UTF-8 yields `none()`. Combining marks count separately.

### `native.put_utf8`

Encode one Unicode scalar at a byte offset and return its length. An invalid scalar or insufficient space returns zero and leaves the entire buffer unchanged. No terminator is appended.

## Convert editor positions

A source editor often keeps UTF-8 byte offsets while its language server counts UTF-16 code units. Both calls here borrow the **UTF-8** line. A position between the two halves of the lantern has no matching byte boundary.

```rustv
use native;

export fn line_positions() -> bool {
    let line = b"A🏮B";
    return native.utf8_to_utf16_index(line, 5) == some(3) &&
           native.utf16_to_utf8_index(line, 3) == some(5) &&
           is_none(native.utf16_to_utf8_index(line, 2));
}
```

### `native.utf8_to_utf16_index`

Count the UTF-16 units in a UTF-8 prefix ending at a byte offset. An invalid prefix, a partial scalar or an offset beyond the view returns `none()`. The suffix can remain unread.

### `native.utf16_to_utf8_index`

Find the byte offset of a UTF-16 position in a UTF-8 view. An invalid prefix, a split surrogate pair or a position beyond the view returns `none()`. Positions start at zero.

## Work with UTF-16 bytes

Use these operations when the input itself contains UTF-16. Offsets and widths count bytes. Set `little` to `true` for little-endian storage. A byte order mark is an ordinary scalar. Use [encoding.decode_utf16](encoding.md) to decode a complete owned buffer.

```rustv
use native;

export fn copy_last(native.Buffer out) -> bool {
    let input = hex"41003dd86fdd";
    if native.utf16_count(input, true) != some(2) { return false; }
    let some(start) = native.utf16_previous(input, native.length(input), true)
        else { return false; };
    let some(code) = native.utf16_codepoint(input, start, true) else { return false; };
    let width = native.utf16_width(input, start, true);
    return native.put_utf16(out, 0, code, false) == width;
}
```

### `native.utf16_width`

Return the width of the scalar at a byte offset, either two or four bytes. A short input or an unpaired surrogate returns zero.

### `native.utf16_codepoint`

Read one scalar from a complete code unit or a valid surrogate pair. An unpaired surrogate, an invalid offset or a truncated unit returns `none()`. The offset can be unaligned.

### `native.utf16_previous`

Find the byte offset of the scalar ending just before an exclusive end offset. An invalid sequence, the beginning of the view or an end beyond its length returns `none()`.

### `native.utf16_count`

Count scalars over the complete view. Each valid pair counts once. Odd byte counts and unpaired surrogates return `none()`.

### `native.put_utf16`

Write a scalar and return the number of bytes written. An invalid scalar or insufficient space leaves the whole buffer unchanged and returns zero. No terminator is appended.

## Read JSON without a heap

A loader or device can read [JSON](https://www.rfc-editor.org/rfc/rfc8259.html)
from a borrowed byte window without allocating a tree. This example needs
at least 44 bytes of index space and two output bytes. Keep both buffers
separate from each other and from the input.

```rustv
use native;

export fn configuration(native.Buffer table, native.Buffer output) -> bool {
    let input = b"{\"mode\":\"on\"}";
    let some(layout) = native.json_index(input,table) else { return false; };
    if layout != native.JsonIndex(3,44,1) || layout.bytes > native.capacity(table) { return false; }
    let entries = native.view(table);
    let some(id) = native.json_member(input,entries,0,b"mode") else { return false; };
    let some(value) = native.json_token(input,entries,id) else { return false; };
    if value != native.JsonToken(8,12,3) || native.capacity(output) < 2 { return false; }
    let quoted = native.slice(input,value.start,value.end-value.start);
    if native.json_string(quoted,output) != some(2) { return false; }
    return native.equal(native.slice(native.view(output),0,2),b"on");
}
```

### `native.JsonIndex`

`tokens` counts every value and object key. `bytes` is the required table
capacity, eight header bytes plus twelve bytes per token. `depth` is the
largest number of simultaneously open arrays and objects. A scalar root
has depth zero.

### `native.JsonToken`

`start` and `end` select the half-open byte range of the original value,
including quotes or delimiters. `next` is the index after the whole value,
including its descendants. A number retains its original digits and exponent.

### `native.json_index`

Validate exactly one UTF-8 JSON value. Pass a zero-length table to measure
the required space. A short buffer still returns the exact size for a
valid document. Retry with enough space before using the table. Discard
partial output on failure. The two windows must not overlap.

The input may contain up to 2,147,483,647 bytes, 178,956,969 tokens and
64 open containers. The accepted whitespace bytes are space,
tab, CR and LF. Reject invalid UTF-8, unmatched surrogate escapes,
trailing commas and trailing non-whitespace. Object keys retain their
source order and duplicates.

### `native.json_token`

Use the same unchanged input and completed index throughout traversal.
Start at position zero. For an array, start at the following position
and step by each element's `next` until reaching the array's `next`.
An object alternates string keys with values. Out-of-range positions,
invalid byte ranges and non-advancing links return `none()`. Rebuild an
index from the document before using data from untrusted storage.

### `native.json_member`

Pass an object position and an unquoted UTF-8 key. Return the position
of its value only when exactly one direct member has that name. Escaped
and literal spellings compare by Unicode scalar, without normalization.
A missing key, ambiguous key or non-object returns `none()`.

### `native.json_string`

Pass the exact quoted token and a separate buffer. Decode escapes,
including surrogate pairs, and return the number of UTF-8 bytes required.
There is no trailing terminator. A short buffer receives a prefix ending
on a character boundary. Retry before reading the whole result. Invalid
strings and overlapping windows return `none()`. Discard partial output
after an error.

## Copy a bounded window

Pass a source with at least eight bytes and a destination with room for four. This example refuses shared bytes before copying the second group of four bytes into the start of the destination. An invalid window is empty, so check the lengths before using it.

```rustv
use native;

export fn copy_field(native.View input, native.Buffer output) -> bool {
    let field = native.slice(input, 4, 4);
    let start = native.region(output, 0, 4);
    if native.length(field) != 4 || native.capacity(start) != 4 { return false; }
    if native.overlaps(field, native.view(start)) { return false; }
    return native.copy(start, 0, field, 0, 4);
}
```

### `native.slice`

Borrow a read-only window at a byte offset and size. An invalid range or zero size produces an empty view. No bytes are copied.

### `native.region`

Borrow a writable window inside a buffer. The result has zero capacity for an invalid or empty range. Writes through the region affect the original memory.

### `native.length`

Return the readable byte count of a view. A null pointer or advertised size above the signed pointer range gives zero. The host is responsible for the actual allocation size.

### `native.capacity`

Return the writable byte count of a buffer. Null pointers and lengths beyond the signed pointer range give zero.

### `native.overlaps`

Return `true` when two views share at least one byte. Empty views and adjacent byte ranges never overlap. Convert writable buffers with `native.view` before comparing. This tests storage, independently of the contents.

### `native.copy`

Move `size` bytes from source offset `from` to destination offset `to`, including overlapping ranges. Both ranges are checked before writing. An invalid range returns false without changing bytes.

## Swap two samples and check the result

Pass a buffer of at least four initialized bytes. Read a 16-bit value through a view, exchange the two samples and read the second sample through the same view. It reflects the updated buffer.

```rustv
use native;

export fn reverse_pair(native.Buffer samples) -> bool {
    let view = native.view(samples);
    if native.length(view) < 4 { return false; }
    let first = native.u16(view, 0);
    if !native.swap(samples, 0, 2, 2) { return false; }
    return native.u16(view, 2) == first;
}
```

### `native.view`

Borrow a read-only view of a writable buffer. The view shares the original bytes and sees subsequent stores.

### `native.u16`

Read an unsigned 16-bit value in host order and widen it to `int`. If either byte is out of range, return zero.

### `native.swap`

Exchange two equally sized ranges in a buffer. Identical valid ranges succeed. Partial overlap or an out-of-bounds range returns false before any change.

## Write and verify an unsigned header

This example lays out four integer fields in 15 bytes without padding. Pass an initialized buffer of at least that size. The first field identifies the host byte order used for the remaining fields.

```rustv
use native;

export fn write_header(native.Buffer out) -> bool {
    if native.capacity(out) < 15 { return false; }
    let order = if native.little_endian() { 1 } else { 2 };
    if !native.put_u8(out, 0, order) { return false; }
    if !native.put_u16(out, 1, 12) { return false; }
    if !native.put_u32(out, 3, 64000) { return false; }
    if !native.put_u64(out, 7, 5000000000) { return false; }
    let data = native.view(out);
    return native.u8(data, 0) == order && native.u16(data, 1) == 12 &&
           native.u32(data, 3) == 64000 && native.u64(data, 7) == 5000000000;
}
```

### `native.little_endian`

Test whether the target stores the least significant byte first. Check this when interpreting multibyte values from a format with a prescribed order.

### `native.put_u8`

Store the low eight bits of an unsigned integer in one byte. An invalid offset returns false and leaves memory unchanged.

### `native.put_u16`

Store the low 16 bits of an integer in two bytes in host order. If both bytes do not fit, nothing is written and the result is false.

### `native.put_u32`

Store the low 32 bits in four bytes using host order. An unaligned address is supported. The call returns false if the full field does not fit.

### `native.put_u64`

Write all 64 bits of an `int` to eight consecutive bytes in host order. Insufficient room returns false without a partial write.

### `native.u8`

Read a single unsigned byte as an `int` from 0 through 255. An invalid offset gives zero, which is also a valid byte value.

### `native.u32`

Load four bytes in host order and widen the unsigned value to `int`. The result is zero if the field extends beyond the view.

### `native.u64`

Load eight bytes as an unsigned `int` using host order. An incomplete field gives zero. Check the length first to distinguish an invalid field from stored zero.

## Preserve signed values of different widths

Store four negative numbers in a tightly packed buffer. Each signed read returns `i64`, so short fields are sign-extended. Use byte offsets 0, 1, 3 and 7 to avoid overlap.

```rustv
use native;

export fn signed_fields(native.Buffer out) -> bool {
    if native.capacity(out) < 15 { return false; }
    if !native.put_i8(out, 0, -1i64) { return false; }
    if !native.put_i16(out, 1, -200i64) { return false; }
    if !native.put_i32(out, 3, -70000i64) { return false; }
    if !native.put_i64(out, 7, -5000000000i64) { return false; }
    let data = native.view(out);
    return native.i8(data, 0) == -1i64 && native.i16(data, 1) == -200i64 &&
           native.i32(data, 3) == -70000i64 && native.i64(data, 7) == -5000000000i64;
}
```

### `native.put_i8`

Write the low eight bits of an `i64` as a signed byte. Values outside the signed byte range are narrowed. Invalid offsets fail without writing.

### `native.put_i16`

Store the low 16 bits of a signed integer in two host-order bytes. The full range is checked before the store. A failed store returns false.

### `native.put_i32`

Store the low 32 bits of an `i64` in four host-order bytes. Insufficient room returns false without changing memory.

### `native.put_i64`

Store a signed 64-bit value at a byte offset in host order. All eight bytes must fit or the call returns false.

### `native.i8`

Interpret one byte as a signed value from −128 through 127 and extend to `i64`. An invalid offset gives zero.

### `native.i16`

Read two bytes as a signed host-order sample and extend it to `i64`. A short view gives zero.

### `native.i32`

Load a signed host-order 32-bit field as `i64`. A field extending past the end of the view returns zero.

### `native.i64`

Read eight bytes as a host-order signed integer. An out-of-range read yields zero.

## Store two floating-point measurements

The first measurement occupies four bytes and the second occupies eight. The second field begins at byte four, which is valid even if the host normally aligns doubles to eight bytes.

```rustv
use native;

export fn measurements(native.Buffer out) -> bool {
    if native.capacity(out) < 12 { return false; }
    if !native.put_f32(out, 0, 0.5) { return false; }
    if !native.put_f64(out, 4, 1.25f64) { return false; }
    let data = native.view(out);
    return native.f32(data, 0) == 0.5 && native.f64(data, 4) == 1.25f64;
}
```

### `native.put_f32`

Write one single-precision value into four host-order bytes. If the range is invalid the result is false and the buffer stays unchanged.

### `native.put_f64`

Write one double-precision value into eight host-order bytes. An incomplete destination range returns false before the store.

### `native.f32`

Interpret four bytes as a single-precision floating-point value using host byte order. An invalid range yields floating-point zero.

### `native.f64`

Interpret eight bytes as a double-precision floating-point value using host byte order. An invalid range gives zero.

## Scale a row of samples

The host lends slices of single-precision data. Check the output size before the loop to keep a short destination unchanged. Reading through a view of the output observes each completed write.

```rustv
use native;

export fn scale_row(native.F32View input, native.F32Buffer output, int start, int width, f32 gain) -> bool {
    let row = native.f32_slice(input, start, width);
    let dst = native.f32_region(output, 0, width);
    if width == 0 || native.f32_length(row) != width ||
       native.f32_length(native.f32_view(dst)) != width { return false; }
    for i in 0..width {
        if !native.f32_set(dst, i, gain * native.f32_get(row, i)) { return false; }
    }
    return true;
}
```

### `native.f32_length`

Count single-precision elements in the given view.

### `native.f32_view`

Read a writable float buffer through a borrowed view of the same data.

### `native.f32_slice`

Borrow a range of float samples. A range extending beyond either end gives an empty view.

### `native.f32_region`

Borrow a writable range of float samples. Invalid ranges give an empty buffer.

### `native.f32_get`

Read one single-precision sample by index. An invalid index gives zero.

### `native.f32_set`

Write a single-precision sample. An invalid index returns false and leaves all samples unchanged.

## Accumulate double-precision values

The source and destination keep their full double precision throughout the calculation.

```rustv
use native;

export fn accumulate(native.F64View scores, native.F64Buffer sums, int count) -> bool {
    let src = native.f64_slice(scores, 0, count);
    let dst = native.f64_region(sums, 0, count);
    let current = native.f64_view(dst);
    if native.f64_length(src) != count || native.f64_length(current) != count { return false; }
    for i in 0..count {
        let value = native.f64_get(current, i) + native.f64_get(src, i);
        if !native.f64_set(dst, i, value) { return false; }
    }
    return true;
}
```

### `native.f64_length`

Count the double-precision values in the given view.

### `native.f64_view`

Read the contents of a double-precision buffer without allocating a copy.

### `native.f64_slice`

Read a range of double-precision values. An invalid range returns an empty view.

### `native.f64_region`

Borrow a writable range of double-precision values. An invalid range returns an empty buffer.

### `native.f64_get`

Read a double-precision value by index. An invalid index gives zero.

### `native.f64_set`

Write a double-precision value. An invalid index returns false without changing the output.

## Select a token ID

These arrays store unsigned 32-bit values. The RustV function reads and writes them as `int`. A write exceeding the storage range fails without truncating the ID.

```rustv
use native;

export fn take_id(native.U32View ids, native.U32Buffer chosen, int position) -> bool {
    let found = native.u32_slice(ids, position, 1);
    let slot = native.u32_region(chosen, 0, 1);
    if native.u32_length(found) != 1 || native.u32_length(native.u32_view(slot)) != 1 {
        return false;
    }
    return native.u32_set(slot, 0, native.u32_get(found, 0));
}
```

### `native.u32_length`

Count 32-bit unsigned values in the given view.

### `native.u32_view`

Borrow the same unsigned integer buffer for reading. Changes to the buffer remain visible.

### `native.u32_slice`

Borrow a range of unsigned integers. Invalid ranges give an empty view.

### `native.u32_region`

Borrow a writable range of unsigned integers. Invalid ranges give an empty buffer.

### `native.u32_get`

Read the value at an element index as an `int`. An invalid index gives zero.

### `native.u32_set`

Store an `int` at an element index. An invalid index or a value above 4,294,967,295 returns false and leaves the buffer unchanged.

## Fill runs of different element sizes

Each fill takes an element count. The example writes two elements of each width, occupying 2, 4, 6, 8 and 16 bytes respectively. It checks all 36 bytes are available before starting.

```rustv
use native;

export fn pattern(native.Buffer out) -> bool {
    if native.capacity(out) < 36 { return false; }
    if !native.fill_u8(out, 0, 2, 0xff) { return false; }
    if !native.fill_u16(out, 2, 2, 0xf800) { return false; }
    if !native.fill_u24(out, 6, 2, 0x112233) { return false; }
    if !native.fill_u32(out, 12, 2, 0x112233ff) { return false; }
    return native.fill_u64(out, 20, 2, 0);
}
```

### `native.fill_u8`

Repeat the low byte of `value` for `count` bytes starting at `offset`. An invalid range returns false before writing.

### `native.fill_u16`

Repeat the low 16 bits in host order, using two bytes per element. The interval must fit completely or the buffer remains unchanged and the result is false.

### `native.fill_u24`

Repeat the low 24 bits in host order using exactly three bytes per element. There is no padding. A size overflow or invalid range returns false.

### `native.fill_u32`

Write `count` consecutive four-byte values in host order using the low 32 bits. A failed bounds check returns false without partially filling the run.

### `native.fill_u64`

Repeat a full unsigned integer using eight bytes per element in host order. The operation checks the total byte length for overflow and available space before writing.

## Pack a pixel and a signed sample

Fit two three-byte values into six bytes. The same view lets you read the unsigned pixel and check the sign of the PCM sample. Both use the host byte order.

```rustv
use native;

export fn write_packed(native.Buffer bytes) -> bool {
    if native.capacity(bytes) < 6 { return false; }
    if !native.put_u24(bytes, 0, 0xff8040) { return false; }
    if !native.put_i24(bytes, 3, -8388608i64) { return false; }
    let view = native.view(bytes);
    return native.u24(view, 0) == 0xff8040 && native.i24(view, 3) == -8388608i64;
}
```

### `native.u24`

Read an unsigned word from exactly three bytes at a byte offset. An incomplete word returns zero.

### `native.i24`

Sign-extend a three-byte word into an `i64` in the range −8,388,608 through 8,388,607. An incomplete word returns zero.

### `native.put_u24`

Store the low 24 bits of an `int`. The function returns false and makes no change if all three bytes do not fit.

### `native.put_i24`

Store the low 24 bits of a signed integer. The function checks the full range of bytes before writing and accepts unaligned offsets.

## Swap red and blue

Swap the outer RGB channels of a row of `0xAARRGGBB` words while keeping alpha and green. Pass a read-only view of `pixels` as the input to work in place.

```rustv
use native;

fn red_blue(int word, int mask) -> int {
    let change = ((word >> 16) ^ word) & mask;
    return word ^ change ^ (change << 16);
}

export fn swap_colors(native.Buffer pixels) -> bool {
    return native.map_words(native.view(pixels), 4, pixels, 4, 255, red_blue);
}
```

### `native.map_words`

Read `read` bytes per input word, call `convert(word, state)` and store the low `write` bytes of the result in host byte order. Both widths must be 1 through 8. Invalid widths, partial words and unequal word counts return `false` before any write. Two empty spans with valid widths succeed. The state can be a scalar or a copy record. The converter can return `int` or `option<int>`. A `none()` result leaves that word alone. Processing runs from first to last, so later reads can observe earlier writes in overlapping spans.

## Blend a stencil into a row

Mix a row of eight-bit gray levels into an initialized output. Skip zero samples so a hole in the stencil leaves the background alone. For example, place `[0, 200, 80]` over `[30, 40, 20]` to get `[30, 120, 50]`.

```rustv
use native;

fn overlay(int incoming, int previous, int percent) -> option<int> {
    if incoming == 0 { return none(); }
    return some((incoming * percent + previous * (100 - percent)) / 100);
}

export fn stencil(native.View gray, native.Buffer output) -> bool {
    return native.combine_words(gray, 1, output, 1, 50, overlay);
}
```

### `native.combine_words`

Read both the incoming word and the current output word, then call `convert(input, previous, state)`. Initialize every output word before calling this function. The result replaces that word, or a callback returning `none()` can skip it. The widths, forward order, native byte order and length checks match `native.map_words`. [Mix two rows](../native.md#mix-two-rows)

## Read packed fields without a heap

The packet has an eight-byte prefix and a list of five-byte entries. Each entry starts with a big-endian three-byte address. Its last two bytes carry a nine-bit channel starting two bits from the most significant end. The update preserves every neighboring bit.

```rustv
use native;

export fn set_channel(native.Buffer packet, int index, int address, int channel) -> bool {
    let size = native.capacity(packet);
    if !native.contains_range(size, 0, 8) || address > 0xffffff || channel > 511 {
        return false;
    }
    let some(at) = native.record_offset(size, 8, index, 5, 5) else { return false; };
    if !native.put_uint(packet, at, address, 3, false) ||
        !native.put_bits(packet, at + 3, 2, channel, 9, false) { return false; }
    let view = native.view(packet);
    return native.read_uint(view, at, 3, false) == some(address) &&
        native.read_bits(view, at + 3, 2, 9, false) == some(channel);
}
```

### `native.contains_range`

Check that `size` bytes starting at `offset` fit in `limit` bytes, without adding the two operands. An empty range at the end fits.

### `native.record_offset`

Calculate `start + index * stride` only if the complete `width` at that offset fits. The stride must be positive and at least the width. A final record needs no trailing padding.

### `native.read_uint`

Read one through eight bytes in little-endian order when `little` is true or big-endian order otherwise. Returns `none()` for a bad width or range. A successful read can contain zero.

### `native.put_uint`

Write an unsigned integer in the selected byte order. An invalid range, width or value too large for that width leaves the bytes unchanged and returns false.

### `native.read_bits`

Read one through 64 bits, starting `first` bits into the byte at `offset`. Use `first` from zero through seven. With `lsb_first` set, traverse each byte from low to high bit and put the first bit in bit zero of the result. With it clear, traverse high to low and put the first bit at `count - 1`. A field can span nine bytes.

### `native.put_bits`

Replace a bit field in the corresponding order. Reject invalid ranges and values that would lose high bits before touching the destination. This is a read-modify-write operation on ordinary memory.

## Inspect a boot record

The [kernel guide](../kernels.md) describes the record that the RustV UEFI adapter passes to the kernel. This function checks every descriptor, then copies an optional resource into the supplied buffer.

```rustv
use native;

export fn unpack(native.View boot, native.Buffer output) -> bool {
    let some(info) = native.boot_info(boot) else { return false; };
    let map = native.boot_map(boot);
    if native.length(map) != info.descriptor_size * info.region_count { return false; }
    let some(first) = native.boot_region(boot, 0) else { return false; };
    if first.pages == 0 || native.boot_free_pages(boot) == none() { return false; }
    return native.copy(output, 0, native.boot_resource(boot), 0, info.resource_size);
}
```

### `native.boot_info`

Validate a little-endian version 1 boot header, visible display extent, payload and map ranges, workspace and stack sizes. The result holds numbers only. Descriptor contents are checked on access.

### `native.boot_map`

Borrow the complete descriptor array, including padding. Returns an empty view on invalid input.

### `native.boot_resource`

Borrow just the embedded resource. Missing resources and invalid headers give an empty view. Check the header first to distinguish them.

### `native.boot_region`

Decode the descriptor at a zero-based index using the firmware's actual stride. Returns `none()` for a bad header, invalid index, unaligned physical start, zero page count or physical extent that would wrap.

### `native.boot_free_pages`

Validate the extents and add up conventional 4 KiB pages, excluding runtime and special-purpose ranges. The total is a firmware statistic. It assumes disjoint descriptors and includes pages a kernel may reserve later.

## Allocate physical frames

The kernel supplies one private metadata buffer for each disjoint physical window. This example covers the first GiB, reserves the page at address 4096 if available and tries an aligned 2 MiB allocation. Returned addresses are numbers. No call maps memory or turns an address into a RustV buffer.

```rustv
use native;

export fn try_pool(native.View boot, native.Buffer pool) -> bool {
    let some(bytes_needed) = native.frame_bytes(262144) else { return false; };
    if native.capacity(pool) < bytes_needed ||
        !native.frame_from_boot(pool, 0, 262144, boot) { return false; }
    let data = native.view(pool);
    let some(info) = native.frame_stats(data) else { return false; };
    if info.free < 513 { return false; }
    if native.frame_state(data, 4096) == some(1) &&
        !native.frame_reserve(pool, 4096, 1) { return false; }
    let some(run) = native.frame_alloc(pool, 512, 512) else { return false; };
    return native.frame_free(pool, run, 512);
}

export fn single_page(native.Buffer pool, int owned_address) -> bool {
    if owned_address == 0 || !native.frame_init(pool, owned_address, 1) { return false; }
    return native.frame_alloc(pool, 1, 1) == some(owned_address);
}
```

### `native.frame_bytes`

Return the required byte count for one through 67,108,864 pages. A 48-byte header precedes two bits per page, rounded up to whole bytes. The largest window covers 256 GiB.

### `native.frame_init`

Start a fresh pool over a page-aligned range already owned by the caller. Physical page zero stays reserved. Invalid extents or insufficient capacity return false. Initialization discards previous allocations.

### `native.frame_from_boot`

Import a window from a boot record kept separate from the pool. Start with no free pages. Reject malformed descriptors or any overlap inside the window, including overlap with a reservation. Only conventional pages without runtime or special-purpose attributes can become free. Exclude page zero, the loaded image, video memory and pages containing the system table and ACPI pointers. Reserve any additional platform data the caller needs before allocating. Treat a failed import as unusable.

### `native.frame_stats`

Check the pool header and report the base address and counts in pages. Keep the storage exclusive and unchanged between calls. This is a live allocator, with no protection against forged metadata or concurrent mutation.

### `native.frame_state`

Inspect a page-aligned address inside the pool. States are 0 for reserved, 1 for free, 2 for the first page of a run and 3 for continuation. Invalid addresses return `none()`.

### `native.frame_reserve`

Take a nonempty run of free pages permanently out of the pool. The entire range must be free. A reservation cannot be returned by `frame_free`.

### `native.frame_alloc`

Allocate a contiguous run with next-fit search and wraparound. Both arguments count pages. Alignment is a nonzero power of two applied to the physical page number. Returns the first physical byte address or `none()` if no run fits.

### `native.frame_free`

Release a whole allocation by its starting address and original page count. Reject partial runs, merged adjacent runs, invalid addresses and double frees without modifying the pool.

## Draw on a linear framebuffer

Colors are integers in `0xRRGGBB` order. The example blends a two-pixel strip at the top left and copies it down a row. A caller can also describe an ordinary offscreen buffer.

```rustv
use native;

export fn mark(native.Buffer video, native.View boot) -> bool {
    let some(s) = native.boot_surface(boot) else { return false; };
    if s.width < 2 || s.height < 2 { return false; }
    if !native.surface_fill(video, s, 0, 0, s.width, s.height, 0x183245) { return false; }
    let strip = hex"ffd080ff40e8a080";
    if !native.surface_blend(video, s, 0, 0, 2, 1, strip, 8) ||
        !native.surface_move(video, s, 0, 0, 2, 1, 0, 1) { return false; }
    return native.surface_read(native.view(video), s, 0, 1) == some(0xffd080);
}

export fn clear_tile(native.Buffer tile) -> bool {
    let some(s) = native.surface(16, 16, 16, 0) else { return false; };
    return native.surface_fill(tile, s, 0, 0, 16, 16, 0);
}
```

### `native.surface`

Describe four bytes per pixel, with visible width, height and pitch in pixels. Format 0 stores red, green and blue in that order. Format 1 stores blue, green and red. The fourth byte is reserved. Reject zero sizes, short pitch, unknown formats and byte counts too large for `int`.

### `native.boot_surface`

Read geometry and format from a checked boot record. Returns `none()` on invalid input or when no supported display is present.

### `native.surface_read`

Read a single visible pixel, ignoring the reserved byte. Reads and writes require storage covering the full surface, including pitch padding.

### `native.surface_fill`

Fill a visible rectangle. Reject out-of-range rectangles and colors wider than 24 bits. Writes clear the fourth byte and leave row padding alone.

### `native.surface_move`

Move a rectangle within one surface. Overlaps in either direction preserve the original source pixels. Both rectangles must fit before any write occurs.

### `native.surface_blend`

Composite straight-alpha RGBA bytes from a separate view over an opaque destination. Source stride counts bytes. A zero alpha leaves the entire pixel alone. Other values mix each channel with nearest-integer rounding and clear the reserved byte. Invalid strides, short rows and out-of-bounds rectangles fail without a partial update.

## Draw a scaled panel

A canvas maps logical pixels to a [linear surface](#draw-on-a-linear-framebuffer) at an integer scale. A child canvas uses its parent's scale and bounds. You can render into a GOP framebuffer or a caller-owned offscreen buffer. All drawing operations return a boolean. Invalid geometry, colors outside `0x000000` through `0xffffff` and short buffers return false before drawing. A shape must fit in full.

This badge uses the same code at one or more physical pixels per logical pixel. It needs a surface at least 240 by 100. The outer margin stays untouched.

```rustv
use native;

export fn badge(native.Buffer pixels, int width, int height, int pitch, int format, int n) -> bool {
    let some(s) = native.surface(width,height,pitch,format) else { return false; };
    let some(panel) = native.canvas_fit(s,240,100) else { return false; };
    let some(card) = native.canvas_region(panel,6,6,228,88) else { return false; };
    let some(icon) = native.canvas_at(s,card.left+12*card.scale,card.top+12*card.scale,
        64,64,card.scale) else { return false; };
    let a = native.Point(3,58);
    let b = native.Point(29,16);
    let c = native.Point(62,58);
    native.canvas_round(pixels,card,0,0,228,88,12,0x173838) &&
        native.canvas_fill(pixels,icon,0,0,64,64,0xf8b176) &&
        native.canvas_disk(pixels,icon,native.Point(43,19),12,0xfff1bd) &&
        native.canvas_triangle(pixels,icon,a,b,c,0x205654) &&
        native.canvas_line(pixels,icon,a,b,0xffffff) &&
        native.canvas_text(pixels,card,94,16,2,0xc0efd3,b"Elevation") &&
        native.canvas_number(pixels,card,94,44,3,0xfff1bd,n%100000,10,1)
}
```

### `native.canvas_at`

Create a view with a physical top left and a logical width and height. Each logical dimension must be between 1 and 2,147,483,647. The entire scaled view must fit in the visible part of the surface. Scale must be positive. The screen's pitch can include row padding.

### `native.canvas_fit`

Choose the largest integer scale that fits, then center the logical rectangle. An odd spare pixel stays on the right or bottom. Return `none()` if the surface is too small.

### `native.canvas_region`

Make a child view from a logical rectangle in the parent. Coordinates in later operations start at zero in the child. No memory is allocated or copied.

### `native.Point`

A logical integer position measured from the upper left, with x increasing to the right and y increasing downwards.

### `native.canvas_fill`

Fill a logical rectangle. Width and height count pixels. A zero extent is an empty rectangle.

### `native.canvas_round`

Fill a rectangle with rounded corners. The radius cannot exceed half of either dimension. Radius zero gives square corners. Corner coverage uses the centers of logical pixels.

### `native.canvas_disk`

Fill every pixel at most `radius` units from the center. Radius zero draws one pixel. The bounding square is `2 * radius + 1` pixels on a side.

### `native.canvas_line`

Draw a one-pixel-wide line including both endpoints. Reversing the endpoints gives the same pixels. On a tie, round toward the endpoint farther along the increasing major axis.

### `native.canvas_triangle`

Fill integer samples inside the triangle or on an edge. Vertices can be in any order. A degenerate triangle draws the segment between its extreme points.

### `native.canvas_text`

Draw a single line of printable ASCII in transparent six-by-nine cells using [the console font](#write-to-a-framebuffer-console). Size scales the cells within the canvas. Use separate storage for the text. Control bytes, non-ASCII bytes and labels that would wrap are rejected.

### `native.canvas_number`

Draw an unsigned number in base 2 through 36, using uppercase digits. Width gives the minimum number of cells from 0 through 64. Leading zeroes pad a shorter number. A longer number must fit in full.

## Load and save PNG images without a heap

A boot screen, game or tool can read a still image from a byte window. Ask for the layout first, apply a local memory budget and supply your own pixel and scratch windows. A single allocation can contain all the windows if they are disjoint. For an application with the full SDK, [raster.decode](raster.md#round-trip-a-tiny-png) allocates the image for you.

This example accepts images up to 512 by 512, caps scratch storage at 4 MiB and leaves unused space in the caller's buffers available for other assets. Only display the new pixels after success.

```rustv
use native;

export fn load_icon(native.View file, native.Buffer rgba, native.Buffer scratch) -> bool {
    let some(info) = native.png_layout(file) else { return false; };
    if info.width > 512 || info.height > 512 || info.scratch > 4194304 { return false; }
    let pixels = native.region(rgba, 0, info.pixels);
    let work = native.region(scratch, 0, info.scratch);
    native.png_decode(file, false, pixels, work)
}

// Accept a plain 32 by 32 RGBA8 sprite for a fixed tile slot.
export fn tile_format(native.View file) -> bool {
    let some(info) = native.png_layout(file) else { return false; };
    let tile = native.Png(32,32,8,6,false,true,4096,info.scratch);
    info == tile
}

export fn capture(native.View rgba, int width, int height,
                  native.Buffer file, native.Buffer scratch) -> int {
    let some(space) = native.png_space(width, height, 4) else { return 0; };
    let available = native.PngSpace(native.capacity(file),native.capacity(scratch));
    if available.output < space.output || available.scratch < space.scratch {
        return 0;
    }
    let some(count) = native.png_encode(rgba, width, height, 4, file, scratch)
        else { return 0; };
    count
}
```

### `native.Png`

Describe a layout to compare with a scanned file. Supply width, height, sample depth, color type, interlace flag, transparency flag, RGBA byte count and workspace byte count in order. Construction trusts these fields and does not validate a file. The decoder always scans the original bytes.

### `native.PngSpace`

Group two byte counts for a file and workspace budget. Check both counts against `native.png_space` before allocating.

### `native.png_layout`

Read the signature, header, chunk order, palette bounds and CRCs through the image end. Return a [Png](../api-types.md#nativepng) description or `none()`. Use positive dimensions and at most 67,108,864 pixels in total. Long strips can span more than 65,535 pixels on one axis. Applications can impose a smaller per-edge limit. Files over 2,147,483,647 bytes are refused. This scan does not decompress the stream or check individual pixels.

### `native.png_decode`

Decode one image to exactly `info.pixels` bytes of straight RGBA8, row by row from the top. Reserve at least `info.scratch` bytes for the decoder. Choose `true` to keep the high byte of each 16-bit channel for a texture or `false` to round to the nearest 8-bit value as in `raster.decode`. Palette, grayscale, truecolor, transparency and Adam7 images share the same checks. The decoder rechecks the input and rejects overlaps before writing. A malformed compressed stream, row filter or palette index can leave partial output. Discard it when the call returns `false`.

### `native.png_space`

Return the [output and workspace sizes](../api-types.md#nativepngspace) for 8-bit samples. Specify 1 channel for grayscale, 2 for grayscale with alpha, 3 for RGB or 4 for RGBA. Invalid dimensions or channel counts give `none()`. The output size includes space for the entire file even when compression does not save any bytes.

### `native.png_encode`

Write a non-interlaced PNG from exactly `width * height * channels` interleaved bytes. Use straight alpha for two or four channels. Source, output and scratch must be disjoint. Reserve the capacities given by `native.png_space`. Keep only the returned prefix of the output. Ignore the output if the result is `none()`.

## Decode JPEG and WebP in caller memory

An asset loader can check the dimensions, set an allocation budget and decode without a filesystem or heap. The decoder borrows three disjoint windows for the whole call. The pixels and scratch contents can change even if the image fails to decode. Keep the previous visible frame until the new one is ready.

This loader accepts a still image up to 512 × 512, reserves at most 2 MiB of work memory and reports a larger requirement to the caller. A zero result means success. This example reserves the value 1 for invalid or over-budget input.

```rustv
use native;

export fn decode_still(native.View file, native.Buffer rgba,
                       native.Buffer scratch) -> int {
    let some(layout) = native.photo_layout(file) else { return 1; };
    if layout.animated || layout.width > 512 || layout.height > 512 ||
        layout.pixels > native.capacity(rgba) || layout.scratch > 2097152 {
        return 1;
    }
    let size = native.capacity(scratch);
    let available = if size > 2097152 { 2097152 } else { size };
    let pixels = native.region(rgba,0,layout.pixels);
    let work = native.region(scratch,0,available);
    let some(more) = native.photo_decode(file,pixels,work) else { return 1; };
    if more > 2097152 { return 1; }
    more
}

export fn grayscale_tile(native.View file) -> bool {
    let some(info) = native.photo_layout(file) else { return false; };
    let tile = native.Photo(32,32,8,true,true,false,false,false,false,4096,info.scratch);
    info == tile
}
```

### `native.Photo`

Group dimensions, format flags and byte counts in a [Photo](../api-types.md#nativephoto). A constructed record is useful for comparisons. Decoding always checks the original file.

### `native.photo_layout`

Read a Huffman-coded JPEG header (eight-bit DCT or 2–16 bit predictive) or locate the first VP8 or VP8L image in a WebP container. Return `none()` for a rejected header or size. Successful inspection does not validate compressed pixels. Files are limited to 2,147,483,647 bytes, dimensions to 65,535 per side and canvases to 67,108,864 pixels. Additional sample and table limits apply. Use tighter limits for your application.

### `native.photo_decode`

Decode to exactly `pixels` bytes of top-down, tightly packed RGBA8. Predictive JPEG samples are scaled from their declared range to eight bits after reversing the point transform. WebP animations yield the first frame on a transparent canvas. Pass separate storage of at least `scratch` bytes, which the decoder initializes as needed.

| Return value | Caller action |
| --- | --- |
| `some(0)` | Publish the decoded pixels. |
| `some(n)` with positive `n` | Check the budget, then retry the same file with at least `n` scratch bytes. A lossless WebP entropy map can reveal extra tables. Starting with the advertised size takes at most one retry. |
| `none()` | Discard partial output. Check the stream, pixel count and buffer overlap. |

## Draw sprites from an atlas

The same [RVAT v1 file](atlas.md) works in a Lantern game, a freestanding kernel and a program using `emit-sync --slices`. Pixels have four bytes per texel in R, G, B, A order with straight alpha. The top left pixel is first.

Load an archive with [rustv-os --resource](../kernels.md#build-the-boot-report), then pass `native.boot_resource(boot)` as `data`. Reserve eight bytes of index storage per sprite. The [Reef Roll](../lantern.md#play-reef-roll) sprites take 64 bytes. Open the archive once. Keep both the file and the index unchanged while selecting and drawing frames.

```rustv
use native;

export fn paint_fish(native.Buffer video, int width, int height, int pitch,
    int format, native.View data, native.Buffer index) -> bool {
    let some(screen) = native.surface(width,height,pitch,format) else { return false; };
    let some(panel) = native.canvas_fit(screen,80,72) else { return false; };
    let some(needed) = native.atlas_storage(data) else { return false; };
    if native.capacity(index) < needed { return false; }
    let some(page) = native.atlas_open(data,index) else { return false; };
    let some(fish) = native.atlas_find(data,page,native.view(index),b"reef-0")
        else { return false; };
    if native.atlas_frame(data,page,native.view(index),0) != some(fish) ||
        !native.equal(native.sprite_name(data,fish),b"reef-0") { return false; }
    native.canvas_sprite(video,panel,native.Point(4,4),68,60,data,fish)
}
```

### `native.atlas_storage`

Check the header, dimensions and possible file length. Return the required number of scratch bytes, up to 32,768. This check alone does not validate the directory.

### `native.atlas_open`

Validate all frames and build the index in `work`. Require disjoint storage for the index and archive. Frames have distinct names of 1 through 128 UTF-8 bytes. Accept at most 4,096 entries. Dimensions must be 1 through 16,384. The pixel sheet and the combined untrimmed area each have a limit of 16,777,216 pixels. Invalid bounds, duplicate names, trailing data or insufficient space return `none()`. A failed validation can change scratch bytes.

### `native.atlas_frame`

Use a zero-based position in the original frame order. Pass the archive and the index view from the same successful open. Return `none()` for a missing position or short index.

### `native.atlas_find`

Look up an exact name by binary search in the sorted half of the index. Names are case-sensitive and can contain zero bytes. Return `none()` when the name is absent.

### `native.sprite_name`

Borrow the frame name from the archive. A raw sprite has an empty name.

### `native.canvas_sprite`

Draw a frame into a logical rectangle starting at `at`, blending each color over the current opaque framebuffer. Trim margins and transparent pixels leave the background alone. Rounding and nearest-neighbor sampling match [atlas.pick](atlas.md#pack-and-draw). Keep the source and destination disjoint. Return false before drawing for invalid metadata, a short buffer or a rectangle crossing the canvas boundary. A valid zero-size draw is a no-op.

## Sample and export RGBA pixels

Use raw RGBA for an image in memory or export it as an atlas. Keep the input and output buffers separate. This example writes two 1 by 1 tiles, `dot-0` and `dot-1`, to an RVAT file a host program can open with `atlas.decode`.

```rustv
use native;

// Zero means the archive could not be written.
export fn dots(native.Buffer out) -> int {
    option_unwrap_or(write_tiles(out),0)
}

fn write_tiles(native.Buffer out) -> option<int> {
    let pixels = hex"ff9900ff22445580";
    let raw = native.sprite(pixels,2,1)?;
    // Display at twice the source size. Select a point in the right tile.
    let ink = native.sprite_rgba(pixels,raw,4,2,native.Point(2,1))?;
    if ink != 0x22445580 { return none(); }
    let needed = native.atlas_grid_size(b"dot",2,1,2,1)?;
    if needed > native.capacity(out) { return none(); }
    native.atlas_grid(out,b"dot",2,1,2,1,pixels)
}
```

### `native.sprite`

Describe raw, tightly packed RGBA bytes. Check the same sheet dimensions as `native.atlas_open` and require an exact byte count. A raw image has no trim. Pass the original byte view with the returned descriptor.

### `native.sprite_rgba`

Sample a logical point relative to the top left of a displayed sprite. Width and height are the display dimensions before integer canvas scaling and must fit in 31 bits. Return the packed `0xRRGGBBAA` value. The low byte is the alpha for hit testing. Trimmed margins give `some(0)`. A point outside the rectangle, invalid dimensions or short source gives `none()`.

### `native.atlas_grid_size`

Compute the exact length of an RVAT file before writing. Give the prefix, full pixel width and height, and column and row counts. Require a nonempty UTF-8 prefix, equally sized tiles and enough room for the longest generated name.

### `native.atlas_grid`

Write the file to `out` and return its length. Input is the entire pixel sheet in row order. The tiles use the same row-major names as `atlas.grid`, with the decimal index starting at zero. Invalid arguments, a mismatched source length or insufficient space return `none()` before changing the output.

## Write to a framebuffer console

A console holds cursor and decoder state. Each operation returns the next state. The program owns the pixels and supplies them with every drawing call. This example prints a hexadecimal value and a line of UTF-8 into a 640 by 480 offscreen image. It requires no allocator.

```rustv
use native;

export fn display(native.Buffer pixels, native.View label, int address) -> bool {
    let some(screen) = native.surface(640, 480, 640, 1) else { return false; };
    let some(area) = native.console(screen, 8, 8, 624, 450, 2) else { return false; };
    let mut c = native.console_colors(area, 0xddeeff, 0x101820);
    c = native.console_clear(pixels, c);
    c = native.console_write(pixels, c, b"Address  0x");
    c = native.console_number(pixels, c, address, 16, 16);
    c = native.console_move(c, 0, 1);
    c = native.console_write(pixels, c, label);
    c = native.console_flush(pixels, c);
    if c.row + 1 == c.rows { c = native.console_scroll(pixels, c, 1); }
    return !c.failed;
}

export fn scanline(int scalar, int row) -> int {
    if row >= 7 { return 0; }
    return (native.glyph5x7(scalar) >> (8 * (6 - row))) & 31;
}
```

### `native.console`

Create a console over a pixel rectangle at `x` and `y` with the given width, height and positive integer scale. A cell is six pixels wide and nine pixels tall before scaling. Only whole cells are used. Extra pixels and row padding remain untouched. Creation returns `none` for an out-of-bounds rectangle or an area smaller than one cell.

### `native.console_colors`

Set the foreground and background for future drawing. Supply 24-bit `0xRRGGBB` colors. Invalid colors, cursor positions, scroll distances, numeric formats and short buffers set `failed` and leave the pixels unchanged. A failed state ignores later operations. Keep the prior value to recover or create a new console.

### `native.console_clear`

Paint the cell area with the current background, return to the top left and discard any unfinished UTF-8 sequence.

### `native.console_move`

Move to a zero-based column and row. This cancels pending wrapping and discards any unfinished sequence. Call `console_flush` first to show a replacement glyph instead.

### `native.console_write`

Write UTF-8 from a separate byte view. Retain the returned state when splitting input across buffers. Printable characters replace the whole cell. An unsupported scalar or malformed sequence produces a question mark. The next printable character wraps if the previous line is full. A newline advances to the start of the next row, scrolling at the bottom. A carriage return goes to column zero. A tab fills spaces to the next four-column stop or line end. Backspace moves left within the row. The remaining ASCII controls are ignored.

### `native.console_flush`

End a UTF-8 stream and replace a truncated final sequence with a single question mark. Completed characters are visible immediately.

### `native.console_number`

Print an unsigned integer in base 2 through 36 with uppercase digits. The minimum width, 0 through 64, pads on the left with zeroes. Longer results keep every digit. This finishes any pending UTF-8 sequence first.

### `native.console_scroll`

Move the cell area up by a given number of rows. Fill exposed cells with the current background. The cursor follows its contents or returns to the top left if its line has scrolled out. A count of zero leaves the display unchanged.

### `native.glyph5x7`

Get the bitmap for one Unicode scalar. The low seven bytes hold the seven scanlines from bottom to top. Bit 4 of each byte is the leftmost pixel. The font includes printable ASCII, degree and micro signs, arrows and a few common symbols. Other scalars use the question mark.

## Dispatch cooperative jobs

Use a short [kernel event loop](../kernels.md#run-cooperative-jobs) when the caller controls scheduling. A dispatch is one turn of a state machine. Return the next state with `work_yield` or `work_wait`, or complete the job with `work_finish`. The queue contains no thread stacks and needs no heap. Give one owner exclusive access to all operations, including reads and interrupt delivery.

```rustv
use native;

export fn two_turns(native.Buffer work) -> bool {
    let some(size) = native.work_bytes(2) else { return false; };
    if native.capacity(work) < size || !native.work_init(work, 2, 1, 0) { return false; }
    let some(a) = native.work_add(work, 10, 0, 3) else { return false; };
    let some(b) = native.work_add(work, 20, 0, 1) else { return false; };
    let some(first) = native.work_next(work) else { return false; };
    if first.id != a || !native.work_priority(work, b, 3) ||
        !native.work_yield(work, first, 7) { return false; }
    let some(second) = native.work_next(work) else { return false; };
    if second.id != b || !native.work_finish(work, second) { return false; }
    let some(saved) = native.work_info(native.view(work), a) else { return false; };
    return saved.ready && saved.value == 7 && native.work_cancel(work, a);
}
```

### `native.work_bytes`

Return the required extent for 1 through 64 slots. The header uses 40 bytes and each slot uses 80. These are private runtime structures in host byte order. Treat the storage as opaque.

### `native.work_init`

Supply storage, a slot count, a nonzero epoch and the starting clock tick. Choose a different epoch for each queue and every reset while earlier handles may survive. Initialization clears just the required extent. An invalid size or zero epoch leaves the buffer unchanged.

### `native.work_add`

Insert a ready job with a caller-defined tag, initial value and priority from 0 through 255. Return a `native.WorkId`, or `none()` if the storage is invalid, full or out of tickets. Equal tags are allowed. The identifier stays valid across turns of this job.

### `native.work_next`

Claim one turn as a `native.Dispatch`. The highest priority goes first. Ties go to the earliest ready time and then the earliest ticket. A constantly ready higher priority can starve a lower one. Return `none()` on invalid storage, an active dispatch or no ready job. Inspect `work_stats` to distinguish these cases.

### `native.work_info`

Read a job snapshot. A cancelled, finished or superseded identifier returns `none()`. Every operation checks the queue's extent and slot states. Keep sole ownership of the storage. These checks do not authenticate arbitrary bytes.

### `native.work_priority`

Change priority without resetting the ready time. A running turn retains its snapshot. Its next turn uses the new priority.

### `native.work_yield`

Release the active turn with a new value and rejoin the ready queue at the current tick. A previous dispatch cannot release the same job again. Queuing fails on exhausted tickets. Finish or cancel remaining jobs and reinitialize with a fresh epoch before reuse.

### `native.work_finish`

Complete only the matching active dispatch. Clears the slot and invalidates this job's handles.

### `native.work_cancel`

Remove a queued or waiting job. A running job must finish its own turn.

## Wake on events and deadlines

The owner supplies an unsigned monotonic clock and serializes notifications with advances. Choose one tick unit. Call `work_advance` before dispatching expired timers. A wait can listen to several event bits, a deadline or both.

```rustv
use native;

export fn wake_job(native.Buffer q) -> bool {
    if !native.work_init(q, 1, 4, 10) { return false; }
    let some(id) = native.work_add(q, 12, 0, 1) else { return false; };
    let some(first) = native.work_next(q) else { return false; };
    if !native.work_notify(q, id, 4) ||
        !native.work_wait(q, first, 1, 3, some(20)) { return false; }
    let some(idle) = native.work_stats(native.view(q)) else { return false; };
    if idle.deadline != some(20) || native.work_broadcast(q, 2) != some(1) {
        return false;
    }
    let some(next) = native.work_next(q) else { return false; };
    if next.events != 2 || !native.work_wait(q, next, 2, 0, some(30)) ||
        !native.work_advance(q, 30) { return false; }
    let some(last) = native.work_next(q) else { return false; };
    return last.timed_out && last.events == 0 && native.work_finish(q, last);
}
```

### `native.work_stats`

Inspect the slot count, ready and waiting counts, whether a job is running, the current tick and the earliest outstanding deadline. An empty or event-only wait set has no deadline. A malformed header, invalid state or truncated queue returns `none()`.

### `native.work_wait`

Release this turn and save its next value. Give an interest mask, an absolute deadline or both. A zero mask with `none()` is invalid. Already pending matches win over an elapsed deadline. Otherwise a deadline at or before the current tick immediately queues a timeout. Each wakeup delivers either the matching bits or a timeout, never both.

### `native.work_notify`

Post a nonzero bit mask to a job. A waiting job wakes on any matching bit. Other bits stay pending until the job next waits for them. Signals received while ready or running stay pending too, including signals arriving after timeout but before the next turn. Repeated pending bits coalesce. Use a mailbox for counts or ordered data.

### `native.work_broadcast`

Post a nonzero mask to all live jobs, including the running job. Return the number of jobs woken. Ties from a single broadcast follow slot order. If there are too few tickets for the batch the queue stays unchanged.

### `native.work_advance`

Process all deadlines up to and including the supplied tick. Preserve their original tick and wait order across large jumps. An equal tick is valid. A decreasing tick fails without mutation. Handle hardware counter wrap before calling.

## Extend a hardware counter

A counter rolls over. Sample it often enough that each step is strictly shorter than half a cycle. Carry the returned clock between observations. A one-third-second tick does not fit an integer number of nanoseconds, so the clock keeps the remainder for the next sample.

```rustv
use native;

export fn cross_zero() -> bool {
    let some(c) = native.clock_start(8,3,254,0) else { return false; };
    let some(a) = native.clock_sample(c,255) else { return false; };
    let some(b) = native.clock_sample(a,1) else { return false; };
    let some(next) = native.periodic(100000000,100000000,b.nanoseconds) else { return false; };
    return a.nanoseconds == 333333333 && native.clock_wait(a,1000000000) == some(2) &&
        b.nanoseconds == 1000000000 && next.deadline == 1100000000 && next.missed == 9;
}
```

### `native.clock_start`

Start an unsigned 2–32 bit counter at a known count and an origin in nanoseconds. Supply an integer frequency between 1 and 1,000,000,000 Hz inclusive. An invalid width, frequency or sample returns `none()`.

### `native.clock_sample`

Extend a reading modulo the counter width. The floor of the total elapsed time since the origin is added to the origin. An out-of-range sample, an observed step of half a cycle or more, or a nanosecond overflow returns `none()`. A counter alone cannot distinguish an entire unobserved cycle from no movement.

### `native.clock_wait`

Convert an absolute deadline in nanoseconds to ticks. Zero means it is already due. Otherwise the result rounds up and is capped at one tick below half a cycle. Allow for time spent executing the caller. Resample before that limit and check the deadline again, especially on a long wait.

### `native.periodic`

Supply the scheduled deadline, a positive interval and the current time, all in one unit. An early call returns the unchanged deadline with zero misses. Once due, consume one firing and report the number of additional elapsed periods in `missed`. The next deadline is the first future point in the original schedule. A zero interval or overflow returns `none()`.

## Decode a returning interrupt

Use [`rustv-os --interrupts`](../kernels.md#sleep-between-interrupts) for a complete PC kernel. These helpers also let a host test the adapter with synthetic reports without enabling hardware.

```rustv
use native;

export fn supported(native.View madt, native.View fadt) -> bool {
    return native.interrupt_hardware(madt,fadt,true);
}

fn due(native.Interrupt event) -> bool {
    return event.vector == 32 && event.ticks >= 10;
}

export fn check_deadline() -> bool {
    return !due(native.Interrupt(false,32,9,none())) &&
        due(native.Interrupt(false,32,10,none()));
}

export fn route(int report, int ticks) -> int {
    let some(event) = native.interrupt_event(report,ticks) else { return 120; };
    let status = if due(event) { some(0) } else { none() };
    let some(word) = native.interrupt_control(status) else { return 120; };
    return word;
}

export fn irq_pages(native.Buffer tables, native.View boot, int ro, int rw, int record, int bits) -> int {
    let some(address) = native.x64_interrupt_map(tables,boot,ro,rw,record,bits) else { return 0; };
    return address;
}
```

### `native.Interrupt`

`opened` marks the initial callback with vector and ticks both zero. Vector 32 delivers a timer interrupt. Vector 33 carries a [keyboard sample](#read-the-pc-keyboard) in `keyboard`. `ticks` counts delivered timer interrupts modulo 2⁶⁴, including the current timer event. A key carries the latest count.

### `native.interrupt_hardware`

Check the ACPI interrupt table for an enabled processor, the legacy PIC flag and the local APIC base `0xfee00000`. With keyboard input selected the FADT must also advertise an 8042 controller. The loader checks the processor separately. A firmware declaration alone cannot establish that a device works.

### `native.interrupt_event`

Decode a report and the accompanying tick count. The opening report is zero and requires zero ticks. A tick reports 32. A key reports bit 16, the data byte in bits 0–7, timeout in bit 14 and parity error in bit 15. Other reports return `none()`. Only pass error-free data to `native.key_step`.

### `native.interrupt_control`

Encode `none()` as a request to sleep again (128). Encode `some(code)` as the same value for 0–127. Reject larger exit codes.

### `native.x64_interrupt_map`

Build the [fault and guard mappings](#map-exception-stacks-and-draw-a-report), then identity-map one 4 KiB supervisor device page at `0xfee00000`. It is writable, non-executable and selects PAT index 3. Use inactive page storage and discard it if either operation fails.

## Resolve ISA interrupt routes

Use the [MADT](#read-interrupt-controllers) to translate a device's ISA
line into a global system interrupt. This example prepares a masked
timer entry for a 24-input I/O APIC. It writes nothing to the controller.

```rustv
use native;

fn packed(native.Redirection entry) -> int {
    return (entry.high<<32) | entry.low;
}

export fn timer_entry(native.View madt, int destination) -> int {
    let some(controller) = native.io_apic(madt,0) else { return 0; };
    let some(route) = native.isa_route(madt,0) else { return 0; };
    let some(entry) = native.io_apic_entry(controller,24,route,32,destination,true)
        else { return 0; };
    return packed(entry);
}

export fn check_defaults() -> bool {
    let timer = native.IrqRoute(0,2,false,false);
    let masked = native.Redirection(16+timer.interrupt*2,65536+32,1<<24);
    return masked.selector == 20 && packed(masked) == 0x0100000000010020;
}

export fn open_routes(native.View madt, native.View fadt) -> int {
    let some(plan) = native.io_apic_plan(madt,fadt,true) else { return 120; };
    return plan;
}

export fn routed_pages(native.Buffer tables, native.View boot,
    int ro, int rw, int record, int bits) -> int {
    let some(root) = native.x64_io_apic_map(tables,boot,ro,rw,record,bits) else { return 0; };
    return root;
}
```

### `native.IrqRoute`

An ISA `source`, global `interrupt` and two signal properties. For
example, `native.IrqRoute(0,2,false,false)` describes IRQ0 delivered to
input 2 on a controller starting at zero, active high and edge triggered.

### `native.isa_route`

Resolve IRQs 0 through 15. With no override, use the same interrupt
number. A bus-default polarity or trigger means active high or edge
triggered for ISA. A bad table, invalid signal flags for the selected
line, an explicit override taking the same input or a conflicting
non-maskable interrupt returns `none()`. The [ACPI interrupt source
override](https://uefi.org/specs/ACPI/6.6/05_ACPI_Software_Programming_Model.html#interrupt-source-override-structure)
describes this mapping.

### `native.Redirection`

`selector` names the low register, `selector + 1` the high register.
`low` carries the vector and signal settings. `high` carries the
physical destination in bits 24 through 31. The constructor stores raw
fields. Use `native.io_apic_entry` to compute a checked entry.

### `native.io_apic_entry`

Prepare a fixed physical delivery for vector 32 through 255 and
destination 0 through 254. Reserve a distinct local spurious vector in
your kernel. Supply the hardware's input count, one more than the maximum
redirection index. It must be 1 through 120 so both selectors fit in
eight bits. The controller's range must fit a 32-bit global interrupt
space and include the requested signal. Otherwise the result is `none()`.
Setting `masked` keeps the delivery disabled. This function does no I/O.

### `native.io_apic_plan`

Create the [opening word](uefi.md#link-a-sleeping-kernel) for the PC timer and
optional keyboard. In addition to `native.interrupt_hardware` this needs
a single I/O APIC at `0xfec00000` starting at interrupt zero. Each
requested signal must fit a distinct input below 24. The loader checks
the live register bank and supplies the bootstrap processor's destination
ID. Source kernels can use [`--io-apic`](../kernels.md#route-interrupts-through-the-io-apic)
without building this word themselves.

### `native.x64_io_apic_map`

Build `native.x64_interrupt_map` and add one 4 KiB page at `0xfec00000`
for the I/O APIC. Both windows are supervisor-only, writable and
non-executable with PAT selector 3. Use inactive storage and discard the
tables on failure.

## Select an interrupt controller and processor

A firmware table describes where each I/O APIC's interrupts begin.
Its version register gives the number of inputs. Read the register only
through a device mapping established by the kernel. Keep the selector
write and the window read together under the same lock. These helpers
use a snapshot, so they can also run on a host without any device access.
See the [ACPI interrupt mapping rules](https://uefi.org/specs/ACPI/6.6/05_ACPI_Software_Programming_Model.html).

For two 24-input banks starting at 0 and 24, use `0x170020` for each
measured version. Interrupt 23 belongs to the first controller.
Interrupt 24 is pin zero of the second. The examples return `~0` on
error. The last one assumes an identity mapping for the keyboard.

```rustv
use native;

// version0 and version1 come from register 1 of the corresponding controllers.
export fn owner(native.View madt, native.Buffer samples, int version0, int version1,
    int global) -> int {
    if native.capacity(samples) != 32 { return ~0; }
    let some(a) = native.io_apic(madt,0) else { return ~0; };
    let some(b) = native.io_apic(madt,1) else { return ~0; };
    if !native.record_io_apic(samples,0,a,version0) ||
        !native.record_io_apic(samples,1,b,version1) { return ~0; }
    let some(bank) = native.io_apic_bank(madt,native.view(samples),global) else { return ~0; };
    return bank.controller.address;
}

export fn keyboard(native.View madt, native.View samples, int uid) -> int {
    let some(cpu) = native.io_apic_destination(madt,uid) else { return ~0; };
    let some(line) = native.io_apic_isa(madt,samples,1,49,cpu.uid,true) else { return ~0; };
    return line.entry.selector;
}

// A raw record is useful for describing an expected result in a test.
export fn check_bank(native.View madt, native.View samples, int uid) -> bool {
    let some(controller) = native.io_apic(madt,0) else { return false; };
    let some(count) = native.io_apic_inputs(0x170020) else { return false; };
    let some(cpu) = native.io_apic_destination(madt,uid) else { return false; };
    let bank = native.IoApicBank(controller,0,count,1);
    let key = native.IrqRoute(1,1,false,false);
    let entry = native.Redirection(18,0x10031,cpu.id<<24);
    let expected = native.IoApicLine(bank,cpu,key,entry);
    return native.io_apic_isa(madt,samples,1,49,uid,true) == some(expected);
}
```

### `native.io_apic_inputs`

Decode register 1. Bits 16 through 23 hold the last input index. Return
the count, from 1 through 120. Reject values wider than 32 bits, a revision
byte of zero or 255, or a bank too large for an eight-bit selector.

### `native.record_io_apic`

Pass writable storage, the zero-based controller index in MADT order,
the matching `native.io_apic` record and its version register. On a
little-endian host each slot takes 16 bytes. It holds the ID, physical
page address, first global interrupt number and version as four 32-bit
words. Use one slot per controller, up to 256. A bad index, short slot,
invalid version or range past interrupt `0xffffffff` returns false
without changing any byte.

### `native.io_apic_bank`

Find the [bank](../api-types.md#nativeioapicbank) owning a global
system interrupt. Pass a checksummed MADT and a view covering exactly
the recorded slots. The firmware can list banks in any order. The
sample order must match it. Reject duplicate controller IDs, repeated
register pages, a page shared with the local APIC, overlapping ranges,
invalid measurements and a gap at the requested interrupt. A bank
lookup alone does not check whether a device owns the interrupt.

### `native.IoApicBank`

Construct a record from a controller, its firmware index, the input count
and a local pin. Use `native.io_apic_bank` to verify a measured layout.

### `native.io_apic_destination`

Find the enabled processor with a given firmware UID. Use its APIC ID
for physical delivery. Reject duplicate UIDs or matching APIC IDs,
offline processors and IDs 255 or above. This also reads x2APIC records.
A wider destination needs interrupt remapping. Never truncate the ID.

### `native.io_apic_isa`

Resolve one ISA source using the MADT and measured slots. Supply a
vector from 32 through 255, an enabled processor UID and a mask flag.
Return a [line](../api-types.md#nativeioapicline) with its controller,
processor, resolved signal and fixed redirection words. A conflicting
override, NMI assignment, unusable bank or invalid destination returns
`none()`. This call does no mapping, register I/O or processor startup.
Reserve a vector supported by the destination's interrupt table before
using the result.

### `native.IoApicLine`

Combine a bank, processor, signal and entry into a record for comparison.
Use `native.io_apic_isa` to derive the fields together from firmware.

## Schedule a kernel callback

A [timer entry](../kernels.md#run-periodic-jobs) receives a ready event and returns one alarm. This example waits 10 ms from the first reading, then stops. To check it on the host, pass a valid FADT and 64 writable bytes to `check_timer`. The adapter reads two simulated samples.

```rustv
use native;

fn kernel(native.Buffer video, native.View boot, native.Buffer work, native.Tick tick) -> native.Alarm {
    if tick.first { return native.wake_at(10000000); }
    if tick.deadline != 10000000 || tick.now < tick.deadline { return native.timer_stop(1); }
    native.timer_stop(0)
}

export fn check_timer(native.View table, native.Buffer state) -> bool {
    if native.timer_open(state,table) == none() { return false; }
    let empty = native.region(state,0,0);
    let some(first) = native.timer_sample(state,0) else { return false; };
    let alarm = kernel(empty,b"",empty,first);
    let some(wait) = native.timer_control(state,first,alarm) else { return false; };
    let some(next) = native.timer_sample(state,wait & 0xffffffff) else { return false; };
    next.ready && native.timer_control(state,next,kernel(empty,b"",empty,next)) == some(0)
}
```

### `native.wake_at`

Request a callback at or after this absolute nanosecond deadline. A past deadline requests another turn once the hardware has advanced. Execution time counts toward the deadline.

### `native.timer_stop`

Request termination with status 0 through 127. The adapter rejects a value outside this range.

## Test a timer handoff

To exercise the driver without port access, pass a checked firmware table, a fresh 64-byte span and simulated counter observations. Feed the result of each step back through the same span.

```rustv
use native;

export fn round_trip(native.View table, native.Buffer state) -> bool {
    let some(pm) = native.pm_timer(table) else { return false; };
    let some(start) = native.timer_open(state,table) else { return false; };
    let some(first) = native.timer_sample(state,0) else { return false; };
    let some(wait) = native.timer_control(state,first,native.wake_at(1000000)) else { return false; };
    let some(tick) = native.timer_sample(state,wait & 0xffffffff) else { return false; };
    return (start & 65535) == pm.port && tick.ready && tick.now >= 1000000 &&
        native.timer_control(state,tick,native.timer_stop(0)) == some(0);
}
```

### `native.pm_timer`

Inspect an ACPI fixed description table such as `native.boot_table(boot,b"FACP",0)`. This only reads the supplied bytes. The firmware checksum, 4-byte timer length, width flag, reduced-hardware flag and aligned System I/O address are checked. A nonzero extended address takes priority. A malformed or unsupported populated description fails closed. A successful result reports the port, 24 or 32 counter bits and frequency of 3,579,545 Hz.

### `native.timer_open`

Initialize a private 64-byte handoff record from an ACPI description table. Return the [linker setup word](uefi.md#select-a-timer-entry). Invalid tables and short spans leave the destination unchanged.

### `native.timer_sample`

Accept a masked counter reading and produce one event. The first establishes time zero. Later readings set `ready` when the requested deadline is due. An early sample is internal to the adapter. Pair each accepted sample with one successful `timer_control` before sampling again.

### `native.timer_control`

Validate the event against the same handoff record and apply its alarm. Return a stop code or a request to poll for at most 1,789,772 ticks. An early sample should reissue `native.wake_at(tick.deadline)` without entering the kernel. A stopped record needs a fresh `timer_open`. Invalid status values and stale replies return `none()`.

## Pass messages through a bounded mailbox

Store ordered payloads in fixed slots. One owner manages the mailbox. Copy or consume each borrowed payload before releasing its slot. A zero-length payload is a valid message.

```rustv
use native;

export fn forward(native.Buffer box) -> bool {
    let some(size) = native.mailbox_bytes(2, 8) else { return false; };
    if native.capacity(box) < size || !native.mailbox_init(box, 2, 8, 7) ||
        !native.mailbox_send(box, 19, b"frame") { return false; }
    let view = native.view(box);
    let some(head) = native.mailbox_peek(view, 0) else { return false; };
    if !native.mailbox_send(box, 20, native.mailbox_data(view, head)) ||
        !native.mailbox_release(box, head) { return false; }
    let some(next) = native.mailbox_peek(view, 0) else { return false; };
    let some(stats) = native.mailbox_stats(view) else { return false; };
    return stats.count == 1 && next.tag == 20 && next.sequence == 2 &&
        native.equal(native.mailbox_data(view, next), b"frame");
}
```

### `native.mailbox_bytes`

Calculate `48 + slots * (16 + limit)` with overflow checks. Use at least one slot. A zero payload limit supports tags alone.

### `native.mailbox_init`

Initialize the required prefix with a slot count, maximum payload length and nonzero epoch. Choose distinct epochs across mailboxes and resets to prevent stale references from matching new messages.

### `native.mailbox_stats`

Check the header, total extent and counters and return a snapshot. The selected slot's size is checked when looking up a message.

### `native.mailbox_send`

Copy a payload with a caller-defined tag to the tail. A full mailbox, oversized message or exhausted 64-bit sequence counter returns false without overwriting a pending message. Drain and reset with a fresh epoch after sequence exhaustion.

### `native.mailbox_peek`

Read metadata by zero-based distance from the head. Return `none()` if the index is outside the queue or the selected slot exceeds its payload limit.

### `native.mailbox_data`

Borrow the bytes of a current message. An invalid or released reference returns an empty view. Check the metadata with `mailbox_peek` to distinguish a valid empty payload. Never keep a view past release or reset.

### `native.mailbox_release`

Remove the head only if it matches the supplied message. Clear the entire slot before reuse. An out-of-order, expired or repeated release leaves the mailbox unchanged.

## Allocate temporary buffers in a workspace

A native library can manage a heap inside one exclusive byte buffer. All metadata stays in the buffer. An allocation is a checked handle. Get a fresh window after every resize, and stop using all previous windows before resizing or freeing. This example grows a copy and verifies that the new tail starts at zero.

```rustv
use native;

export fn grow_copy(native.Buffer work, int base, native.View source) -> bool {
    let size = native.length(source);
    if size == 0 || !native.heap_init(work, base) { return false; }
    let some(initial) = native.heap_alloc(work, size, 16) else { return false; };
    let output = native.heap_region(work, initial);
    if !native.copy(output, 0, source, 0, size) { return false; }
    let some(block) = native.heap_resize(work, initial, size + 1) else { return false; };
    let view = native.view(work);
    if native.heap_lookup(view, block.address) != some(block) { return false; }
    let data = native.heap_view(view, block);
    if !native.equal(native.slice(data, 0, size), source) || native.u8(data, size) != 0 {
        return false;
    }
    if !native.heap_free(work, block) { return false; }
    let some(stats) = native.heap_stats(view) else { return false; };
    return stats.used == 0 && stats.peak == size + 1 && stats.largest == stats.size - 88;
}
```

### `native.heap_init`

Initialize a buffer of at least 89 bytes. Supply the address of its first byte, or zero to align offsets relative to the buffer. The whole range must fit in `int`. Initialization discards all previous contents and invalidates outstanding handles. Keep other buffers, including `source` above, separate.

### `native.heap_alloc`

Request a positive number of zeroed bytes with a power-of-two alignment. The returned address is `base + offset`. This checks arithmetic using the supplied base. The host remains responsible for the actual alignment of the allocation. Returns `none()` on exhaustion, invalid input or a failed metadata check.

### `native.heap_region`

Borrow exactly the live payload for writing. An invalid handle gives a zero-length window. Do not retain a window across resize, release or reinitialization.

### `native.heap_view`

Borrow the initialized bytes for reading. Stale or altered handles return an empty view. As with all native windows, a view sees later writes to the same live memory.

### `native.heap_lookup`

Get the currently live allocation starting at an exact address. Interior addresses give `none()`. A reused address may refer to a different allocation. Retain the entire original handle when identity matters.

### `native.heap_resize`

Keep the alignment and common prefix. A larger allocation gets a zeroed tail. Prefer the same address, then try adjacent space and finally another span. On success use the returned handle. On failure the old one and its contents stay valid. Size zero fails.

### `native.heap_free`

Return a live allocation to the same heap and merge neighboring free spans. A stale or duplicate handle fails. Releasing does not erase the underlying storage. Future allocations are cleared before use.

### `native.heap_stats`

Walk the block chain, check its bounds and sizes, and report current use, peak use and remaining space. Every operation walks this chain, so cost grows with the number of spans. Keep metadata private and serialize access. Scope every handle to one initialization of one buffer.

## Prepare x64 exception tables

These routines write inactive tables into borrowed bytes. A numeric address tells the builder where the target will place those bytes. It grants no memory access. Use one table set per processor. Initialization overwrites the first two pages and leaves all four stacks untouched.

This example describes vector stubs 12 bytes apart, beginning at 1 MiB. The descriptor pages are at 2 MiB. Four 64 KiB stacks follow. The second page is the interrupt descriptor table (IDT).

```rustv
use native;

export fn inspect(native.Buffer data) -> bool {
    if !native.x64_fault_tables(data,0x200000,0x100000,12,0x202000,65536) {
        return false;
    }
    let table = native.region(data,4096,4096);
    let some(df) = native.x64_gate(native.view(table),8) else { return false; };
    if df.stack != 3 || df.address != 0x100060 { return false; }
    let debug = native.Gate(0x100024,8,1,0,true);
    return native.x64_set_gate(table,3,debug) &&
        native.x64_gate(native.view(table),3) == some(debug);
}
```

### `native.Gate`

An x64 interrupt or trap gate gives the handler address, code selector, interrupt stack table (IST) index, descriptor privilege level and gate kind. Keep privilege zero for kernel-only entry. A trap gate leaves the interrupt flag unchanged. See the [64-bit IDT layout](https://wiki.osdev.org/Interrupt_Descriptor_Table#64-bit_Mode).

### `native.x64_set_gate`

Replace one gate at index 0 through 255. The destination must have at least 4,096 bytes. A present gate needs a nonzero [canonical address](#prepare-x86-64-page-tables) and nonzero GDT selector divisible by eight. Pass a stack index from zero through seven and a privilege from zero through three. Zero selects no IST switch. Validate the code segment and backing memory separately. A failed check leaves the bytes unchanged.

### `native.x64_gate`

Read one present gate from a complete table. Return `none` for a bad index, a missing or unsupported gate, reserved bits or an invalid address or selector.

### `native.x64_fault_tables`

Supply an 8 KiB buffer and its page-aligned address. The 256 handler slots start at `first` and each reserves `stride` bytes, between 1 and 65,536. Four stacks start at `stacks` and each occupies `size` bytes. Use page multiples for both, and reserve a positive size. All three ranges must be nonempty, disjoint and in canonical address space with representable ends.

The first page holds a null descriptor, long code at selector 8, writable data at 16 and an available [task state segment](https://wiki.osdev.org/Task_State_Segment#Long_Mode) at 24. The GDTR and IDTR operands are at offsets 48 and 64. The TSS starts at 128. Keep the TSS descriptor writable when loading the task register. The IDT at offset 4,096 uses kernel interrupt gates. The ordinary stack is IST1. Non-maskable interrupts use IST2, double faults use IST3 and machine checks use IST4. This layout supplies neither user-mode transitions nor a hardware interrupt controller.

## Inspect an x64 fault

The input below is a 192-byte snapshot in RustV handoff order. Use a separate buffer of at least 1,024 bytes for the text report. The example recognizes a kernel write to a missing page and checks its exact address.

```rustv
use native;

export fn missing_page(native.View data, native.Buffer output, int address) -> bool {
    let some(f) = native.x64_fault(data) else { return false; };
    let some(p) = native.x64_page_fault(f) else { return false; };
    return !p.user && p.write && !p.protection && !p.reserved && p.address == address &&
        native.x64_register(data,4) == some(f.rsp) &&
        native.x64_report(output,data,0,0) != none();
}

fn example() -> bool {
    let trap = native.Fault(14,2,0x101000,8,2,0x200000,16,0x14000,0x1000);
    let reason = native.PageFault(0x14000,false,true,false,false,false,false,false);
    return native.x64_page_fault(trap) == some(reason);
}
```

### `native.Fault`

The exception vector and error word accompany the interrupted instruction pointer, flags, stack, selectors and control register values. Interpret CR2 as the faulting linear address only for a page fault.

### `native.x64_fault`

Decode 24 little-endian words. They contain CR2, CR3, the 15 integer registers other than RSP in encoding order, vector, error, RIP, CS, RFLAGS, RSP and SS. Vectors without a processor error code have a zero placeholder. This is a software snapshot with an IST switch. The raw stack at the first instruction of an exception handler has a different layout. Reject a wrong length, vector above 255, selectors wider than 16 bits or flags with bit one clear.

### `native.x64_register`

Return a general register by its instruction encoding number. Indices zero through seven correspond to RAX, RCX, RDX, RBX, RSP, RBP, RSI and RDI. Indices eight through fifteen give R8 through R15. An invalid index or frame returns `none`.

### `native.PageFault`

The address and first seven [page-fault code bits](https://cdrdv2-public.intel.com/843836/325384-sdm-vol-3abcd-dec-24.pdf#page=146) describe a protection violation, write access, user access, reserved bits, instruction fetch, protection key and shadow stack. Preserve the full error word for architecture extensions.

### `native.x64_page_fault`

Decode a page fault from vector 14. Other vectors yield `none`.

### `native.x64_report`

Write a plain text report and return its byte count. Include the image-relative offset for a saved instruction inside `[image,image+size)`. Pass zero for both values to omit that offset. A short buffer, invalid frame or overflowing range returns `none`. The report includes kernel addresses. Keep it with local diagnostics.

## Look up a kernel address

Use [`rustv-os --symbols`](../kernels.md#locate-a-fault-in-source) to attach function names to the boot record. Pass an absolute instruction address from the running kernel. This example writes a compact name for an address or a complete diagnostic for a saved exception.

```rustv
use native;

export fn describe(native.View boot, int address, native.Buffer out) -> int {
    let some(site) = native.boot_symbol(boot,address) else { return 0; };
    let mut w = native.write_bytes(out,native.writer(),native.symbol_name(boot,site));
    if site.line > 0 {
        w = native.write_byte(out,w,32);
        w = native.write_bytes(out,w,native.symbol_file(boot,site));
        w = native.write_byte(out,w,32);
        w = native.write_number(out,w,site.line,10,1);
    }
    if w.failed { return 0; }
    return w.size;
}

export fn report(native.View boot, native.View frame, native.Buffer out) -> int {
    return option_unwrap_or(native.x64_boot_report(out,frame,boot),0);
}
```

### `native.boot_symbol`

Look up a code address using the recorded load base and the function ranges in the supplied record. A missing table, invalid entry or address outside a recorded range yields `none`. The kernel reads the supplied bytes without following a physical address.

### `native.symbol_name`

Borrow the display name of the matching function from the same boot record. Returns an empty view when lookup no longer matches the saved range.

### `native.symbol_file`

Borrow the source basename. A location without source information has an empty file view and line zero.

### `native.x64_boot_report`

Write a [register report](#inspect-an-x64-fault) into at least 1,024 bytes. Append the function and hexadecimal displacement when available. Include a source basename and declaration line if supplied. An absent or invalid symbol entry leaves the original register report usable. An invalid boot record, frame or output buffer returns `none`.

## Map exception stacks and draw a report

`rustv-os --faults --paging` supplies the setup callback. A hand-written [fault adapter](uefi.md#link-an-exception-handler) can build the same mappings and display a preformatted report.

```rustv
use native;

export fn root(native.Buffer tables, native.View boot, int ro, int rw, int record, int bits) -> int {
    let some(address) = native.x64_fault_map(tables,boot,ro,rw,record,bits) else { return 0; };
    return address;
}

export fn display(native.Buffer video, native.View boot, native.View report) -> bool {
    return native.x64_fault_screen(video,boot,report);
}
```

### `native.x64_fault_map`

Use the same inputs as [`native.x64_boot_map`](#set-up-a-paged-efi-handoff). Allow 71 extra pages between the end of the boot record and the 1 MiB table arena. In the last 71 pages below the arena, keep the first two pages read-only for the descriptors, the third writable for the latch and the remaining 68 as four groups of one unmapped guard and 16 writable stack pages. All are non-executable. Returns the root address or `none`. Discard the inactive map on failure.

### `native.x64_fault_screen`

Draw up to 1,024 bytes of report text on the boot display. This clears the visible area and chooses a text scale from 1 to 3. A missing display, resolution below 320 by 200, short framebuffer or oversized report returns `false` without drawing. The [custom handler](../kernels.md#stop-on-a-kernel-fault) receives the text ready to display.

## Prepare x86-64 page tables

Use an exclusive, inactive buffer. This example splits one 2 MiB mapping, changes permissions for one 4 KiB page, then restores the original mapping. Give it a 20 KiB buffer. The declared base is a physical address for the table storage. It need not equal the virtual address of the host buffer.

```rustv
use native;

export fn plan(native.Buffer tables, int base) -> bool {
    let address = 0xffff800000000000;
    let size = 2097152;
    let some(data) = native.x64_flags(true, false, false, false, 0) else { return false; };
    let some(read) = native.x64_flags(false, false, false, false, 0) else { return false; };
    if !native.x64_canonical(address) || !native.x64_init(tables, base, 40) ||
        !native.x64_map(tables, address, 0x400000, size, 1, data) ||
        !native.x64_split(tables, address, size) ||
        !native.x64_protect(tables, address + 4096, 4096, 1, read) { return false; }
    let view = native.view(tables);
    let some(page) = native.x64_walk(view, address + 4097) else { return false; };
    if page.flags != read || native.x64_translate(view, address + 4097) != some(0x401001) ||
        !native.x64_protect(tables, address + 4096, 4096, 1, data) ||
        !native.x64_merge(tables, address, size) ||
        !native.x64_unmap(tables, address, size, 1) { return false; }
    let some(stats) = native.x64_stats(view) else { return false; };
    return stats.tables == 1 && stats.root == base + 4096;
}
```

### `native.x64_canonical`

Check that bits 63 through 48 repeat bit 47. This describes four-level paging. The gap between the low and high halves cannot be mapped.

### `native.x64_init`

Initialize 2 through 1025 whole 4 KiB pages on a little-endian host. The first page holds bookkeeping and the second holds the PML4 root. Additional pages are cleared on first use. Supply a 4 KiB aligned physical base and a physical address width from 32 through 52 bits. Initialization invalidates previous mappings.

### `native.x64_flags`

Choose writable, executable, user and global bits plus a page attribute table index from 0 through 7. Writable executable leaves and global user leaves are rejected. The PAT index selects a hardware configuration. These checks apply to individual translations. The caller controls physical aliases and cache consistency.

### `native.x64_map`

Map `count` consecutive virtual pages starting at `start` to consecutive physical pages starting at `physical`. Both addresses must be multiples of `size`. Choose 4 KiB, 2 MiB or 1 GiB in bytes. Use 1 through 524288 pages, all in one canonical half, and check hardware support before using large pages. A conflicting leaf or subtable fails even if the mapping would be identical.

Map, protect and unmap check the tree and the entire range before changing any entry. Use a batch for adjacent pages. All edits require one owner. Never edit live processor tables with these operations. They do not synchronize processors or invalidate cached translations.

### `native.x64_walk`

Read the mapping covering any byte address. The result includes the base of each page, flags and access history. An absent page or invalid path gives `none()`. Use `x64_stats` to inspect the rest of the tree.

### `native.x64_translate`

Translate a virtual byte address, including the offset within the mapped page. The resulting integer does not grant access to memory.

### `native.x64_stats`

Audit the full tree. Check reverse links, table ownership, reserved bits and leaf alignment, and count table pages and mappings by size. A malformed tree gives `none()`.

### `native.x64_protect`

Replace the flags for a range of existing leaves. All pages must have the specified size. Preserve the accessed and dirty bits.

### `native.x64_unmap`

Remove the requested leaves and return empty intermediate tables to the arena. Physical frames remain the caller's responsibility.

### `native.x64_split`

Subdivide a 1 GiB or 2 MiB leaf into 512 smaller leaves, preserving translations, flags and access history. Supply the original start and size. Requires one unused table.

### `native.x64_merge`

Coalesce 512 consecutive, equally protected mappings. Supply the larger start and size. Both virtual and physical spans must be aligned to that size. Aggregate accessed and dirty bits from the smaller leaves.

## Set up a paged EFI handoff

The [OS command](../kernels.md#use-four-level-paging) generates the equivalent of this setup function when you select `--paging`. Its first argument holds the boot record and the second is reserved by the adapter. A custom handoff can use the same function with [`uefi.link_paged`](uefi.md#link-a-page-setup-function).

```rustv
use native;

export fn prepare(native.View boot, native.Buffer arena, int layout, int bits) -> int {
    let ro = (layout & 65535) * 4096;
    let rw = ((layout >> 16) & 65535) * 4096;
    let record = (layout >> 32) * 4096;
    let some(root) = native.x64_boot_map(arena, boot, ro, rw, record, bits) else { return 0; };
    return root;
}
```

### `native.x64_boot_map`

Prepare an identity mapping for the current EFI image and its optional framebuffer. Supply the 1 MiB arena immediately below the workspace, the boot record, three page-aligned image-relative byte offsets for constants, writable globals and the boot record, and the CPU physical width. The stack begins one guard page above the workspace. Returns the root address on success. Discard the entire arena on failure. The EFI adapter installs the tables after this call returns.

## Browse an in-memory FAT volume

Use the [hosted FAT tools](fat.md) to build and check a volume. These native functions work directly on a borrowed image. The first byte must be the volume boot sector. For a partition inside a disk, pass a slice starting at its boot sector. Keep the image unchanged, its entries associated with that image, and all output and scratch memory disjoint from the image and path. A kernel can use these functions after leaving firmware boot services. See the [directory viewer](../kernels.md#read-a-fat-volume-after-boot).

```rustv
use native;

export fn read_prefix(native.View image, native.Buffer names, native.Buffer output) -> bool {
    if native.capacity(names) < native.fat_name_bytes() { return false; }
    let some(info) = native.fat_mount(image) else { return false; };
    let some(folder) = native.fat_open(image,b"/",names) else { return false; };
    let some(first) = native.fat_next(image,folder,0,names) else { return false; };
    if first.done || native.length(native.fat_name(native.view(names),first)) == 0 ||
        native.length(native.fat_alias(native.view(names),first)) == 0 { return false; }
    let some(item) = native.fat_open(image,b"Read me.txt",names) else { return false; };
    if item.directory || item.size == 0 || info.clusters == 0 { return false; }
    let head = native.fat_span(image,item,0);
    if native.length(head) == 0 || native.capacity(output) > item.size { return false; }
    return native.fat_read(image,item,0,output);
}
```

### `native.fat_mount`

Check the BIOS parameter block, table capacity, reserved entries, active or mirrored FAT and root chain. Return the geometry. Accept FAT12, FAT16 or FAT32 with 512 to 4096 bytes per sector, at most 64 KiB per cluster and up to four copies of the table. This inspects one volume. For a complete ownership scan that identifies cross-links and lost clusters, use [fat.check](fat.md) on the host.

### `native.fat_name_bytes`

Return the required scratch size in bytes. The current 800-byte workspace holds both a long name and a short alias in UTF-8. It can be reused for every lookup and enumeration step. Copy names out before reusing the buffer.

### `native.fat_open`

Resolve a UTF-8 path and validate the selected allocation chain. Empty input or a single slash selects the root. Use an optional leading slash and single slashes between components. Reject empty components, dot entries, invalid characters, duplicate matches, ancestor loops, missing files and malformed chains. The limits are 16,384 path bytes, 64 components, 255 UTF-16 units per component and 2 MiB per directory.

Lookup accepts VFAT names and CP437 short aliases. ASCII letters ignore case. All other scalars must match exactly. A broken long-name sequence falls back to its valid short alias. The scratch buffer holds both names on success except for the root.

### `native.fat_next`

Pass an opened directory, cursor zero and the scratch buffer. For each result with `done` false, read its names and use `next` as the next cursor. Skip deleted slots, volume labels and the two dot entries. A result with `done` true is the normal end. None signals an error. Enumeration validates the parent chain and entry metadata. Payload chains are checked when opening or reading the file.

### `native.fat_name`

Borrow the displayed UTF-8 name from the scratch view used by the most recent successful lookup or enumeration. Damaged long names yield their short alias. The root and end marker have empty names.

### `native.fat_alias`

Borrow the decoded short name, including any extension, from that same scratch view. Neither name has a terminating NUL.

### `native.fat_span`

Borrow the contiguous run beginning at a byte offset in a file. The run ends at a fragment boundary or at the recorded length. An empty view means end of file, an invalid range, a directory or damaged metadata. Advance by the returned length for the next run.

### `native.fat_read`

Fill the whole destination starting at a byte offset, following fragments as needed. Use `native.region` to choose the exact count. An empty output at EOF succeeds. A range past EOF, directory, changed short entry or damaged chain fails before copying. Keep the image and output disjoint. Both read helpers recheck the entry and chain on each call, so prefer large windows when reading a long file.

## Read named boot files

Pass the bytes from `native.boot_resource` or any other borrowed archive to this function. It checks the first entry, then looks up a file by its exact UTF-8 name. See [Pack files for a kernel](initrd.md) for the host writer and the archive limits.

```rustv
use native;

export fn load_message(native.View archive, native.Buffer out) -> bool {
    let some(count) = native.initrd_count(archive) else { return false; };
    if count == 0 { return false; }
    let some(first) = native.initrd_entry(archive, 0) else { return false; };
    if native.length(native.initrd_name(archive, first)) == 0 { return false; }
    let some(file) = native.initrd_find(archive, b"boot/message.txt") else { return false; };
    if file.directory || file.size > native.capacity(out) { return false; }
    let data = native.initrd_data(archive, file);
    return native.copy(out, 0, data, 0, file.size);
}
```

### `native.initrd_count`

Check the whole uncompressed archive and return the number of entries before the trailer. The reader uses a fixed 2,048-word table of name offsets on the stack. Budget for that table plus call frames. A valid empty archive yields `some(0)`.

### `native.initrd_entry`

Read one entry starting at a byte offset. Start at zero and advance to `next` for each entry. The trailer, a bad record or an out-of-bounds offset returns `none()`. Validate the entire archive with `initrd_count` before iterating to check duplicates, parent paths, trailer and final padding.

### `native.initrd_name`

Borrow the normalized name without its terminating zero. Use the original, unchanged archive for all entry operations. A failed metadata or checksum check yields an empty view.

### `native.initrd_data`

Borrow the payload of a regular file. Directories, empty files and failed entry checks yield empty views. Use the directory flag and expected size to distinguish them.

### `native.initrd_find`

Validate the whole archive, then return a matching entry. Invalid input and missing names both yield `none()`. For many lookups, walk the validated archive once with `initrd_entry` instead.

## Inspect a firmware snapshot

With [`rustv-os --acpi`](../kernels.md#capture-firmware-tables), the boot record can include a small directory of firmware tables. These calls borrow the copies in the record. A kernel can keep reading them when only its own pages are mapped.

```rustv
use native;

export fn cpu_count(native.View boot) -> int {
    let some(tables) = native.boot_tables(boot) else { return 0; };
    let some(pointer) = native.acpi_root(native.boot_table(boot, b"RSD PTR ", 0)) else { return 0; };
    let name = if pointer.extended { b"XSDT" } else { b"RSDT" };
    let dir = native.boot_table(boot, name, 0);
    if native.acpi_count(dir) != some(tables.entries) { return 0; }
    let some(first) = native.acpi_address(dir, 0) else { return 0; };
    if first == 0 { return 0; }
    let madt = native.boot_table(boot, b"APIC", 0);
    let some(header) = native.acpi_header(madt) else { return 0; };
    if header.length != native.length(madt) { return 0; }
    let some(summary) = native.apic_info(madt) else { return 0; };
    return summary.enabled;
}
```

### `native.boot_tables`

Return a summary of a completed snapshot. The directory count includes skipped entries. The captured count excludes the root pointer and directory. A missing or incomplete copy, an invalid checksum or inconsistent bounds gives `none()`.

### `native.boot_table`

Find the zero-based occurrence of an exact byte signature. Use `b"RSD PTR "` including the final space for the root pointer and `b"RSDT"` or `b"XSDT"` for its directory. The other available signatures are `b"APIC"`, `b"MCFG"`, `b"HPET"` and `b"FACP"`. A missing entry or invalid snapshot gives an empty view.

### `native.acpi_root`

Check the root pointer signature and 20-byte checksum. For revision 2 and later also check the full length and extended checksum. Use the 64-bit directory address when present, otherwise the 32-bit address. An absent address fails the read.

### `native.acpi_header`

Check an ACPI description table with a 36-byte header, a printable four-byte signature, a length of at most 16 MiB and a valid checksum. The view can include trailing bytes. All these ACPI readers require a little-endian host and accept unaligned data. See the [ACPI table definitions](https://uefi.org/specs/ACPI/6.5_A/05_ACPI_Software_Programming_Model.html).

### `native.acpi_count`

Check the directory signature, header and array size. A valid directory has 1 to 4,096 physical addresses, four bytes each for RSDT and eight for XSDT.

### `native.acpi_address`

Return a single nonzero physical address. An out-of-range index or a zero slot gives `none()`. The value is a number. Use `boot_table` to access a copy.

## Read interrupt controllers

A Multiple APIC Description Table (MADT) describes processors, interrupt controllers and interrupt routing. Each index below counts records of the requested kind, starting at zero. Check the entire table even when the desired entry comes first.

```rustv
use native;

export fn timer_route(native.View madt) -> int {
    let some(info) = native.apic_info(madt) else { return ~0; };
    let some(cpu) = native.apic_processor(madt, 0) else { return ~0; };
    let some(io) = native.io_apic(madt, 0) else { return ~0; };
    if !cpu.enabled || io.first != 0 { return ~0; }
    for i in 0..info.overrides {
        let some(route) = native.irq_override(madt, i) else { return ~0; };
        if route.irq == 0 { return route.interrupt; }
    }
    return 0;
}
```

### `native.apic_info`

Read the local APIC address, legacy PIC flag and record counts. A single valid 64-bit local APIC address override takes precedence. Truncated records, duplicate address or ISA source overrides and invalid controller addresses fail validation. Unknown well-formed record kinds are skipped.

### `native.apic_processor`

Read a local APIC or x2APIC processor record in firmware order. Disabled processors also have indices. Check `enabled` before using a processor and check for repeated IDs before constructing your own routing table.

### `native.io_apic`

Read an I/O APIC identifier, page-aligned register address and first global system interrupt number.

### `native.irq_override`

Read the global interrupt number and signal flags for a remapped ISA interrupt. Each ISA source from 0 to 15 can appear at most once.

## Locate a PCIe configuration register

The MCFG describes memory windows for PCI Express configuration space. This example computes the vendor register address for a function in the first window. It performs no register access.

```rustv
use native;

export fn vendor_address(native.View mcfg, int bus, int device, int function) -> int {
    let some(count) = native.mcfg_count(mcfg) else { return 0; };
    if count == 0 { return 0; }
    let some(area) = native.mcfg_region(mcfg, 0) else { return 0; };
    let some(at) = native.ecam_address(area, bus, device, function, 0) else { return 0; };
    return at;
}
```

### `native.mcfg_count`

Check the header and 1 to 256 complete allocation records. Bus ranges must be ordered within each record. Two windows cannot overlap physically or cover the same bus in the same segment.

### `native.mcfg_region`

Return one zero-based record after validating the whole table. The base must be aligned to one MiB and the last byte must fit in a 64-bit address.

### `native.ecam_address`

Calculate the physical address for a bus in range, device 0 to 31, function 0 to 7 and byte offset 0 to 4,095. The [base corresponds to bus zero](https://docs.kernel.org/PCI/acpi-info.html) even when the window starts at a higher bus. Map the appropriate page with the device's required cache policy before any access.

## Supply a firmware collector

The [EFI linker](uefi.md#link-a-firmware-collector) calls this function during handoff when you use `--acpi`. Most kernels only need the read-only snapshot calls.

```rustv
use native;

export fn collect(native.Buffer boot) -> int {
    let some(request) = native.acpi_request(boot) else { return 0; };
    return request.physical;
}
```

### `native.acpi_request`

Advance the copying protocol once. Use the adapter's writable record with a freshly zeroed 512 KiB reservation immediately before its memory map. A request describes one physical source range and one destination inside the reservation. Complete the copy before the next call. The adapter handles the copy while firmware mappings still exist. The reader rejects a range outside a single ACPI reclaimable or ACPI NVS descriptor. It also checks for ambiguous or overlapping memory descriptors. `none()` ends collection. Check `boot_tables` for a completed snapshot.

## Inspect a PCI inventory

Build a kernel with [`--pci`](../kernels.md#collect-pci-devices) to inspect the configuration snapshots provided by the boot adapter. Check whether the capture is complete before assuming a device is absent.

```rustv
use native;

export fn storage_count(native.View boot) -> int {
    let some(inventory) = native.pci_inventory(boot) else { return ~0; };
    if inventory.handles != inventory.count { return ~0; }
    let mut count = 0;
    for index in 0..inventory.count {
        let some(slot) = native.pci_location(boot,index) else { return ~0; };
        let data = native.pci_config(boot,index);
        let some(h) = native.pci_header(data) else { return ~0; };
        if slot.segment == 0 && h.class_code == 1 { count += 1; }
    }
    return count;
}
```

### `native.pci_inventory`

Validate the boot record and every captured PCI function, including unique segment, bus, device and function coordinates. The loader can store up to 256 functions. Compare `handles`, the number of PCI I/O handles reported by firmware, with `count`, the number captured. Missing or invalid inventories return `none()`.

### `native.pci_location`

Read the coordinates at a zero-based inventory index. This checks the summary and selected entry. Use `native.pci_inventory` once to check all entries and rule out duplicates.

### `native.pci_config`

Borrow the 256 conventional configuration bytes at an inventory index. An unavailable or invalid entry gives an empty view. The bytes describe boot-time state.

### `native.pci_header`

Decode an endpoint, PCI bridge or CardBus header from at least 64 bytes on a little-endian host. Reject vendor IDs zero and 65535 and unknown layouts. The header keeps the multifunction flag separate from the layout and reports the number of ordinary BAR slots.

## Read PCI resources

A device register can contain a bus address for memory or I/O space. The caller supplies an independently established resource size. The decoded bus address may require translation before it can be used by a processor.

```rustv
use native;

export fn register_address(native.View config, int assigned_bytes) -> int {
    let some(bar) = native.pci_bar(config,0) else { return 0; };
    if bar.io { return 0; }
    let some(reg) = native.pci_resource(bar,assigned_bytes,32,4) else { return 0; };
    return reg;
}

export fn bus_limit(native.View config) -> int {
    let some(bridge) = native.pci_bridge(config) else { return ~0; };
    return bridge.subordinate;
}
```

### `native.pci_bar`

Read a zero-based base address register (BAR) slot from a [configuration header](https://github.com/torvalds/linux/blob/master/include/uapi/linux/pci_regs.h). Endpoints have six slots and bridges two. A 64-bit memory BAR consumes two consecutive slots. Asking for its upper half returns `none()`. Reserved formats and truncated pairs fail. A zero address can mean an unassigned or unused register. This read cannot determine the size or presence of an unassigned BAR.

### `native.pci_resource`

Check a nonempty byte range against an assigned BAR and a caller-supplied power-of-two size. The size must be at least four bytes for I/O or 16 for memory. Require a nonzero aligned base and a representable last byte. The result is a bus address. The function neither maps memory nor enables device decoding.

### `native.pci_bridge`

Read primary, secondary and subordinate bus numbers from a type 1 header. Decode conventional 4 KiB I/O windows and 1 MiB memory and prefetchable windows. Base and limit encodings must agree. A base above its limit disables that window. Check the command bits separately before assuming the bridge forwards traffic.

## Walk PCI capabilities

The linked records in configuration space can appear in a different order than their byte offsets. Every query checks the whole chain, even after finding a match. Use `false` for conventional capabilities and `true` for the extended list in a separate PCI Express snapshot.

```rustv
use native;

export fn express_offset(native.View config) -> int {
    let some(total) = native.pci_capability_count(config,false) else { return 0; };
    for i in 0..total {
        let some(cap) = native.pci_capability(config,false,i) else { return 0; };
        if cap.kind == 16 { return cap.offset; }
    }
    return 0;
}

export fn serial_offset(native.View extended) -> int {
    let some(serial) = native.pci_find(extended,true,3,0) else { return 0; };
    return serial.offset;
}
```

### `native.pci_capability_count`

Return the number of linked capabilities, or `none()` on truncation, bad alignment, an out-of-range pointer or a cycle. In a conventional list the status bit enables the initial pointer. Extended input starts at configuration offset zero and needs at least 260 bytes. Its first extended record begins at byte 256. A first word of zero or all ones represents an empty extended list. The reader examines at most 4,096 bytes.

### `native.pci_capability`

Read a record by its zero-based position in chain order. The version field is zero for conventional capabilities. A next offset of zero ends a list.

### `native.pci_find`

Read the zero-based occurrence of a capability ID. The conventional ID fits in one byte and the extended ID in two. Missing matches and malformed chains return `none()`.

## Decode interrupt capabilities

Read message-signaled interrupt settings from snapshots. MSI-X stores the vectors and pending bits in separate memory regions. Supply a view of each region starting at its advertised byte offset. These functions never read device memory through a numeric address.

```rustv
use native;

export fn interrupt_capacity(native.View config) -> int {
    if let some(x) = native.pci_msix(config) { return x.vectors; }
    if let some(m) = native.pci_msi(config) { return m.capacity; }
    return 0;
}

export fn waiting(native.View config, native.View table, native.View bits, int index) -> int {
    let some(x) = native.pci_msix(config) else { return 0; };
    let some(row) = native.pci_vector(x,table,index) else { return 0; };
    let some(pending) = native.pci_pending(x,bits,index) else { return 0; };
    if pending && x.enabled && !x.masked && !row.masked { return 1; }
    return 0;
}
```

### `native.pci_msi`

Read the first MSI capability. Decode the 32- or 64-bit message address, message data and optional per-vector mask and pending words. The configured vector count cannot exceed the advertised capacity of up to 32. Check `enabled` separately. A capability whose body crosses a neighboring header fails.

### `native.pci_msix`

Read the first MSI-X capability. Return the vector count, enable and function mask flags and both regions' BAR slots, byte offsets and sizes. The references must name memory BARs and the two regions cannot overlap in the same BAR. Check both extents against the actual assigned sizes with `native.pci_resource`.

### `native.pci_vector`

Read one 16-byte MSI-X vector entry at a zero-based index. The borrowed view must contain the whole table and the message address must be four-byte aligned.

### `native.pci_pending`

Read one vector's pending bit. The pending array needs one eight-byte word per group of up to 64 vectors. A short view or out-of-range index returns `none()`.

## Format into a fixed buffer

Start with an empty writer, append bytes and numbers, and pass its new state into each operation. The buffer stays with the caller.

```rustv
use native;

export fn address(native.Buffer out, int value) -> int {
    let mut w = native.write_bytes(out,native.writer(),b"0x");
    w = native.write_number(out,w,value,16,16);
    w = native.write_byte(out,w,10);
    if w.failed { return 0; }
    return native.length(native.written(native.view(out),w));
}
```

### `native.writer`

Create a cursor at offset zero. No bytes are cleared. Use one buffer for a sequence of writes. A failed write preserves the previous count and sets `failed`. Later appends leave the buffer alone.

### `native.write_bytes`

Append a complete view. An overlapping source works like `native.copy`. Insufficient space fails before copying any bytes.

### `native.write_byte`

Append one value from 0 through 255.

### `native.write_number`

Write an unsigned integer in base 2 through 36 with lowercase digits. A minimum width of 0 through 64 pads with leading zeros. The writer checks the complete width before storing a digit.

### `native.written`

Borrow the committed prefix of a view. Failure or a view shorter than the committed count returns an empty view.

## Handle a serial event

The [serial boot adapter](../kernels.md#run-an-interactive-serial-monitor) makes one call on startup, one for each received byte or line error, and extra calls when the kernel asks to send more output. This example also works with a host supplying simulated events. Supply a fresh 4 KiB output window for each call.

```rustv
use native;

export fn echo(int signal, native.Buffer out) -> int {
    let some(e) = native.serial_event(signal) else { return 0; };
    let w = native.writer();
    let mut reply = native.serial_wait(w);
    if e.opened {
        reply = native.serial_more(native.write_bytes(out,w,b"Hello\r\n"));
    } else if e.more {
        reply = native.serial_wait(native.write_bytes(out,w,b"> "));
    } else if e.errors != 0 {
        reply = native.serial_exit(w,1);
    } else if let some(byte) = e.data {
        reply = native.serial_wait(native.write_byte(out,w,byte));
    }
    let some(control) = native.serial_control(reply) else { return 0; };
    return control;
}
```

### `native.serial_event`

Decode an adapter word. Zero means startup and one requests another output block. Otherwise bits 8 through 12 hold the low five bits of the UART line status register. Bit 8 indicates data in bits 0 through 7. Bits 9 through 12 signal overrun, parity error, framing error and break. Errors may accompany a byte. Discard a damaged command before acting on the next one. Reserved bits and data without the ready bit fail. The source adapter already performs this conversion.

### `native.serial_wait`

Send the written prefix and wait for input. The prefix may be empty.

### `native.serial_more`

Send a nonempty prefix, then call back with `more` set. Save progress in the persistent workspace before returning. Finish a sequence promptly because incoming data may fill the UART FIFO.

### `native.serial_exit`

Send the final prefix, drain transmission and stop with a status between 0 and 127. The QEMU exit device receives this status when emulator mode is enabled.

### `native.serial_control`

Encode the output size in the low 16 bits. The upper bits are zero to wait, one to continue, or the exit status plus two to stop. An invalid status, simultaneous exit and continuation, a failed writer, a size over 4,096 or an empty continuation returns `none()`. A kernel built with `--serial` returns a `native.SerialReply` and leaves encoding to the adapter.

## Decode a PC mouse

Reserve 32 bytes per [PS/2 mouse](https://wiki.osdev.org/PS/2_Mouse). Feed only bytes from its movement packets, in order. Keep controller replies separate. Start with device ID 0 for standard packets, 3 for a wheel or 4 for a wheel and two side buttons. Use the mode reported by the device. The decoder does no port I/O.

This example turns each left press into a canvas position. For an 800 by 600 display, after restoring (40,32), `09 06 02` moves to (46,30) and presses the left button. The same code works with a scaled view inside the screen. A break in the byte stream cancels the gesture.

```rustv
use native;

fn start_pointer(native.Buffer work, native.Surface screen) -> bool {
    if !native.mouse_init(work,0,screen.width,screen.height) { return false; }
    // Restore a previously selected position.
    if !native.mouse_place(work,native.Point(40,32)) { return false; }
    let some(p) = native.mouse_pointer(native.view(work)) else { return false; };
    p.x == 40 && p.y == 32 && p.buttons == 0
}

fn left_press(native.Canvas canvas, native.MouseEvent event) -> option<native.Point> {
    if event.cancelled || (event.pressed & 1) == 0 { return none(); }
    native.canvas_pick(canvas,native.Point(event.after.x,event.after.y))
}

fn feed_pointer(native.Buffer work, native.Canvas canvas,
    int byte, bool lost) -> option<native.Point> {
    if lost {
        native.mouse_cancel(work);
        return none();
    }
    let event = native.mouse_step(work,byte)?;
    left_press(canvas,event)
}

// A different driver can deliver the same event to the widget.
fn tap(native.Canvas canvas, int x, int y) -> option<native.Point> {
    let start = native.Pointer(x,y,0);
    let end = native.Pointer(x,y,1);
    left_press(canvas,native.MouseEvent(start,end,1,0,0,0,false,false,false))
}

export fn check_pointer(native.Buffer work) -> bool {
    let some(screen) = native.surface(800,600,800,0) else { return false; };
    let some(canvas) = native.canvas_fit(screen,400,300) else { return false; };
    if !start_pointer(work,screen) { return false; }
    if feed_pointer(work,canvas,0x09,false) != none() ||
        feed_pointer(work,canvas,0x06,false) != none() { return false; }
    let hit = feed_pointer(work,canvas,0x02,false);
    hit == some(native.Point(23,15)) && hit == tap(canvas,46,30)
}
```

### `native.Pointer`

Describe the cursor in screen pixels, relative to the top left. The held button mask uses 1 for left, 2 for right, 4 for middle, 8 for back and 16 for forward.

### `native.MouseEvent`

Describe a change with the old and new pointers, press and release masks, wheel steps up and down, horizontal and vertical overflow flags and a cancellation flag. A drag can track `after.buttons`. A click should require a corresponding press and an uncancelled release over the same target.

### `native.mouse_init`

Start at `(width/2,height/2)` with all buttons up. Reset pending bytes. Return false without changing storage for fewer than 32 bytes, an unsupported ID or dimensions outside 1 through 4,294,967,295. Only the first 32 bytes are used.

### `native.mouse_pointer`

Read the last complete position and held buttons, including while waiting for the rest of a packet. Return `none()` for invalid state.

### `native.mouse_place`

Reposition the pointer without altering held buttons or pending bytes. Return false for an invalid decoder or an out-of-bounds point. A pending displacement applies to the new position.

### `native.mouse_step`

Consume one byte. Ignore values above 255. Wait for bit 3 at the start of each packet. Expect three bytes for ID 0 and four for IDs 3 and 4. Return `none()` until there is an event or on invalid state.

Clamp nine-bit relative movement to the screen. A device overflow holds the affected axis and sets `lost_x` or `lost_y`. Other movements and button changes still apply. For ID 3 the wheel uses a signed byte. For ID 4 it uses the signed low nibble followed by two side buttons. Negative steps scroll up, as in [QEMU's PS/2 implementation](https://github.com/qemu/qemu/blob/master/hw/input/ps2.c). Reserved high bits in an ID 4 packet cancel the gesture.

### `native.mouse_cancel`

Discard any partial packet and release all buttons while keeping the last position. The returned event has `cancelled` set, even if nothing was held. Return `none()` for invalid state. Call this on a controller error before accepting a new packet.

### `native.canvas_pick`

Convert a physical screen point to a logical pixel inside a [canvas](#draw-a-scaled-panel) or a nested region. Return `none()` for invalid geometry or a point outside the view, including the margins around a centered drawing.

## Decode a PC keyboard

Use 40 bytes per keyboard and feed translated [scan code set 1](https://wiki.osdev.org/PS2_Keyboard#Scan_Code_Set_1) from the first keyboard port. Supply the controller bytes in order. Preserve the buffer between calls, even when there is no event. For another keyboard layout, use the physical code and modifier flags to select characters yourself.

This example shares a workspace between the key decoder and the [line editor](#edit-a-line-of-input). Pass `reset` on the first call. Pass `lost` if bytes went missing. Call once per input byte and use the returned length when someone submits a nonempty line. For example, `2a 1e 9e aa 30 b0 1c` submits `Ab`. Read it with `native.line_text` over the 256-byte line region.

```rustv
use native;

export fn type_one(native.Buffer work, int scan, bool reset, bool lost) -> int {
    if native.capacity(work)<296 { return 0; }
    let keys = native.region(work,0,40);
    let line = native.region(work,40,256);
    if reset && (!native.keyboard_init(keys) || !native.line_init(line)) { return 0; }
    if lost && !native.key_release_all(keys) { return 0; }
    let some(event) = native.key_step(keys,scan) else { return 0; };
    let state = native.view(keys);
    let some(modifiers) = native.key_modifiers(state) else { return 0; };
    if modifiers.meta || native.key_held(state,0x38) { return 0; }
    let some(byte) = native.key_for_line(event) else { return 0; };
    let some(next) = native.line_step(line,byte) else { return 0; };
    if !next.complete || next.cancelled || next.rejected { return 0; }
    next.size
}

// A second input source can inject a Delete press into the same editor.
export fn delete_at_cursor(native.Buffer work) -> bool {
    if native.capacity(work)<296 { return false; }
    let flags = native.Modifiers(false,false,false,false,false,false,false);
    let key = native.KeyEvent(0xd3,true,false,flags,none());
    let some(byte) = native.key_for_line(key) else { return false; };
    let some(next) = native.line_step(native.region(work,40,256),byte) else { return false; };
    !next.rejected
}
```

### `native.Modifiers`

Describe Shift, Ctrl, Alt, Meta, Caps Lock, Num Lock and Scroll Lock in that order. This lets a different input device supply its own modifier snapshot.

### `native.KeyEvent`

Make a key transition from a physical code, press and repeat flags, modifiers and an optional ASCII value. For example, a USB keyboard driver can supply a translated event directly to `native.key_for_line`. Constructing a value leaves the decoder's state unchanged.

### `native.keyboard_init`

Initialize the first 40 bytes. Return false without writing to a smaller buffer. Initially no keys or locks are active. Keep a separate state per device.

### `native.key_step`

Consume one byte. A key event reports the physical key and modifier state after the transition. A press can carry a US ASCII value. Releases, Alt and Meta do not produce characters. Shift and Caps Lock combine on letters. Shift inverts Num Lock for keypad digits. A repeated press never toggles a lock twice.

The code is the make byte without the break bit. Add 128 for a key introduced by `E0`. For example, left Ctrl is `0x1d` and right Ctrl is `0x9d`. The extended Left arrow is `0xcb` and the keypad 4 key is `0x4b`. Print Screen has code `0xb7`. Pause emits one press with code 255 and never remains held.

Return `none()` for an incomplete sequence, a fake Shift prefix, an unsupported code, an unmatched release, an invalid buffer or an input above 255. The decoder handles ordinary US keys, F1–F12, keypad, navigation, Print Screen, Pause, Break, Meta and Menu. Feed translated scan bytes only, after handling device commands and any auxiliary port data.

### `native.key_held`

Test the physical key by code, even when it has no character. An invalid code or state returns false.

### `native.key_modifiers`

Read both sides of Shift, Ctrl, Alt and Meta as combined flags. The lock flags are local toggles. Driving keyboard LEDs is a separate device operation.

### `native.key_release_all`

Clear held keys and partial sequences after losing input. Preserve lock toggles. Input bytes `00` and `ff` trigger the same reset. Return false for invalid storage.

### `native.key_for_line`

Map a pressed key to a single `native.line_step` byte. Accept printable characters, Enter, Tab, Backspace, Left, Right, Home, End, Delete and the editor's Ctrl commands. Escape cancels the current line. Ignore releases and unsupported shortcuts.

## Edit a line of input

Reserve 24 bytes of state and 1 to 4,096 bytes of payload. This example processes one packet, which can stop in the middle of a character. Read the submitted bytes before sending another key.

```rustv
use native;

export fn enter(native.Buffer storage, native.View packet, bool reset) -> int {
    if reset && !native.line_init(storage) { return 0; }
    for i in 0..native.length(packet) {
        let some(next) = native.line_step(storage,native.u8(packet,i)) else { return 0; };
        if next.complete { break; }
    }
    let some(state) = native.line_state(native.view(storage)) else { return 0; };
    if !state.complete || state.rejected || state.cancelled { return 0; }
    return native.length(native.line_text(native.view(storage)));
}
```

### `native.line_init`

Initialize a 25 to 4,120 byte buffer. Pass the same region for every key. Use a subregion when the workspace also holds application data.

### `native.line_step`

Feed one byte from 0 through 255. A successful step returns the updated state. The editor buffers incomplete UTF-8 scalars and terminal key sequences between calls. It edits by Unicode scalar. A tab inserts one space.

| Key | Effect |
| --- | --- |
| Left, Right, Ctrl+B, Ctrl+F | Move one scalar |
| Home, End, Ctrl+A, Ctrl+E | Move to the beginning or end |
| Backspace, DEL byte | Erase the preceding scalar |
| Delete key, Ctrl+D | Erase the next scalar |
| Ctrl+U, Ctrl+K, Ctrl+W | Remove text before the cursor, after it, or back through the previous space-separated word |
| Ctrl+C | Clear and cancel the current line |
| CR, LF, CRLF | Submit once |

Unsupported escapes, invalid UTF-8, disallowed control bytes and overflow reject the whole line. The editor discards input until the next line ending or cancellation. A byte above 255 or invalid storage returns `none()`. Check `complete && !cancelled && !rejected` before executing a command. After completion the next byte starts a new line. An LF immediately after CR only clears the completed line.

### `native.line_state`

Read the current size, byte cursor, capacity and completion flags. Invalid bounds, broken text or a cursor inside a scalar fail. Keep the region private to one editor.

### `native.line_text`

Borrow the current UTF-8 bytes up to the committed size. Pending scalar bytes are excluded. An invalid state returns an empty view. A subsequent edit may overwrite the bytes.

## Prepare a serial callback test

Construct a synthetic event to exercise a handler from a host test. The example continues a two-byte prefix already present in the buffer. It also checks that a reply cannot both stop and ask for more output.

```rustv
use native;

export fn simulate(native.Buffer out) -> bool {
    if !native.copy(out,0,b"> ",0,2) { return false; }
    let input = native.SerialEvent(false,false,some(65),0);
    let some(byte) = input.data else { return false; };
    let w = native.write_byte(out,native.Writer(2,false),byte);
    if w.failed { return false; }
    let conflict = native.SerialReply(w,true,some(0));
    return is_none(native.serial_control(conflict)) &&
        native.equal(native.written(native.view(out),w),b"> A");
}
```

### `native.Writer`

Supply the number of initialized bytes and the failure flag. Use `native.writer` for new output. The constructor does not check that a prefix was initialized.

### `native.SerialEvent`

Supply the startup and continuation flags, optional byte and error bits. This constructor accepts synthetic combinations. Use `native.serial_event` to validate an incoming word.

### `native.SerialReply`

Supply the writer, continuation flag and optional exit status. Use `native.serial_control` to validate a constructed reply. Prefer the three named actions in a kernel.

## Plan a byte range on a block device

Ask for only the sectors covering a byte range. This example uses one incoming 512-byte sector at a time to assemble 1,030 bytes beginning at offset 509. Keep `out` between calls and supply LBAs 0 through 3 once each. The caller tracks completion.

```rustv
use native;

export fn gather(native.Buffer out, int sectors, int lba, native.View sector) -> int {
    let some(span) = native.block_range(sectors,512,509,1030) else { return 0; };
    let some(part) = native.block_part(span,lba) else { return 0; };
    if lba == 0 && part != native.BlockPart(509,0,3) { return 0; }
    if !native.block_copy(out,span,lba,sector) { return 0; }
    return part.length;
}
```

### `native.block_range`

Supply the number of blocks, sector size in bytes, absolute byte offset and byte length. The sector size must be a power of two from 512 through 65,536. For a nonempty range, read `count` consecutive sectors starting at `first`. An empty range has zero sectors and may start exactly at the end of the device. Division and remainders keep the check valid even if the disk byte size or end offset exceeds the integer range.

### `native.block_part`

Project one absolute logical block address (LBA) onto the requested range. The part starts at `input` in the sector and at `output` in the assembled result. An LBA outside the range returns `none()`.

### `native.block_copy`

Copy that part into a buffer sized for at least the full byte range. Supply exactly one whole sector. On invalid input the function returns `false` without changing the destination. Delivering sectors out of order works. A duplicate replaces the previous bytes for that LBA.

### `native.BlockPart`

Build a description of a copy from an input offset to an output offset with a byte length. Use `native.block_part` to derive checked offsets for a particular range.

## Check device registers

A register describes an offset, width, byte order and allowed directions.
Use a byte image for tests and captured state. A real bus driver must
perform a single hardware operation of the specified width and honor
the device's ordering rules. The image helpers use ordinary memory.

```rustv
use native;

export fn check_bank(native.Buffer image) -> int {
    let some(host) = native.device_register(4,2,false,true,true) else { return 1; };
    let some(device) = native.device_register(4,2,true,false,true) else { return 2; };
    let some(write) = native.register_access(host,0x8000,8,true,0x3210) else { return 3; };
    if write!=native.RegisterAccess(0x8004,2,true,true,0x3210) { return 4; }
    if !native.register_write(image,host,write.value) { return 5; }
    if native.register_read(native.view(image),device)!=some(0x3210) { return 6; }
    0
}
```

### `native.device_register`

Give the byte offset, width in bytes, read permission, write permission
and little-endian flag. Use widths 1, 2, 4 or 8 and an offset divisible
by that width. At least one direction must be enabled.

### `native.register_access`

Check one operation against a mapped base address and byte length.
Pass `true` and a value to write, or `false` and zero to read. The
result describes an operation. It does not touch the device. An unaligned
base, a wrapping window, an out-of-range field, a disallowed direction
or a value too large for the field returns `none()`.

### `native.RegisterAccess`

Describe the resolved address, width, byte order, direction and value.
Use `register_access` for checked offsets.

### `native.register_read`

Decode the field in an ordinary byte image at the configured offset.
Return `none()` on a short image or a write-only field.

### `native.register_write`

Store only the selected bytes in an ordinary image. A short image,
a read-only field or a value that would truncate leaves the image unchanged.

## Track device buffers

Direct memory access (DMA) lets a device read or write a buffer while
the CPU continues working. Keep a private control table and a separate
pool of mapped slots. Give a transfer's original token to the code
handling its completion. When a caller stops waiting, the device may
still write. Release a slot only after confirming that access has stopped.

The [bootable example](../../examples/os/device_buffers.rv) completes two
requests out of order. This shorter simulation needs a zeroed table of at
least 136 bytes, a separate 256-byte pool and four bytes of output.

```rustv
use native;

export fn packet(native.Buffer state, native.Buffer pool, native.Buffer out) -> int {
    let some(plan) = native.dma_plan(0x8000,2,128,64,4096,32) else { return 1; };
    if !native.dma_init(state,plan,1) { return 2; }
    let table = native.view(state);
    let some(key) = native.dma_receive(state,pool,1,32) else { return 3; };
    let some(request) = native.dma_request(table,key) else { return 4; };
    if request!=native.DmaRequest(1,1,0x8080,32,true) { return 5; }
    if !native.copy(pool,128,b"data",0,4) { return 6; }
    if !native.dma_finish(state,key,4) { return 7; }
    if native.dma_copy(table,native.view(pool),key,out)!=some(4) { return 8; }
    if !native.dma_release(state,pool,key) { return 9; }
    let some(send) = native.dma_send(state,pool,0,b"ack") else { return 10; };
    if !native.dma_abandon(state,send) || native.dma_release(state,pool,send) { return 11; }
    if !native.dma_finish(state,send,3) { return 12; }
    if native.dma_status(table,send)!=some(native.DmaStatus(true,true,0)) { return 13; }
    if !native.dma_release(state,pool,send) { return 14; }
    0
}
```

The caller owns the mapping and must supply the same storage throughout
the pool's lifetime. Keep the control table inaccessible to the device.
Serialize table operations. Your transport pins and maps memory, handles
cache synchronization and fences, and checks actual device completions.
Do not read, overwrite or unmap a slot during a transfer. The model does
not install an IOMMU mapping or prevent access through other aliases.

### `native.dma_plan`

Specify a device base address, slot count, slot size, alignment, boundary
and address width in bits. Use 1 to 65,536 slots of 1 to 4,294,967,295
bytes. Alignment must be a power of two and divide both the base and
slot size. Use boundary zero to disable the segment check. Otherwise use
a power of two and require the slot size to divide the boundary and base.
The last byte must fit the device's address width, from 1 to 64 bits.

Allocate `plan.state_bytes` bytes of private memory and `plan.bytes`
bytes of device storage. The calculation does not allocate either one.

### `native.dma_init`

Initialize a zeroed control table with a nonzero epoch. Choose a distinct
epoch for each pool whose tokens might meet. Restart a drained table
with a strictly larger epoch. A pending or unreleased transfer blocks
restart. Keep the table intact between operations.

### `native.dma_send`

Copy a nonempty, separate source into an idle slot for a device to read.
The source must fit one slot. The unused tail is cleared. Keep the returned
token until release. A short pool, overlapping windows, a busy slot or an
exhausted sequence returns `none()` before submission.

### `native.dma_receive`

Clear and reserve one idle slot for a device to write. The byte count
must be positive and fit the slot. Publish only the checked request
length, even when the slot has extra space.

### `native.dma_request`

Read the descriptor fields of an active request for submission. Publish
only once. An abandoned, completed or recycled request returns `none()`.
Retain the opaque token locally instead of reconstructing it from a
device's reply.

### `native.DmaRequest`

A detached description of a request with sequence, slot, device address,
byte length and device write permission.

### `native.dma_abandon`

Record a timeout on a pending operation. This blocks reading its eventual
contents. The slot remains busy until completion and explicit release.
A repeated timeout returns `false`.

### `native.dma_finish`

After synchronizing with the device, report the transferred byte count
using the original token. Zero is allowed. An excessive count, stale
token or repeated completion returns `false`. An abandoned transfer
finishes with no readable bytes. Never report a completion solely
because a timer expired.

### `native.dma_status`

Read abandonment, completion and the number of bytes reported for a
live token. A released or earlier-epoch token returns `none()`.

### `native.DmaStatus`

A snapshot of the two independent flags and a byte count. A completed
transfer can have zero bytes.

### `native.dma_copy`

Copy just the completed prefix of a successful receive to a separate
output buffer and return its length. A short or aliased destination,
an abandoned receive or a send returns `none()` and leaves output
unchanged. The token remains live so the caller can retry.

### `native.dma_release`

Clear the whole payload slot and retire the token. Release succeeds
only after completion. Reuse produces a new sequence. When the counter
reaches its maximum, drain the table before starting a new epoch.

## Keep files in RAM

Use a fixed workspace for temporary configuration, logs or generated
files. The [bootable example](../../examples/os/ram_files.rv) publishes a
new settings file while a reader still has the old one open. This smaller
routine needs a fresh workspace of 656 bytes and a separate output
buffer of at least five bytes. A successful run leaves `hello` in the
output. Discard the temporary workspace when the routine returns.

```rustv
use native;

export fn scratch(native.Buffer memory, native.Buffer out) -> int {
    let some(bytes) = native.ram_bytes(2,4,64) else { return 1; };
    if native.capacity(memory)<bytes || native.capacity(out)<5 ||
            native.overlaps(native.view(memory),native.view(out)) { return 2; }
    let state = native.region(memory,0,bytes);
    let tree = native.view(state);
    native.fill_u8(state,0,48,0);
    if !native.ram_init(state,2,4,64,1) { return 3; }
    let some(root) = native.ram_root(state) else { return 4; };
    let some(file) = native.ram_create(state,root,b"draft",false) else { return 5; };
    if !native.ram_write(state,file,0,b"hello!") || !native.ram_resize(state,file,5) { return 6; }
    if !native.ram_move(state,root,b"draft",root,b"ready") { return 7; }
    if !native.ram_replace(state,root,b"ready",root,b"note") { return 8; }
    let some(item) = native.ram_next(tree,root,0,out) else { return 9; };
    if item!=native.RamEntry(1,4,5,false,false) { return 10; }
    let some(reader) = native.ram_open(state,root,b"/note") else { return 11; };
    if !native.ram_close(state,file) || !native.ram_unlink(state,root,b"note") { return 12; }
    if native.ram_info(tree,reader)!=some(native.RamInfo(5,false,false)) { return 13; }
    if native.ram_read(tree,reader,0,out)!=some(5) { return 14; }
    if !native.ram_close(state,reader) || !native.ram_close(state,root) { return 15; }
    0
}
```

Keep the volume private to one owner. Serialize access and pass the
same region to every operation. A view reflects later edits. Supply
disjoint buffers for reads, writes, listing and new names. This is
temporary in-memory state. Never mount untrusted bytes as a file tree.

### `native.ram_bytes`

Plan space for 1 to 4,096 non-root nodes, 1 to 4,096 simultaneous
handles and 1 to 16,777,216 bytes per file. Directories use one node
each. Reserve 48 bytes plus 24 per handle, 128 per node including
the root, and a full file payload per non-root node. A total over
128 MiB returns `none()`. No operation needs a heap.

### `native.ram_init`

Give new storage a zeroed 48-byte header and choose a nonzero epoch.
Use distinct epochs for all volumes whose handles might meet. To reuse
a volume, close every handle and pass a larger epoch with the original
storage. This clears both old and new extents. A rejected reset leaves
the original contents intact. Never zero a live header to force a reset.

### `native.ram_root`

Open the permanent root directory. Each successful open consumes one
handle slot and a fresh ticket. If all slots are occupied, close one.
If tickets run out, drain the volume and start a new epoch.

### `native.ram_create`

Create and open a single child under a live directory. Set `directory`
for a new directory. Supply 1 to 88 UTF-8 bytes. Names are case-sensitive
and cannot be `.` or `..` or contain a slash, backslash, ASCII control
or DEL. Existing names, invalid input and full tables return `none()`
without reserving a slot.

### `native.ram_open`

Resolve a path from a live directory. A leading slash starts at the
root. A final slash requires a directory. Use `.` for the current
directory and `..` for the parent. Empty paths, repeated slashes and
attempts to climb above the root fail. The limits are 4,096 bytes and
64 components, counting dot components.

### `native.ram_info`

Read the latest size, directory flag and link status. A stale or
closed handle returns `none()`. A file may still be accessible to
existing handles after removal.

### `native.RamInfo`

A snapshot with byte length `size`, `directory` and `linked`. Directory
size is always zero. Call `native.ram_info` again after changes.

### `native.ram_next`

Visit immediate children in slot order. Start with cursor zero and
pass back each returned `next` until `done`. An 88-byte buffer fits any
name. A short buffer returns `none()` without touching the output.
Restart at zero after adding, removing or moving a name.

### `native.RamEntry`

Read the first `name_bytes` bytes of the output without a terminator.
The entry also reports `size`, `directory`, `next` and `done`. An end
entry carries no name and leaves the output untouched.

### `native.ram_read`

Copy at most the output capacity starting at a byte offset. Expect a
short count near EOF and `some(0)` at EOF. Offsets beyond EOF, directory
handles and overlapping storage return `none()`.

### `native.ram_write`

Write the complete input at a byte offset or return `false` without
modifying the file. A nonempty write beyond EOF fills the gap with
zeroes. An empty write within capacity leaves the length unchanged.

### `native.ram_resize`

Set file length within its capacity. Growth reads as zeroes. Shrinking
clears discarded bytes immediately. Directory sizes cannot change.

### `native.ram_move`

Rename one child, optionally changing its parent. Give source and
destination directory handles and single names. The destination must
be unused, except that moving an entry onto itself succeeds. A
directory cannot move inside itself. Open handles follow the move.

### `native.ram_replace`

Publish a prepared regular file under another name. With serialized
access, a rejected change preserves both names and their contents.
An existing destination must be a file. Its open readers keep the
previous contents until the last close. A missing destination also
works. The operation takes no additional handle or node.

### `native.ram_unlink`

Remove one name. A directory must be empty and closed. An open file
loses its name immediately. Its bytes remain available through its
handles until the last close. Another file can take the same name.

### `native.ram_close`

Release one open ticket. Copies of that handle become stale together.
Independent opens keep their own tickets. Closing the last handle to
an unlinked file clears the node and payload before reuse.

## Mount boot, FAT and RAM files

Give a [kernel](../kernels.md#mount-three-filesystems) one absolute
path space. The labels in `b"boot:disk:run"` select the CPIO archive,
the FAT image and a private RAM tree in that order. The same code can
read `/boot/mode`, `/disk/Settings/Room mode.txt` and `/run/mode`.
No mount operation reads a host path or writes to a disk.

Omit a volume with an empty field and pass `b""` for its image.
Keep at least one label. Each nonempty label must be distinct and use
1 to 63 UTF-8 bytes, with no colon. Label matching is case-sensitive.
The root lists configured mounts even if the supplied images are
unavailable. The first lookup on a mount checks its backing storage.

In the example only RAM is enabled. Start with fresh memory and a
separate output buffer. A zero return leaves `fern` in the first four
bytes of the output. Discard the workspace after the call.

```rustv
use native;

// A fresh 608-byte workspace and four bytes of output suffice.
export fn save_note(native.Buffer memory, native.Buffer out) -> int {
    let labels = b"::tmp";
    let some(size) = native.ram_bytes(2,2,64) else { return 1; };
    if native.capacity(memory)<size || native.capacity(out)<4 ||
            native.overlaps(native.view(memory),native.view(out)) { return 2; }
    let ram = native.region(memory,0,size);
    let tree = native.view(ram);
    let scratch = native.region(out,0,0);
    native.fill_u8(ram,0,48,0);
    if !native.ram_init(ram,2,2,64,1) { return 3; }
    if !native.equal(native.vfs_name(labels,3),b"tmp") ||
            native.vfs_path(labels,b"/tmp/note")!=some(native.VfsPath(3,5,5,1)) {
        return 4;
    }
    let some(file) = native.vfs_create(labels,ram,b"/tmp/new",false) else { return 5; };
    if !native.ram_write(ram,file,0,b"fern") || !native.ram_close(ram,file) ||
            !native.vfs_move(labels,ram,b"/tmp/new",b"/tmp/draft") ||
            !native.vfs_replace(labels,ram,b"/tmp/draft",b"/tmp/note") { return 6; }
    if native.vfs_info(labels,b"",b"",tree,b"/tmp/note",scratch)!=
            some(native.VfsInfo(3,4,false,true)) { return 7; }
    if native.vfs_next(labels,b"",b"",tree,b"/tmp",0,out,scratch)!=
            some(native.VfsEntry(3,1,4,4,false,false)) { return 8; }
    let some(reader) = native.vfs_edit(labels,ram,b"/tmp/note") else { return 9; };
    if native.vfs_read(labels,b"",b"",tree,b"/tmp/note",0,out,scratch)!=some(4) ||
            !native.vfs_remove(labels,ram,b"/tmp/note") ||
            !native.ram_close(ram,reader) { return 10; }
    0
}
```

### `native.VfsPath`

A checked path split. `volume` is 0 for the virtual root, 1 for the
archive, 2 for FAT and 3 for RAM. `offset` and `leaf` are byte positions
in the original path, marking the first relative component and the last
component. Both equal the path length at a root. `depth` counts components
below the mount.

### `native.VfsInfo`

The volume, file size, directory flag and whether this volume supports
writes. A directory reports zero size. A writable volume may still be full.

### `native.VfsEntry`

The volume of a child, next cursor, byte count of its name, size,
directory flag and end marker. Ignore the name buffer when `done` is true.

### `native.vfs_name`

Borrow the configured label for a volume number, without a slash. An
invalid table, a disabled slot or an unknown volume gives an empty view.

### `native.vfs_path`

Check the mount labels and an absolute path before accessing storage.
Use up to 4096 bytes in total and at most 64 components below a mount.
Each component must be valid UTF-8. Archive components use up to 255 bytes,
FAT up to 765 and RAM up to 88. Empty components, `.`, `..`, backslashes,
ASCII controls and DEL are invalid. Only `/` ends in a slash. The
underlying filesystem can impose additional restrictions. A successful
split does not imply that the file exists.

### `native.vfs_info`

Read metadata for an existing file, directory or root. Supply
`native.fat_name_bytes()` bytes of separate scratch space for FAT.
The other volumes accept empty scratch space. Keep the images unchanged
and serialize RAM operations across each call. A read-only lookup uses
no RAM file handles.

### `native.vfs_read`

Read up to the output capacity from a regular file starting at a byte
offset. Expect a short count near the end, zero at EOF and `none()`
past EOF or for a bad path. The output and scratch buffers must be
separate from each other, the path, labels and all images. The scratch
area can change on failure. FAT uses the same scratch size as
`vfs_info`. An archive lookup validates the entire archive first.

### `native.vfs_next`

Start at cursor zero. Pass back `next` with the same path and unmodified
directory until `done`. Read only the first `name_bytes` from the output.
A short name buffer fails without changing it. The same separation and
scratch rules as `vfs_read` apply. Mounts appear in slot order, archive
children in first appearance order, FAT entries in directory order and
RAM entries in node order. An implicit archive directory appears once.
Restart after editing the directory.

### `native.vfs_edit`

Open an existing RAM file or directory by absolute path. Use the returned
handle with [RAM operations](#keep-files-in-ram) and close it exactly once
with `native.ram_close`. Keep the labels and path outside the private
volume for every modifying operation.

### `native.vfs_create`

Create and open a RAM file or directory below an existing directory.
Choose `true` for a directory. A duplicate name, full handle table or
missing parent returns `none()`. Parent directories are never created
implicitly.

### `native.vfs_remove`

Unlink a RAM file or an empty, closed RAM directory. An already open
file remains accessible through its handles until the last close.

### `native.vfs_move`

Move a RAM file or directory within the same volume. A distinct target
must be unused. Moving a directory beneath itself fails.

### `native.vfs_replace`

Publish a prepared RAM file by moving it to a vacant path or replacing
a regular file in the same RAM tree. The old file stays available to
existing readers. Both paths are checked before any edit. A mount root,
a read-only volume, a directory or a cross-volume request fails without
changing either path. The operation requires one owner to serialize
access and provides no persistence across restart.

## Read a VirtIO block queue

The [x64 file reader](../kernels.md#read-a-virtio-disk) uses a returning callback. The kernel gets no raw pointers. A memory-backed transport can exercise the same split-ring format by providing physical addresses as integers. Read and write multibyte fields in little-endian order on every host. This example stages a read, simulates one device completion, validates it and asks to stop. Use the block transport's DMA fences and notifications on a real device.

```rustv
use native;

export fn simulate(native.Buffer pages) -> int {
    let some(q) = native.virtio_queue(8,2) else { return 1; };
    if q != native.VirtioQueue(128,4096,8192,8224,9248) { return 1; }
    if native.capacity(pages) < q.bytes || !native.virtio_init(pages,8) { return 2; }
    let some(open) = native.virtio_event(0,8,16,0,b"") else { return 3; };
    if open != native.VirtioDisk(true,16,8,0,0) { return 3; }
    let reply = native.virtio_read(7);
    if native.virtio_control(open,reply,pages,4096) != some(135) { return 4; }
    native.put_u8(pages,q.payload,77);
    native.put_u8(pages,q.header+16,0);
    native.put_uint(pages,q.used+4,0,4,true);
    native.put_uint(pages,q.used+8,513,4,true);
    native.put_uint(pages,q.used+2,1,2,true);
    let sector = native.virtio_complete(native.view(pages),4096,8,1,7,1);
    if native.length(sector)!=512 || native.u8(sector,0)!=77 { return 5; }
    let some(done) = native.virtio_event(1,8,16,7,sector) else { return 6; };
    let status = native.virtio_control(done,native.virtio_exit(0),pages,4096);
    if status != some(0) || native.virtio_submit(pages,4096,8,16,12,2) != some(2) { return 7; }
    return 0;
}
```

### `native.VirtioQueue`

Build a layout from the available ring, used ring, request header and payload byte offsets, followed by the total byte count. This constructor only records the offsets. Use `native.virtio_queue` to compute a checked layout for a real transfer.

### `native.VirtioDisk`

Describe a callback with the opening flag, disk capacity in sectors, queue length, last requested sector and fault code. Use `native.virtio_event` to check transport data before handling it. An opening report may carry a discovery error, so check `fault` before reading.

### `native.virtio_queue`

Supply a power of two from 4 through 32,768 and a transfer count from 1 through 8,388,607 sectors. Return byte offsets and total capacity for a little-endian split ring with 4 KiB alignment, the request header, status and 512-byte sectors. The PCI loader supports up to 1,024 entries and one sector at a time.

### `native.virtio_init`

Clear a stopped queue through its first data sector. Set the no-interrupt hint for polling. Invalid geometry or a short buffer leaves the destination unchanged.

### `native.virtio_submit`

Pass the queue storage, nonzero 4 KiB-aligned physical base, entry count, disk capacity in sectors, first LBA and sector count. Stage one three-descriptor read. An outstanding request, invalid range, address overflow or short buffer returns `none()`. Save the returned 16-bit cursor outside the ring. Zero is valid after wraparound. Stage in private memory. Release descriptors and the available slot before publishing the updated index to a device. Notify the queue according to the transport.

### `native.virtio_complete`

After observing the expected used index and acquiring the completion, pass a stable snapshot, physical base, entry count, saved cursor, LBA and sector count. Return exactly the sector bytes or an empty window on failure. The driver requires the written length to cover the payload and one status byte exactly. It rejects stale or damaged chains. Consume each completion once and finish using the view before staging another request.

### `native.virtio_event`

Decode a report, queue size, disk capacity, LBA and verified data window. Report 0 opens a disk. Report 1 is a completed request. Reports 2, 3 and 4 indicate absence, unsupported configuration and timeout respectively. Invalid reports return `none()`. On a missing or malformed completion, provide an empty window and inspect the event's `fault`.

### `native.virtio_read`

Ask the transport for one absolute 512-byte sector. Validation occurs in `native.virtio_control`.

### `native.virtio_exit`

Request an exit status from 0 through 127. This is also the way to stop after a fault.

### `native.virtio_control`

Pass the event, reply, CPU-owned queue copy and device-visible physical base. Return an exit status, 128 plus the requested LBA, or `none()` for an invalid reply. Reads after a fault are rejected.

## Inspect an ATA device

IDENTIFY DEVICE returns 256 little-endian words. ATA stores each pair of characters in the opposite byte order. Extract text into separate storage and consume the returned prefix.

```rustv
use native;

export fn identify(native.View page, native.Buffer out) -> int {
    let some(info) = native.ata_identify(page) else { return 0; };
    if native.capacity(out) < 68 { return 0; }
    let some(a) = native.ata_model(page,native.region(out,0,40)) else { return 0; };
    let some(b) = native.ata_serial(page,native.region(out,a,20)) else { return 0; };
    let some(c) = native.ata_revision(page,native.region(out,a+b,8)) else { return 0; };
    if info.logical == 512 { return a+b+c; }
    return 0;
}
```

### `native.ata_identify`

Decode an exact 512-byte IDENTIFY DEVICE response. Require an ATA device, a complete response, LBA support and a nonzero sector count in range. Prefer the extended count when word 83 is valid and advertises LBA48. Interpret the logical and physical sector sizes in words 106 and 117–118. Verify the sum of all bytes when word 255 contains the `0xa5` signature. This parser can describe larger logical sectors than the [boot adapter](../kernels.md#read-a-second-disk) can transfer.

### `native.ata_model`

Copy up to 40 model bytes. All three text readers strip trailing spaces and zeros, reject remaining bytes outside printable ASCII and return the byte count without adding a terminator. Use a separate destination. A short page, invalid text or insufficient capacity returns `none()` before writing. Call `native.ata_identify` separately to validate the device fields.

### `native.ata_serial`

Copy the serial number from words 10 through 19, up to 20 bytes.

### `native.ata_revision`

Copy the firmware revision from words 23 through 26, up to eight bytes.

## Handle an ATA transfer

The [source adapter](../kernels.md#read-a-second-disk) supplies a typed event and a single borrowed sector. A simulator can drive the same protocol using two adjacent 512-byte buffers. This example requests sector zero after a successful identification and then checks its boot signature.

```rustv
use native;

export fn transfer(native.View pair, int task, int report) -> int {
    let some(e) = native.ata_event(pair,task,report) else { return 121; };
    let page = native.ata_data(pair,e);
    let mut reply = native.ata_exit(1);
    if e.fault == 0 {
        if task == native.ata_start() { reply = native.ata_read(0); }
        else if e.lba == 0 && native.u16(page,510) == 0xaa55 { reply = native.ata_exit(0); }
    }
    let some(next) = native.ata_control(e,reply) else { return 121; };
    return next;
}
```

### `native.ata_start`

Return the initial identification command `0xeca0`. The EFI adapter issues it once before calling the kernel.

### `native.ata_event`

Decode the task word and report against a 1,024-byte view. Keep the identification response in the first half across all reads. The second half holds the latest sector. Report zero indicates success. On a transport fault, the low byte is 1 for no device, 2 for a polling timeout or 3 for a device error. The next two bytes carry the observed status and error. A successful identification with unusable geometry or an invalid page produces fault 4. Reserved report bits, a wrong buffer size or inconsistent commands fail decoding.

### `native.ata_data`

Borrow the identification page on opening or the data page after a read. Return an empty view on any fault or a wrong buffer length. Pass the pair from the same event.

### `native.ata_read`

Ask for one sector at a zero-based absolute LBA. Validation happens when the adapter processes the reply. A failed event can only be followed by an exit.

### `native.ata_exit`

Request a stop with status 0 through 127. In emulator mode the debug exit device receives this status.

### `native.ata_control`

Encode a validated reply for the adapter. A read must fit the identified capacity. Bits 0 through 7 hold the drive/head register, bits 8 through 15 select READ SECTORS (`0x20`) or READ SECTORS EXT (`0x24`), and bits 16 through 63 hold the LBA. A stop is the status alone. An invalid action returns `none()`. The generated source wrapper stops with 121 in this case.

## Check borrowed byte streams

Feed chunks in order. The state is the previous published sum, so there is no separate finalization step.

```rustv
use native;

export fn verify(native.View first, native.View rest, int crc, int adler) -> bool {
    return native.crc32_append(native.crc32(first),rest) == crc &&
        native.adler32_append(native.adler32(first),rest) == adler;
}
```

### `native.crc32`

Compute the IEEE CRC-32 used by gzip. The empty view has value zero.

### `native.crc32_append`

Continue from the low 32 bits of the previous CRC. Start with zero.

### `native.adler32`

Compute Adler-32 over a complete view. The empty view has value one.

### `native.adler32_append`

Continue from the previous Adler-32 value. Start with one.

## Inspect primary MBR slots

Provide sector zero and the total logical sector count. Use one-based slot numbers, including any gaps. The sector may contain 512, 1,024, 2,048 or 4,096 bytes.

```rustv
use native;

export fn active_start(native.View sector, int total) -> int {
    let some(table) = native.mbr_table(sector,total) else { return 0; };
    if table.protective { return 0; }
    for slot in 1..5 {
        if let some(e) = native.mbr_entry(sector,total,slot) {
            if e.active { return e.start; }
        }
    }
    return 0;
}
```

### `native.mbr_table`

Check the signature and all four primary slots. Require a valid status and a nonempty, in-bounds, nonoverlapping extent for each occupied slot. A single inactive `0xee` slot spanning the disk from sector one, with its length saturated at `0xffffffff`, sets `protective`. Inspect the GPT separately. The reader does not follow extended partition chains.

### `native.mbr_entry`

Return an occupied slot after checking the full sector. Invalid metadata, an empty slot or a slot number outside 1 through 4 returns `none()`.

## Read GPT sectors on demand

The [partition map](../kernels.md#find-partitions-on-a-disk) reads both copies of a GUID Partition Table (GPT). The caller owns a contiguous work buffer. Supply one whole sector at a time from separate storage. Read `fault` first. If it is zero, `done` indicates completion and an unfinished step gives the next absolute LBA. For example, a host can supply those sectors from a test image.

```rustv
use native;

export fn inspect(native.View file, native.Buffer work) -> int {
    let some(minimum) = native.gpt_storage(512,128,128) else { return 0; };
    if native.capacity(work) < minimum || native.length(file)%512 != 0 { return 0; }
    let mut step = native.gpt_begin(work,512,native.length(file)/512);
    while step.fault == 0 && !step.done {
        let sector = native.slice(file,step.lba*512,512);
        step = native.gpt_feed(work,step.lba,sector);
    }
    let state = native.view(work);
    if step.fault != 0 || !native.gpt_next(state).done { return 0; }
    let some(disk) = native.gpt_disk(state) else { return 0; };
    return disk.count;
}
```

### `native.gpt_storage`

Estimate storage for two intact copies with the same dimensions. Supply the sector size, slot count and bytes per slot. The result is the size of two headers, both unpadded arrays, two bytes per slot for a sorting index and 32 bytes of state. A disk with 512-byte sectors and 128 slots of 128 bytes uses 34,080 bytes. Supported arrays hold up to 4,096 slots of 128, 256, 512, 1,024, 2,048 or 4,096 bytes, up to 4 MiB per copy.

### `native.gpt_begin`

Start with the sector size and total sector count. The first step requests LBA zero. A successful start invalidates any previous result in this buffer. Only 32 bytes plus room for both headers are required initially. Keep the state private to the reader and unchanged between calls.

### `native.gpt_next`

Inspect the current request, final state or fault from a read-only view. Useful when resuming after a callback or expanding a buffer. Faults have the following meanings.

| Code | Meaning |
| --- | --- |
| 1 | Unsupported sector size or disk too small for GPT. |
| 2 | Insufficient storage. The step gives the required byte count in `needed`. |
| 3 | Invalid state, unexpected sector, wrong length or input after completion. |
| 4 | Neither copy is usable. |
| 5 | Both copies are valid but disagree. |

If `gpt_begin` reports fault 2, grow the buffer and start again. If `gpt_feed` reports fault 2 after the headers, preserve the existing prefix in a larger buffer and call `gpt_next` to resume. A wrong LBA or length leaves the original request pending.

### `native.gpt_feed`

Accept the requested sector and advance the state. Read sector zero, the two GPT headers and the entry arrays for valid headers. Padding outside the declared arrays is ignored. The reader verifies both CRCs per copy, disk and partition identifiers, extents, overlaps and UTF-16 names. A valid copy suffices. Conflicting valid copies fail. A missing protective MBR is reported separately. See [UEFI chapter 5](https://uefi.org/specs/UEFI/2.10/05_GUID_Partition_Table_Format.html) for the disk format.

### `native.gpt_disk`

Return the geometry and copy status from a completed reader. Keep the state unchanged while using the result, its entries and their borrowed views. For a complete hosted image see [disk.parse](disk.md#build-and-inspect-a-small-disk).

## Use a GPT partition

Read the occupied one-based slots from a completed [GPT scan](#read-gpt-sectors-on-demand). Resolve partition-relative addresses before issuing another disk request.

```rustv
use native;

export fn find_system(native.View state, native.Buffer name) -> int {
    let some(disk) = native.gpt_disk(state) else { return 0; };
    let id = native.gpt_disk_id(state,disk);
    if native.length(id) != 16 { return 0; }
    for i in 0..disk.slots {
        let some(entry) = native.gpt_entry(state,disk,i+1) else { continue; };
        if !entry.system { continue; }
        let kind = native.gpt_type(state,entry);
        let unique = native.gpt_id(state,entry);
        if native.length(kind) != 16 || native.length(unique) != 16 { return 0; }
        let some(n) = native.gpt_name(state,entry,name) else { return 0; };
        let some(first) = native.gpt_lba(entry,0) else { return 0; };
        return first;
    }
    return 0;
}
```

### `native.gpt_entry`

Look up a slot from 1 through `disk.slots`. Gaps return `none()`, so scan all slots or stop after visiting `disk.count` used entries. Use the disk record and original state from the same scan.

### `native.gpt_lba`

Translate a zero-based partition-relative sector into an absolute LBA. Reject the first sector past the partition and any larger index.

### `native.gpt_name`

Write the UTF-8 name into a separate buffer and return its byte length, without a terminator. The maximum is 108 bytes. Insufficient space or malformed UTF-16 returns `none()` before writing. A blank name has length zero. Filter control codes before displaying names on a terminal.

### `native.gpt_disk_id`

Borrow the 16 disk identifier bytes in on-disk order. The first three GUID fields use little-endian byte order.

### `native.gpt_type`

Borrow the 16 partition type bytes in on-disk order. `entry.system` identifies the EFI system partition type.

### `native.gpt_id`

Borrow the 16 unique partition identifier bytes in on-disk order. Keep the state alive and unchanged for the lifetime of the view.

## Stream a FAT file from disk

Use [the file viewer](../kernels.md#open-a-file-on-a-second-disk) as a template for a kernel. The same interface works with a whole image. This example reads up to EOF, checks each chunk's position and reports the CRC-32 with bit 32 set on success. Smaller values are error codes. Keep the volume stable for the entire request. Keep the work buffer separate from input sectors.

```rustv
use native;

export fn verify(native.View image, native.Buffer work) -> int {
    let name = b"Notes/Field log.txt";
    let some(n) = native.fat_stream_bytes(512,native.length(name)) else { return 1; };
    if native.capacity(work) < n || native.length(image)%512 != 0 { return 2; }
    let mut step = native.fat_stream_begin(work,0,native.length(image)/512,512,name,0,~0);
    let mut size = 0;
    let mut crc = 0;
    while step.fault == 0 && !step.done {
        let block = native.slice(image,step.lba*512,512);
        step = native.fat_stream_feed(work,step.lba,block);
        if step.fault != 0 { return step.fault; }
        if step.length != 0 {
            if step.output != size { return 3; }
            crc = native.crc32_append(crc,native.fat_stream_chunk(block,step));
            size += step.length;
        }
    }
    let state = native.view(work);
    if !native.fat_stream_next(state).done { return step.fault; }
    let some(file) = native.fat_stream_file(state) else { return 3; };
    if size != file.size { return 3; }
    return (1 << 32) | crc;
}
```

### `native.fat_stream_bytes`

Return the required capacity for the logical sector size and UTF-8 path length. It is 2,496 bytes plus one sector plus the path. Supported sector sizes are 512, 1,024, 2,048 and 4,096. The path takes 1 to 16,384 bytes. The device supplies the input sector separately.

### `native.fat_stream_begin`

Start a read with caller storage, first LBA, sector count, sector size, path, byte offset and byte count. Use `~0` for the count to read through EOF. A zero-length read still checks the allocation chain. The first request is for the volume boot sector. On success the storage owns a copy of the path and any previous reader in it is invalidated.

Paths are relative to the root with one optional leading slash. Use at most 64 components of up to 255 UTF-16 units each. Short aliases use CP437 and long names use UTF-16. Matching folds ASCII letters only. Empty components, `.`, `..` and trailing separators fail. To enumerate a directory use [the listing reader](#list-a-fat-directory-from-disk).

### `native.fat_stream_next`

Read the outstanding sector request, pending directory entry, terminal fault or completion from an unchanged buffer. This operation never replays a payload. The caller can move the entire work buffer between callbacks. Check `fault` before using any other field.

| Code | Meaning |
| --- | --- |
| 1 | Invalid extent, sector size, path or argument outside the file size field's range. |
| 2 | Insufficient workspace. |
| 3 | Invalid reader state, unexpected LBA, wrong length, input after completion or incorrect advance. |
| 4 | Invalid geometry, reserved entries or mismatched allocation table pages. |
| 5 | Malformed directory record, cycle, invalid link, incorrect chain size or directory over 2 MiB. |
| 6 | Missing or ambiguous name, or a file where a directory was expected or vice versa. |
| 7 | Byte range extends outside this file. |

### `native.fat_stream_feed`

Supply exactly the requested LBA and one whole logical sector. A wrong LBA or length leaves the request available for retry. Other failures during the read terminate the request. Cancel by discarding the reader on a device error. Never supply a fabricated sector.

The reader checks allocation links through the end of the selected file before requesting payload. It compares the used bytes of each visited FAT sector with the enabled mirrors and respects the active FAT32 table. The single-sector cache may require another read during delivery. This is a local chain check. For volume-wide ownership checks use [fat.check](fat.md).

### `native.fat_stream_chunk`

When a successful feed reports a nonzero `length`, borrow the indicated bytes from **that same input sector**. Consume them before replacing it. The `output` position starts at zero within the requested range. A feed can deliver bytes and request another sector or signal completion at the same time. Consume the chunk before acting on `done` or `lba`. Passing a buffer of the wrong length gives an empty view.

### `native.fat_stream_file`

Return file metadata and the selected byte range once the entire read succeeds. An empty file has size and starting cluster zero. On failure or while reading, this returns `none()`.

## List a FAT directory from disk

Read one entry at a time, even if the directory is larger than memory. The [disk browser](../kernels.md#browse-a-disk-over-serial) uses this loop with asynchronous disk reads and a serial output buffer. Here a complete image supplies each sector. The result counts files whose short names differ from their displayed names, or gives `~0` on failure.

```rustv
use native;

export fn named_files(native.View image, native.Buffer work) -> int {
    let some(size) = native.fat_list_bytes(512,0) else { return ~0; };
    if native.capacity(work) < size || native.length(image)%512 != 0 { return ~0; }
    let state = native.view(work);
    let mut step = native.fat_list_begin(work,0,native.length(image)/512,512,b"/");
    let mut count = 0;
    while step.fault == 0 && !step.done {
        if step.entry {
            let some(item) = native.fat_list_item(state) else { return ~0; };
            let name = native.fat_list_name(state);
            let alias = native.fat_list_alias(state);
            if !item.directory && !native.equal(name,alias) { count += 1; }
            step = native.fat_list_advance(work);
        } else {
            let sector = native.slice(image,step.lba*512,512);
            step = native.fat_stream_feed(work,step.lba,sector);
        }
    }
    if step.fault != 0 { return ~0; }
    count
}
```

### `native.fat_list_bytes`

Return the required workspace size given a logical sector size and a UTF-8 path length. Add two sectors and at least one path byte to 2,496 bytes. A root listing on a disk with 512-byte sectors uses 3,521 bytes plus a separate input sector.

### `native.fat_list_begin`

Begin a listing in the given storage, supplying the first LBA, sector count, logical sector size and path. An empty path or `/` names the root. Other paths follow the [file reader rules](#stream-a-fat-file-from-disk). Keep the disk stable and the input sector separate from the workspace. The reader validates the directory allocation chain before showing names. It checks individual records as it reaches them, so a late error can follow valid entries. Opening a file checks its own allocation.

### `native.fat_list_item`

Read the pending [entry](../api-types.md#nativefatitem) when `entry` is true. The zero-based index counts regular files and directories in disk order. Volume labels, deleted entries, `.` and `..` are skipped. Returns `none()` when there is no pending entry.

### `native.fat_list_name`

Borrow the displayed UTF-8 name from the workspace until the next advance. Corrupt long names fall back to the short alias. An empty view means there is no entry.

### `native.fat_list_alias`

Borrow the short alias decoded from CP437 as UTF-8. This has the same lifetime as the displayed name. An empty view means there is no entry.

### `native.fat_list_advance`

Consume one entry. Check `fault`, `done` and `entry` in that order. Only a step with all three clear requests a sector at `lba`. Several names can come from a single sector. After a pause, recover the current step with `native.fat_stream_next`. Advancing without a pending name or feeding a sector while a name is pending returns fault 3 and leaves the valid request in place.

## Parse commands and format terminal output

The [disk browser](../kernels.md#browse-a-disk-over-serial) uses a borrowed command line and keeps names with spaces intact. This example accepts a decimal slot number and prints a filename. The output uses lowercase hexadecimal for nonprinting bytes.

```rustv
use native;

export fn describe(native.View message, native.Buffer out) -> int {
    let first = native.command_word(message);
    let some(slot) = native.parse_number(first,10) else { return 0; };
    let name = native.command_args(message);
    let mut w = native.write_number(out,native.writer(),slot,10,1);
    w = native.write_bytes(out,w,b"   ");
    w = native.write_escaped(out,w,name,false);
    return native.length(native.written(native.view(out),w));
}

export fn repaint(native.View editor, native.Buffer out) -> int {
    let w = native.line_redraw(out,native.writer(),b"disk> ",editor);
    return native.length(native.written(native.view(out),w));
}
```

### `native.command_word`

Borrow the first word after any leading spaces or tabs. The next space, tab or end of input ends the word. Empty or all-blank input gives an empty view. There is no quoting or escape syntax.

### `native.command_args`

Skip the first word and any following spaces and tabs. Return a view of the remaining bytes, including spaces inside or at the end of an argument. Repeat on this view to consume another word.

### `native.parse_number`

Read one or more ASCII digits in a base from 2 to 36. Accept uppercase or lowercase letters and leading zeroes. Reject signs, separators, whitespace, unsupported bases and values above the unsigned 64-bit limit. Use [native.write_number](#format-into-a-fixed-buffer) for the reverse operation.

### `native.write_escaped`

Append printable ASCII unchanged. Render other bytes as `\xhh`. If `lines` is true, translate each LF to CR followed by LF instead. This keeps disk data from sending terminal control sequences. A literal backslash passes through, so the display format is not reversible. Use separate input and output buffers. Insufficient capacity sets the writer's failure flag and leaves output untouched.

### `native.line_redraw`

Append the ANSI clear-line sequence, a trusted prompt and the full [editor text](#edit-a-line-of-input). When necessary, return to column zero and repeat the prompt and prefix to place the cursor. The prompt and line should fit one terminal row. Invalid, rejected or complete editor states and insufficient output space fail without appending bytes. Keep the editor and prompt separate from the output.

## Handle serial input and disk reads together

Use `rustv-os --serial --ata` for the [combined entry](../kernels.md#browse-a-disk-over-serial). The first callback reports identification of the disk or a device fault. Serial output drains before the requested action starts. A reply can wait for input, ask for a continuation, request one sector or exit. Only one action is pending at a time.

The following example is a low-level adapter test. It requests sector zero on opening, reports its CRC-32 and waits for an input byte to stop. A source kernel receives the decoded event and the borrowed data directly.

```rustv
use native;

export fn transfer(native.View pair, int task, int report,
    native.Buffer out, native.Buffer slot) -> int {
    let some(event) = native.io_event(pair,task,report) else { return (121+2) << 16; };
    let mut w = native.writer();
    let mut next = native.io_serial(native.serial_exit(w,0));
    if let some(disk) = event.disk {
        if disk.fault != 0 {
            next = native.io_serial(native.serial_exit(w,1));
        } else if disk.opened {
            next = native.io_read(w,0);
        } else {
            let data = native.io_data(pair,event);
            w = native.write_number(out,w,native.crc32(data),16,8);
            next = native.io_serial(native.serial_wait(w));
        }
    }
    let some(control) = native.io_control(slot,event,next) else { return (121+2) << 16; };
    return control;
}
```

### `native.io_event`

Decode the 1,024-byte sector pair, task and report words. A nonzero task uses the [ATA event format](#handle-an-ata-transfer). A zero task carries a [serial signal](#handle-a-serial-event) in the report. Only the disk event can mark the initial call. Exactly one of `serial` and `disk` is present. A successful identification supplies `drive` for later serial commands. An absent disk still permits serial I/O.

### `native.io_data`

Borrow the 512-byte identification or data sector for a successful disk callback. Serial events and disk errors provide an empty view. Copy any needed bytes before returning from the callback.

### `native.io_serial`

Use a `native.SerialReply` to transmit a message and wait for a byte, request another callback for more output or stop. The same limits apply as in [serial-only mode](#handle-a-serial-event).

### `native.io_read`

Transmit the writer's bytes, then request one absolute LBA. The next callback reports the transfer. Only 512-byte logical sectors are supported. A read requires a valid drive and an in-range sector. After a disk fault, first return a serial reply. A later serial command can start another read if the drive is still usable.

### `native.io_control`

Validate an untimed reply using the current event and a separate writable eight-byte command slot. An attached deadline requires `native.poll_control`. Serial actions return the serial control word. A read stores the encoded task in the slot and returns the output size plus `130 << 16`. No invalid request changes the slot. The source adapter stops with status 121 for a malformed event, invalid action, failed writer or out-of-range read. It sends none of the rejected output.

## Wait for a device or a deadline

Combine `rustv-os --timer` with `--serial`, `--ata` or both. An I/O callback can arrive before its deadline or report that the deadline also passed. Check `tick.ready` even when input is available. This [source kernel](../kernels.md#combine-input-with-a-deadline) returns if no key arrives within five seconds.

```rustv
use native;

fn kernel(native.Buffer video, native.View boot, native.Buffer work, native.Tick tick,
    native.IoEvent event, native.View data, native.Buffer out) -> native.IoReply {
    let w = native.writer();
    if tick.first {
        let prompt = native.write_bytes(out,w,b"Press a key\r\n");
        return native.io_until(native.io_wait(prompt),5000000000);
    }
    if tick.ready { return native.io_exit(native.write_bytes(out,w,b"Timeout\r\n"),1); }
    if let some(input) = event.serial {
        if input.data != none() { return native.io_exit(w,0); }
    }
    native.io_until(native.io_wait(w),tick.deadline)
}

// Supply a FADT, a 1,024-byte sector pair, 72 scratch bytes and 13 output bytes.
export fn check_prompt(native.View table, native.View pair, native.Buffer scratch,
    native.Buffer out) -> bool {
    let tail = native.region(scratch,0,72);
    let state = native.region(tail,8,64);
    if native.timer_open(state,table) == none() { return false; }
    let some(tick) = native.timer_sample(state,0) else { return false; };
    let some(start) = native.poll_event(pair,0,0,true,false) else { return false; };
    let empty = native.region(scratch,0,0);
    let reply = kernel(empty,b"",empty,tick,start,b"",out);
    let some(control) = native.poll_control(tail,tick,start,reply,true) else { return false; };
    (control & 65535) == 13 && native.equal(native.slice(native.view(out),0,13),b"Press a key\r\n")
}
```

### `native.io_wait`

Drain the writer's output and wait. The combined console and disk callback can also use this shorter spelling of `native.io_serial(native.serial_wait(w))`. Supply an empty writer when the console is disabled.

### `native.io_exit`

Drain the output and stop with status 0 to 127. A failed writer or invalid status rejects the entire response before output.

### `native.io_until`

Attach an absolute nanosecond deadline to a wait, output continuation or disk read. A new deadline replaces an earlier one. Replies without one cancel the previous deadline. Return the previous `tick.deadline` to retain it. A deadline on an exit or on an untimed callback is invalid. The adapter checks elapsed time after every transfer. It cannot interrupt a transfer in progress.

## Test the timed device adapter

A host test can exercise a device deadline without port access. Supply separate spans for a valid FADT, a 1,024-byte sector pair and at least 72 writable bytes. This example requests an observation after one millisecond, then accepts an early byte and shuts down.

```rustv
use native;

export fn early_byte(native.View table, native.View pair, native.Buffer packet) -> bool {
    let tail = native.region(packet,0,72);
    let state = native.region(tail,8,64);
    if native.timer_open(state,table) == none() { return false; }
    let some(t) = native.timer_sample(state,5) else { return false; };
    let some(start) = native.poll_event(pair,0,0,true,false) else { return false; };
    let reply = native.io_until(native.io_wait(native.writer()),1000000);
    if native.poll_control(tail,t,start,reply,true) != some(3580 << 32) { return false; }
    let some(next) = native.timer_sample(state,6) else { return false; };
    let some(rx) = native.poll_event(pair,0,256+65,true,false) else { return false; };
    let stop = native.io_exit(native.writer(),0);
    !next.ready && native.poll_control(tail,next,rx,stop,true) == some(1 << 32)
}
```

### `native.poll_event`

Decode a timed [device entry](uefi.md#link-a-timed-device-entry). Pass a 1,024-byte sector pair, task, report and the same serial and ATA flags used at link time. A task of zero and report of two indicate a clock observation. Both event fields are empty and the drive remains available after successful identification. Other zero tasks require serial input. Nonzero tasks require ATA. The source adapter hides clock observations that precede the requested deadline.

### `native.poll_control`

Pass the 72-byte writable tail of the adapter packet, the current tick, decoded device event, reply and serial flag. The first eight bytes are the command slot. The remaining 64 hold the clock state. The result packs a poll distance of 1 to 1,789,772 ticks above the existing [I/O control word](#handle-serial-input-and-disk-reads-together). The distance is unused on exit. A rejected action or stale tick returns `none` without issuing a new command. The adapter calls this helper on behalf of source kernels.

## Read the PC keyboard

Build the [keyboard entry](../kernels.md#read-a-pc-keyboard) with `rustv-os --keyboard`. The generated adapter validates the firmware and turns a report into an `IoEvent`. In your callback, pass the event to `native.read_key` with the decoder's buffer.

For a test or a custom adapter, supply a captured FADT, a 1,024-byte device buffer and a decoder initialized with [native.keyboard_init](#decode-a-pc-keyboard). This example feeds one byte with no controller errors.

```rustv
use native;

export fn replay_key(native.View table, native.View pair, native.Buffer keys, int scan) -> bool {
    if scan > 255 || !native.keyboard_present(table) { return false; }
    let some(input) = native.poll_keyboard(pair,0,65536+scan,false,false) else { return false; };
    if input.keyboard != some(native.KeySample(scan,false,false)) { return false; }
    let some(key) = native.read_key(keys,input) else { return false; };
    key.pressed
}
```

### `native.keyboard_present`

Check the signature, declared size and checksum of the FADT. Require revision 3 or later, the 8042 flag in the IA-PC boot architecture field and a clear hardware-reduced bit. Firmware advertises the controller. This check cannot determine whether a keyboard is plugged in or which scan set it sends.

### `native.KeySample`

Describe a byte with the timeout and parity flags read before consuming it. Use `data` in the range 0 through 255.

### `native.poll_keyboard`

Decode a task and report like [native.poll_event](#test-the-timed-device-adapter), with support for keyboard input. Both serial and disk may be disabled. At task zero, bit 16 marks a scan, bits 14 and 15 report timeout and parity, and the low eight bits hold the data. Other bits must be clear. A nonzero task still describes a disk operation. The optional drive survives across input events.

### `native.read_key`

Advance the [keyboard decoder](#decode-a-pc-keyboard) by one event. Leave the state untouched for an unrelated wake. On a timeout or parity error, discard the byte, release held keys and clear any pending prefix. Return `none()` on an error, an incomplete sequence or an event without a key.

## Read a PC mouse

Build with [rustv-os --mouse](../kernels.md#read-a-pc-mouse) to receive mouse, keyboard and timer events. Reserve [the decoder's workspace](#decode-a-pc-mouse) once. Reuse it between calls. The first device byte selects the packet layout.

This example replays a standard three-byte packet through the adapter. Pass a 1,024-byte device buffer and 32 bytes of cursor storage. After a press and a small movement it returns true.

```rustv
use native;

export fn replay_pointer(native.View pair, native.Buffer cursor) -> bool {
    if !native.mouse_init(cursor,0,640,400) { return false; }
    for byte in array[9,6,2] {
        let some(event) = native.poll_mouse(pair,0,0x20000|byte,false,false)
            else { return false; };
        if event.mouse != some(native.MouseSample(0,byte,false,false)) { return false; }
        if let some(step) = native.read_mouse(cursor,event) {
            return step.pressed == 1 && step.after == native.Pointer(326,198,1);
        }
    }
    false
}
```

### `native.MouseSample`

Represent one byte with the negotiated device ID, byte value and controller timeout and parity flags. IDs 0, 3 and 4 select the standard, wheel and five-button packet formats.

### `native.poll_mouse`

Decode the same events as [native.poll_keyboard](#read-the-pc-keyboard) plus second-port reports. At task zero, bit 17 marks a mouse byte, bits 14 and 15 report timeout and parity, bits 8 through 10 carry the ID and the low eight bits hold the byte. Other bits must be zero. Return `none()` for an invalid report, device ID or buffer length. Nonzero tasks retain disk semantics.

### `native.read_mouse`

Pass each `IoEvent` to this function with a buffer initialized by `native.mouse_init`. Ignore unrelated events. Return `none()` on an incomplete packet. The first byte can select a new ID without moving the cursor. A format change during a partial packet or drag cancels the gesture and discards that byte. Timeout and parity errors also return [a cancellation](#decode-a-pc-mouse).
