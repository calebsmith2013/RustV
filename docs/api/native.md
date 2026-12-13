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

## Copy a bounded window

Pass a source with at least eight bytes and a destination with room for four. Copy the second group of four bytes into the start of the destination. An invalid window is empty, so check the lengths before using it.

```rustv
use native;

export fn copy_field(native.View input, native.Buffer output) -> bool {
    let field = native.slice(input, 4, 4);
    let start = native.region(output, 0, 4);
    if native.length(field) != 4 || native.capacity(start) != 4 { return false; }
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
