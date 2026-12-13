// SPDX-License-Identifier: GPL-3.0-only
// Only a C entry point can supply a window into host memory. Literal
// views use immutable, compiler-owned data with a static lifetime.
// Keep the raw fields private. Generated RustV can copy views and access
// checked bytes. Only views of static data may leave the library.
pub mod memory {
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct View {
        data: *const u8,
        size: u64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct Buffer {
        data: *mut u8,
        size: u64,
    }

    #[inline]
    pub fn literal(bytes: &'static [u8]) -> View {
        View {
            data: bytes.as_ptr(),
            size: bytes.len() as u64,
        }
    }

    // Only primitive types with no padding may be exposed as bytes.
    // Keep the original element type and its natural alignment for C.
    pub trait Number {}
    macro_rules! numbers {
        ($($t:ty),*) => {$(impl Number for $t {})*};
    }
    numbers!(u8, i8, u16, i16, u32, i32, u64, i64, f32, f64);

    pub fn numeric_literal<T: Number>(items: &'static [T]) -> View {
        View {
            data: items.as_ptr().cast(),
            size: core::mem::size_of_val(items) as u64,
        }
    }

    macro_rules! numeric_table {
        ($ty:ty; $($value:expr),+) => {{
            static ITEMS: &[$ty] = &[$($value),+];
            rustv_modules::native::numeric_literal(ITEMS)
        }};
    }
    pub(crate) use numeric_table;

    pub fn rv_view(b: Buffer) -> View {
        View {
            data: b.data,
            size: b.size,
        }
    }

    pub fn rv_length(view: View) -> u64 {
        if view.data.is_null() || view.size > isize::MAX as u64 {
            0
        } else {
            view.size
        }
    }

    pub fn rv_capacity(output: Buffer) -> u64 {
        rv_length(rv_view(output))
    }

    pub fn rv_little_endian() -> bool {
        cfg!(target_endian = "little")
    }

    #[inline]
    fn contains(view: View, offset: u64, width: u64) -> bool {
        let size = rv_length(view);
        offset <= size && width <= size - offset
    }

    pub fn rv_slice(view: View, offset: u64, size: u64) -> View {
        if size == 0 || !contains(view, offset, size) {
            return View {
                data: core::ptr::null(),
                size: 0,
            };
        }
        View {
            // SAFETY: A nonempty contained range starts inside the allocation.
            data: unsafe { view.data.add(offset as usize) },
            size,
        }
    }

    pub fn rv_region(buffer: Buffer, offset: u64, size: u64) -> Buffer {
        let part = rv_slice(rv_view(buffer), offset, size);
        // The original buffer grants write access to the full byte range.
        Buffer {
            data: part.data.cast_mut(),
            size: part.size,
        }
    }

    pub fn rv_copy(dst: Buffer, to: u64, src: View, from: u64, size: u64) -> bool {
        if !contains(rv_view(dst), to, size) || !contains(src, from, size) {
            return false;
        }
        if size != 0 {
            // SAFETY: Both ranges are contained. ptr::copy permits overlap,
            // operates bytewise and preserves the initialization state.
            unsafe {
                core::ptr::copy(
                    src.data.add(from as usize),
                    dst.data.add(to as usize),
                    size as usize,
                );
            }
        }
        true
    }

    pub fn rv_swap(buffer: Buffer, a: u64, b: u64, size: u64) -> bool {
        let view = rv_view(buffer);
        if !contains(view, a, size) || !contains(view, b, size) {
            return false;
        }
        if size == 0 || a == b {
            return true;
        }
        if a.abs_diff(b) < size {
            return false;
        }
        // SAFETY: The byte ranges lie in the same writable allocation,
        // cannot overlap and are valid even for row padding.
        unsafe {
            core::ptr::swap_nonoverlapping(
                buffer.data.add(a as usize),
                buffer.data.add(b as usize),
                size as usize,
            );
        }
        true
    }

    #[inline]
    fn fill<const N: usize>(buffer: Buffer, offset: u64, count: u64, value: [u8; N]) -> bool {
        let Some(bytes) = count.checked_mul(N as u64) else {
            return false;
        };
        if !contains(rv_view(buffer), offset, bytes) {
            return false;
        }
        if count == 0 {
            return true;
        }
        // SAFETY: Byte arrays have alignment one. The check covers the entire
        // run, including its last element. Never read the previous contents.
        unsafe {
            let at = buffer.data.add(offset as usize).cast::<[u8; N]>();
            for i in 0..count as usize {
                at.add(i).write(value);
            }
        }
        true
    }

    pub fn rv_fill_u8(b: Buffer, offset: u64, count: u64, value: u64) -> bool {
        fill(b, offset, count, [value as u8])
    }

    pub fn rv_fill_u16(b: Buffer, offset: u64, count: u64, value: u64) -> bool {
        fill(b, offset, count, (value as u16).to_ne_bytes())
    }

    pub fn rv_fill_u24(b: Buffer, offset: u64, count: u64, value: u64) -> bool {
        let bytes = (value as u32).to_ne_bytes();
        let start = usize::from(cfg!(target_endian = "big"));
        fill(
            b,
            offset,
            count,
            [bytes[start], bytes[start + 1], bytes[start + 2]],
        )
    }

    pub fn rv_fill_u32(b: Buffer, offset: u64, count: u64, value: u64) -> bool {
        fill(b, offset, count, (value as u32).to_ne_bytes())
    }

    pub fn rv_fill_u64(b: Buffer, offset: u64, count: u64, value: u64) -> bool {
        fill(b, offset, count, value.to_ne_bytes())
    }

    // Derive no Rust slice or reference. This permits in-place operations,
    // overlapping C buffers and unaligned pixels and samples. Every load and
    // store uses the caller's original pointer for the entire access.
    // Map complete native-endian words, including packed 24-bit data.
    // Scalar calls check an arbitrary offset. A row has one extent check
    // and a fixed step, so the optimizer can handle several words at once.
    #[inline(always)]
    pub fn rv_map_words<C: Copy, R: Into<Option<u64>>>(
        src: View,
        read: u64,
        dst: Buffer,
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
        src: View,
        read: u64,
        dst: Buffer,
        write: u64,
        state: C,
        convert: impl Fn(u64, u64, C) -> R,
    ) -> bool {
        walk_words::<true, _, _>(src, read, dst, write, state, convert)
    }

    #[inline(always)]
    fn walk_words<const READ_DST: bool, C: Copy, R: Into<Option<u64>>>(
        src: View,
        read: u64,
        dst: Buffer,
        write: u64,
        state: C,
        convert: impl Fn(u64, u64, C) -> R,
    ) -> bool {
        if !(1..=8).contains(&read)
            || !(1..=8).contains(&write)
            || rv_length(src) != src.size
            || rv_capacity(dst) != dst.size
            || src.size % read != 0
            || dst.size % write != 0
            || src.size / read != dst.size / write
        {
            return false;
        }
        let count = (src.size / read) as usize;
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
        for i in 0..count {
            let mut bytes = [0u8; 8];
            // SAFETY: Each complete input word lies in the caller's readable
            // range. Copy only its bytes, including the last three bytes of
            // a packed row. The local array cannot overlap either C span.
            unsafe {
                core::ptr::copy_nonoverlapping(
                    src.data.add(i * read),
                    bytes.as_mut_ptr().add(first),
                    read,
                );
            }
            let mut previous = [0u8; 8];
            if READ_DST {
                // SAFETY: The same span check covers this read. The host
                // must initialize each byte of output read by combine_words.
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        dst.data.add(i * write),
                        previous.as_mut_ptr().add(last),
                        write,
                    );
                }
            }
            if let Some(value) = convert(
                u64::from_ne_bytes(bytes),
                u64::from_ne_bytes(previous),
                state,
            )
            .into()
            {
                // SAFETY: Equal word counts prove the entire destination
                // word writable. Source and target can alias each other.
                // Finish reading the source word before modifying the row.
                let packed = value.to_ne_bytes();
                unsafe {
                    core::ptr::copy_nonoverlapping(
                        packed.as_ptr().add(last),
                        dst.data.add(i * write),
                        write,
                    );
                }
            }
        }
        true
    }

    macro_rules! access {
        ($get:ident, $put:ident, $storage:ty, $value:ty) => {
            pub fn $get(view: View, offset: u64) -> $value {
                if !contains(view, offset, size_of::<$storage>() as u64) {
                    return 0 as $value;
                }
                // SAFETY: The C caller guarantees readable, initialized memory
                // for view.size bytes. We checked the complete byte range. Only
                // integer and IEEE scalar types (all bit patterns valid) occur.
                unsafe {
                    view.data
                        .add(offset as usize)
                        .cast::<$storage>()
                        .read_unaligned() as $value
                }
            }
            pub fn $put(output: Buffer, offset: u64, value: $value) -> bool {
                if !contains(rv_view(output), offset, size_of::<$storage>() as u64) {
                    return false;
                }
                // SAFETY: The C caller grants writable memory for output.size
                // bytes and all accesses are sequential within this call.
                unsafe {
                    output
                        .data
                        .add(offset as usize)
                        .cast::<$storage>()
                        .write_unaligned(value as $storage);
                }
                true
            }
        };
    }
    access!(rv_u8, rv_put_u8, u8, u64);
    access!(rv_i8, rv_put_i8, i8, i64);
    access!(rv_u16, rv_put_u16, u16, u64);
    access!(rv_i16, rv_put_i16, i16, i64);
    access!(rv_u32, rv_put_u32, u32, u64);
    access!(rv_i32, rv_put_i32, i32, i64);
    access!(rv_u64, rv_put_u64, u64, u64);
    access!(rv_i64, rv_put_i64, i64, i64);
    access!(rv_f32, rv_put_f32, f32, f32);
    access!(rv_f64, rv_put_f64, f64, f64);

    // Array counts and positions are elements, unlike View's byte offsets.
    // Keep all raw reads and writes in the checked byte operations above.
    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct ArrayView<T> {
        data: *const T,
        count: u64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    pub struct ArrayBuffer<T> {
        data: *mut T,
        count: u64,
    }

    impl<T: Copy> ArrayView<T> {
        #[inline]
        pub fn count(self) -> u64 {
            if self.data.is_null() || self.count > (isize::MAX as usize / size_of::<T>()) as u64 {
                0
            } else {
                self.count
            }
        }

        #[inline]
        pub fn part(self, start: u64, count: u64) -> Self {
            let size = self.count();
            if start > size || count > size - start {
                return Self { data: core::ptr::null(), count: 0 };
            }
            Self { data: self.data.wrapping_add(start as usize), count }
        }
    }

    impl<T: Copy> ArrayBuffer<T> {
        #[inline]
        pub fn view(self) -> ArrayView<T> {
            ArrayView { data: self.data, count: self.count }
        }

        #[inline]
        pub fn part(self, start: u64, count: u64) -> Self {
            let view = self.view().part(start, count);
            Self { data: view.data.cast_mut(), count: view.count }
        }
    }

    macro_rules! array {
        ($view:ident, $buffer:ident, $ty:ty, $read:ident, $write:ident) => {
            pub type $view = ArrayView<$ty>;
            pub type $buffer = ArrayBuffer<$ty>;

            impl ArrayView<$ty> {
                #[inline]
                pub fn get(self, index: u64) -> $ty {
                    let count = self.count();
                    if index >= count {
                        return 0 as $ty;
                    }
                    let width = size_of::<$ty>() as u64;
                    let bytes = View { data: self.data.cast(), size: count * width };
                    $read(bytes, index * width) as $ty
                }
            }

            impl ArrayBuffer<$ty> {
                #[inline]
                pub fn set(self, index: u64, value: $ty) -> bool {
                    let count = self.view().count();
                    if index >= count {
                        return false;
                    }
                    let width = size_of::<$ty>() as u64;
                    let bytes = Buffer { data: self.data.cast(), size: count * width };
                    $write(bytes, index * width, value.into())
                }
            }
        };
    }

    array!(F32View, F32Buffer, f32, rv_f32, rv_put_f32);
    array!(F64View, F64Buffer, f64, rv_f64, rv_put_f64);
    array!(U32View, U32Buffer, u32, rv_u32, rv_put_u32);
}
