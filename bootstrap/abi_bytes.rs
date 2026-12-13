// SPDX-License-Identifier: GPL-3.0-only
// Shared by C-backed views and borrowed slices. Compare only the specified
// bytes. There is no implicit terminator and no locale or Unicode folding.
#[inline]
fn same_bytes<const IGNORE_CASE: bool>(left: View, right: View) -> bool {
    let size = rv_length(left);
    if rv_length(right) != size {
        return false;
    }
    for i in 0..size {
        let a = rv_u8(left, i) as u8;
        let b = rv_u8(right, i) as u8;
        if a != b && (!IGNORE_CASE || !a.eq_ignore_ascii_case(&b)) {
            return false;
        }
    }
    true
}

#[inline]
pub fn rv_equal_ascii_case(left: View, right: View) -> bool {
    same_bytes::<true>(left, right)
}

#[inline]
pub fn rv_equal(left: View, right: View) -> bool {
    same_bytes::<false>(left, right)
}

// A view can contain arbitrary bytes, including writable cells. Read at most
// four bytes and validate the scalar without creating an aliased &str.
#[inline]
fn utf8_scalar(input: View, offset: u64) -> Option<char> {
    let size = rv_length(input);
    if offset >= size {
        return None;
    }
    let first = rv_u8(input, offset) as u8;
    let (len, mask) = match first {
        0..=0x7f => return Some(char::from(first)),
        0xc2..=0xdf => (2, 0x1f),
        0xe0..=0xef => (3, 0x0f),
        0xf0..=0xf4 => (4, 0x07),
        _ => return None,
    };
    if size - offset < len {
        return None;
    }
    let mut value = u32::from(first & mask);
    for i in 1..len {
        let next = rv_u8(input, offset + i) as u8;
        if next & 0xc0 != 0x80 {
            return None;
        }
        value = (value << 6) | u32::from(next & 0x3f);
    }
    // Reject surrogates, values above U+10FFFF, and overlong encodings.
    char::from_u32(value).filter(|ch| ch.len_utf8() as u64 == len)
}

#[inline]
pub fn rv_utf8_width(input: View, offset: u64) -> u64 {
    utf8_scalar(input, offset).map_or(0, |ch| ch.len_utf8() as u64)
}

#[inline]
pub fn rv_utf8_codepoint(input: View, offset: u64) -> Option<u64> {
    utf8_scalar(input, offset).map(|ch| ch as u64)
}

#[inline]
pub fn rv_utf8_previous(input: View, offset: u64) -> Option<u64> {
    if offset > rv_length(input) {
        return None;
    }
    for pos in (offset.saturating_sub(4)..offset).rev() {
        if rv_u8(input, pos) & 0xc0 != 0x80 {
            return (rv_utf8_width(input, pos) == offset - pos).then_some(pos);
        }
    }
    None
}

#[inline]
pub fn rv_utf8_count(input: View) -> Option<u64> {
    let mut pos = 0;
    let mut count = 0;
    let end = rv_length(input);
    while pos < end {
        pos += utf8_scalar(input, pos)?.len_utf8() as u64;
        count += 1;
    }
    Some(count)
}

#[inline]
pub fn rv_put_utf8(output: Buffer, offset: u64, codepoint: u64) -> u64 {
    if codepoint > 0x10ffff {
        return 0;
    }
    let Some(ch) = char::from_u32(codepoint as u32) else {
        return 0;
    };
    let size = ch.len_utf8() as u64;
    if rv_capacity(output).saturating_sub(offset) < size {
        return 0;
    }
    let mut bytes = [0; 4];
    for (i, byte) in ch.encode_utf8(&mut bytes).bytes().enumerate() {
        rv_put_u8(output, offset + i as u64, u64::from(byte));
    }
    size
}

// LSP and many desktop APIs describe a position in UTF-16 code units.
// Validate only the prefix up to the requested boundary. A byte offset
// in the middle of a scalar and half of a surrogate pair both fail.
#[inline]
pub fn rv_utf8_to_utf16_index(input: View, offset: u64) -> Option<u64> {
    if offset > rv_length(input) {
        return None;
    }
    let mut pos = 0;
    let mut units = 0;
    while pos < offset {
        let ch = utf8_scalar(input, pos)?;
        pos += ch.len_utf8() as u64;
        units += ch.len_utf16() as u64;
    }
    (pos == offset).then_some(units)
}

