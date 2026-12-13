// SPDX-License-Identifier: GPL-3.0-only
// Slice-backed implementation of the native module for synchronous Rust
// and WebAssembly hosts. The generated public functions borrow ordinary
// slices. Only the private body may duplicate a writable window.
use core::cell::Cell;
use core::ops::Range;

#[derive(Clone, Copy)]
pub enum View<'a> {
    Read(&'a [u8]),
    Cells(&'a [Cell<u8>]),
}

#[derive(Clone, Copy)]
pub struct Buffer<'a>(&'a [Cell<u8>]);

// A typed numeric slice uses element positions throughout. Cell preserves
// the existing alias rules for multiple overlapping writable subregions.
#[derive(Clone, Copy)]
pub enum ArrayView<'a, T> {
    Read(&'a [T]),
    Cells(&'a [Cell<T>]),
}

#[derive(Clone, Copy)]
pub struct ArrayBuffer<'a, T>(&'a [Cell<T>]);

pub type F32View<'a> = ArrayView<'a, f32>;
pub type F32Buffer<'a> = ArrayBuffer<'a, f32>;
pub type F64View<'a> = ArrayView<'a, f64>;
pub type F64Buffer<'a> = ArrayBuffer<'a, f64>;
pub type U32View<'a> = ArrayView<'a, u32>;
pub type U32Buffer<'a> = ArrayBuffer<'a, u32>;

impl<'a, T: Copy + Default> ArrayView<'a, T> {
    #[inline]
    fn count(self) -> u64 {
        match self {
            Self::Read(v) => v.len() as u64,
            Self::Cells(v) => v.len() as u64,
        }
    }

    #[inline]
    fn part(self, start: u64, count: u64) -> Self {
        let range = span(self.count(), start, count).unwrap_or(0..0);
        match self {
            Self::Read(v) => Self::Read(&v[range]),
            Self::Cells(v) => Self::Cells(&v[range]),
        }
    }

    #[inline]
    fn get(self, index: u64) -> T {
        if index >= self.count() {
            return T::default();
        }
        match self {
            Self::Read(v) => v[index as usize],
            Self::Cells(v) => v[index as usize].get(),
        }
    }
}

impl<'a, T: Copy + Default> ArrayBuffer<'a, T> {
    #[inline]
    pub fn new(values: &'a mut [T]) -> Self {
        Self(Cell::from_mut(values).as_slice_of_cells())
    }

    #[inline]
    fn view(self) -> ArrayView<'a, T> {
        ArrayView::Cells(self.0)
    }

    #[inline]
    fn part(self, start: u64, count: u64) -> Self {
        let range = span(self.view().count(), start, count).unwrap_or(0..0);
        Self(&self.0[range])
    }

    #[inline]
    fn set(self, index: u64, value: T) -> bool {
        if index >= self.0.len() as u64 {
            return false;
        }
        self.0[index as usize].set(value);
        true
    }
}