#[inline]
pub fn rv_utf16_to_utf8_index(input: View, units: u64) -> Option<u64> {
    if units > rv_length(input) {
        return None;
    }
    let mut pos = 0;
    let mut used = 0;
    while used < units {
        let ch = utf8_scalar(input, pos)?;
        pos += ch.len_utf8() as u64;
        used += ch.len_utf16() as u64;
    }
    (used == units).then_some(pos)
}

// UTF-16 views use byte offsets, including for unaligned fields in binary
// records. Never reinterpret the host storage as aligned u16 values.
#[inline]
fn utf16_unit(input: View, offset: u64, little: bool) -> Option<u16> {
    if rv_length(input).saturating_sub(offset) < 2 {
        return None;
    }
    let pair = [rv_u8(input, offset) as u8, rv_u8(input, offset + 1) as u8];
    Some(if little { u16::from_le_bytes(pair) } else { u16::from_be_bytes(pair) })
}

#[inline]
fn utf16_scalar(input: View, offset: u64, little: bool) -> Option<char> {
    let first = utf16_unit(input, offset, little)?;
    if !(0xd800..=0xdbff).contains(&first) {
        return char::from_u32(u32::from(first));
    }
    let second = utf16_unit(input, offset + 2, little)?;
    if !(0xdc00..=0xdfff).contains(&second) {
        return None;
    }
    let high = u32::from(first - 0xd800);
    let low = u32::from(second - 0xdc00);
    char::from_u32(0x10000 + (high << 10) + low)
}

#[inline]
pub fn rv_utf16_width(input: View, offset: u64, little: bool) -> u64 {
    utf16_scalar(input, offset, little).map_or(0, |ch| 2 * ch.len_utf16() as u64)
}

#[inline]
pub fn rv_utf16_codepoint(input: View, offset: u64, little: bool) -> Option<u64> {
    utf16_scalar(input, offset, little).map(|ch| ch as u64)
}

#[inline]
pub fn rv_utf16_previous(input: View, offset: u64, little: bool) -> Option<u64> {
    let last = offset.checked_sub(2)?;
    match utf16_unit(input, last, little)? {
        0xdc00..=0xdfff => {
            let start = last.checked_sub(2)?;
            let high = utf16_unit(input, start, little)?;
            (0xd800..=0xdbff).contains(&high).then_some(start)
        }
        0xd800..=0xdbff => None,
        _ => Some(last),
    }
}

#[inline]
pub fn rv_utf16_count(input: View, little: bool) -> Option<u64> {
    let mut pos = 0;
    let mut count = 0;
    let end = rv_length(input);
    while pos < end {
        pos += 2 * utf16_scalar(input, pos, little)?.len_utf16() as u64;
        count += 1;
    }
    Some(count)
}

#[inline]
pub fn rv_put_utf16(output: Buffer, offset: u64, codepoint: u64, little: bool) -> u64 {
    if codepoint > 0x10ffff {
        return 0;
    }
    let Some(ch) = char::from_u32(codepoint as u32) else {
        return 0;
    };
    let size = 2 * ch.len_utf16() as u64;
    if rv_capacity(output).saturating_sub(offset) < size {
        return 0;
    }
    let mut units = [0; 2];
    for (i, unit) in ch.encode_utf16(&mut units).iter().copied().enumerate() {
        let pair = if little { unit.to_le_bytes() } else { unit.to_be_bytes() };
        let pos = offset + 2 * i as u64;
        rv_put_u8(output, pos, u64::from(pair[0]));
        rv_put_u8(output, pos + 1, u64::from(pair[1]));
    }
    size
}

// RGB24 and signed PCM use exactly three bytes. The final sample of a row
// may end at the end of the allocation, so a masked u32 load is incorrect.
#[inline]
pub fn rv_u24(input: View, offset: u64) -> u64 {
    if rv_length(input).saturating_sub(offset) < 3 {
        return 0;
    }
    let a = rv_u8(input, offset);
    let b = rv_u8(input, offset + 1);
    let c = rv_u8(input, offset + 2);
    if cfg!(target_endian = "little") {
        a | (b << 8) | (c << 16)
    } else {
        (a << 16) | (b << 8) | c
    }
}

#[inline]
pub fn rv_i24(input: View, offset: u64) -> i64 {
    (rv_u24(input, offset) << 40) as i64 >> 40
}

#[inline]
pub fn rv_put_u24(output: Buffer, offset: u64, value: u64) -> bool {
    rv_fill_u24(output, offset, 1, value)
}

#[inline]
pub fn rv_put_i24(output: Buffer, offset: u64, value: i64) -> bool {
    rv_fill_u24(output, offset, 1, value as u64)
}