#[inline]
pub fn literal(bytes: &'static [u8]) -> View<'static> {
    View::Read(bytes)
}

pub fn static_bytes(view: View<'static>) -> &'static [u8] {
    match view {
        View::Read(bytes) => bytes,
        View::Cells(_) => unreachable!("static views have no writable backing storage"),
    }
}

// A safe Rust host sees the same bytes as a C host on the target.
// Pack the numbers at compile time without a pointer cast or allocation.
macro_rules! numeric_table {
    ($ty:ty; $($value:expr),+) => {{
        const VALUES: &[$ty] = &[$($value),+];
        const SIZE: usize = core::mem::size_of::<$ty>() * VALUES.len();
        static BYTES: [u8; SIZE] = {
            let mut bytes = [0; SIZE];
            let mut i = 0;
            while i < VALUES.len() {
                let word = VALUES[i].to_ne_bytes();
                let mut j = 0;
                while j < word.len() {
                    bytes[i * word.len() + j] = word[j];
                    j += 1;
                }
                i += 1;
            }
            bytes
        };
        rustv_modules::native::literal(&BYTES)
    }};
}
pub(crate) use numeric_table;

impl<'a> Buffer<'a> {
    pub fn new(bytes: &'a mut [u8]) -> Self {
        Self(Cell::from_mut(bytes).as_slice_of_cells())
    }
}

pub fn rv_view(b: Buffer<'_>) -> View<'_> {
    View::Cells(b.0)
}
pub fn rv_length(v: View<'_>) -> u64 {
    match v {
        View::Read(s) => s.len() as u64,
        View::Cells(s) => s.len() as u64,
    }
}
pub fn rv_capacity(b: Buffer<'_>) -> u64 {
    b.0.len() as u64
}
pub fn rv_little_endian() -> bool {
    cfg!(target_endian = "little")
}

#[inline]
fn span(size: u64, offset: u64, count: u64) -> Option<Range<usize>> {
    if offset > size || count > size - offset {
        return None;
    }
    Some(offset as usize..(offset + count) as usize)
}

pub fn rv_slice(v: View<'_>, offset: u64, count: u64) -> View<'_> {
    let range = span(rv_length(v), offset, count).unwrap_or(0..0);
    match v {
        View::Read(s) => View::Read(&s[range]),
        View::Cells(s) => View::Cells(&s[range]),
    }
}

pub fn rv_region(b: Buffer<'_>, offset: u64, count: u64) -> Buffer<'_> {
    let range = span(rv_capacity(b), offset, count).unwrap_or(0..0);
    Buffer(&b.0[range])
}

pub fn rv_copy(dst: Buffer<'_>, to: u64, src: View<'_>, from: u64, count: u64) -> bool {
    let Some(input) = span(rv_length(src), from, count) else {
        return false;
    };
    let Some(output) = span(rv_capacity(dst), to, count) else {
        return false;
    };
    let target = &dst.0[output];
    match src {
        View::Read(bytes) => {
            for (out, &value) in target.iter().zip(&bytes[input]) {
                out.set(value);
            }
        }
        View::Cells(cells) => {
            let source = &cells[input];
            // Only views of writable windows can overlap. Compare the starts
            // to choose the correct iteration order, even for nested regions.
            let pairs = target.iter().zip(source);
            if target.as_ptr() > source.as_ptr() {
                for (out, value) in pairs.rev() {
                    out.set(value.get());
                }
            } else {
                for (out, value) in pairs {
                    out.set(value.get());
                }
            }
        }
    }
    true
}

pub fn rv_swap(b: Buffer<'_>, a: u64, c: u64, count: u64) -> bool {
    let Some(first) = span(rv_capacity(b), a, count) else {
        return false;
    };
    let Some(last) = span(rv_capacity(b), c, count) else {
        return false;
    };
    if a == c {
        return true;
    }
    if a.abs_diff(c) < count {
        return false;
    }
    for (left, right) in b.0[first].iter().zip(&b.0[last]) {
        left.swap(right);
    }
    true
}

#[inline]
fn fill<const N: usize>(b: Buffer<'_>, offset: u64, count: u64, bytes: [u8; N]) -> bool {
    let Some(size) = count.checked_mul(N as u64) else {
        return false;
    };
    let Some(range) = span(rv_capacity(b), offset, size) else {
        return false;
    };
    for chunk in b.0[range].as_chunks::<N>().0 {
        for (dst, value) in chunk.iter().zip(bytes) {
            dst.set(value);
        }
    }
    true
}

// Safe counterpart to the checked C spans. Cell-backed views can alias
// the target, so read a complete word before writing any part of it.
#[inline(always)]
pub fn rv_map_words<C: Copy, R: Into<Option<u64>>>(
    src: View<'_>,
    read: u64,
    dst: Buffer<'_>,
    write: u64,
    state: C,
    convert: impl Fn(u64, C) -> R,
) -> bool {
    walk_words::<false, _, _>(src, read, dst, write, state, |a, _, c| convert(a, c))
}

// Unlike map_words, the combiner reads *initialized* output words.
// Callbacks see both complete words before they can change either row.
#[inline(always)]
pub fn rv_combine_words<C: Copy, R: Into<Option<u64>>>(
    src: View<'_>,
    read: u64,
    dst: Buffer<'_>,
    write: u64,
    state: C,
    convert: impl Fn(u64, u64, C) -> R,
) -> bool {
    walk_words::<true, _, _>(src, read, dst, write, state, convert)
}

#[inline(always)]
fn walk_words<const READ_DST: bool, C: Copy, R: Into<Option<u64>>>(
    src: View<'_>,
    read: u64,
    dst: Buffer<'_>,
    write: u64,
    state: C,
    convert: impl Fn(u64, u64, C) -> R,
) -> bool {
    let (n, m) = (rv_length(src), rv_capacity(dst));
    if !(1..=8).contains(&read)
        || !(1..=8).contains(&write)
        || n % read != 0
        || m % write != 0
        || n / read != m / write
    {
        return false;
    }
    let (read, write) = (read as usize, write as usize);
    let first = if cfg!(target_endian = "big") {
        8 - read
    } else {
        0
    };
    let last = if cfg!(target_endian = "big") {
        8 - write
    } else {
        0
    };
    for (i, target) in dst.0.chunks_exact(write).enumerate() {
        let mut bytes = [0u8; 8];
        let low = &mut bytes[first..first + read];
        let range = i * read..i * read + read;
        match src {
            View::Read(s) => low.copy_from_slice(&s[range]),
            View::Cells(s) => {
                for (slot, byte) in low.iter_mut().zip(&s[range]) {
                    *slot = byte.get();
                }
            }
        }
        let mut previous = [0u8; 8];
        if READ_DST {
            for (slot, byte) in previous[last..].iter_mut().zip(target) {
                *slot = byte.get();
            }
        }
        if let Some(value) = convert(
            u64::from_ne_bytes(bytes),
            u64::from_ne_bytes(previous),
            state,
        )
        .into()
        {
            for (cell, byte) in target.iter().zip(&value.to_ne_bytes()[last..]) {
                cell.set(*byte);
            }
        }
    }
    true
}

macro_rules! scalar {
    ($get:ident, $put:ident, $storage:ty, $value:ty) => {
        pub fn $get(view: View<'_>, offset: u64) -> $value {
            const N: usize = core::mem::size_of::<$storage>();
            let Some(range) = span(rv_length(view), offset, N as u64) else {
                return 0 as $value;
            };
            let bytes = match view {
                View::Read(s) => core::array::from_fn(|i| s[range.start + i]),
                View::Cells(s) => core::array::from_fn(|i| s[range.start + i].get()),
            };
            <$storage>::from_ne_bytes(bytes) as $value
        }

        pub fn $put(b: Buffer<'_>, offset: u64, value: $value) -> bool {
            fill(b, offset, 1, (value as $storage).to_ne_bytes())
        }
    };
}
scalar!(rv_u8, rv_put_u8, u8, u64);
scalar!(rv_i8, rv_put_i8, i8, i64);
scalar!(rv_u16, rv_put_u16, u16, u64);
scalar!(rv_i16, rv_put_i16, i16, i64);
scalar!(rv_u32, rv_put_u32, u32, u64);
scalar!(rv_i32, rv_put_i32, i32, i64);
scalar!(rv_u64, rv_put_u64, u64, u64);
scalar!(rv_i64, rv_put_i64, i64, i64);
scalar!(rv_f32, rv_put_f32, f32, f32);
scalar!(rv_f64, rv_put_f64, f64, f64);

pub fn rv_fill_u8(b: Buffer<'_>, offset: u64, count: u64, value: u64) -> bool {
    fill(b, offset, count, [value as u8])
}
pub fn rv_fill_u16(b: Buffer<'_>, offset: u64, count: u64, value: u64) -> bool {
    fill(b, offset, count, (value as u16).to_ne_bytes())
}
pub fn rv_fill_u24(b: Buffer<'_>, offset: u64, count: u64, value: u64) -> bool {
    let bytes = (value as u32).to_ne_bytes();
    let start = usize::from(cfg!(target_endian = "big"));
    fill(
        b,
        offset,
        count,
        [bytes[start], bytes[start + 1], bytes[start + 2]],
    )
}
pub fn rv_fill_u32(b: Buffer<'_>, offset: u64, count: u64, value: u64) -> bool {
    fill(b, offset, count, (value as u32).to_ne_bytes())
}
pub fn rv_fill_u64(b: Buffer<'_>, offset: u64, count: u64, value: u64) -> bool {
    fill(b, offset, count, value.to_ne_bytes())
}
