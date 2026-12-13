// SPDX-License-Identifier: GPL-3.0-only
// Numeric positions count elements. The two backends provide the same
// operations over checked C memory or safe Rust slices.

#[inline]
pub fn rv_f32_length(view: F32View) -> u64 {
    view.count()
}
#[inline]
pub fn rv_f32_view(output: F32Buffer) -> F32View {
    output.view()
}
#[inline]
pub fn rv_f32_slice(view: F32View, start: u64, count: u64) -> F32View {
    view.part(start, count)
}
#[inline]
pub fn rv_f32_region(output: F32Buffer, start: u64, count: u64) -> F32Buffer {
    output.part(start, count)
}
#[inline]
pub fn rv_f32_get(view: F32View, index: u64) -> f32 {
    view.get(index)
}
#[inline]
pub fn rv_f32_set(output: F32Buffer, index: u64, value: f32) -> bool {
    output.set(index, value)
}

#[inline]
pub fn rv_f64_length(view: F64View) -> u64 {
    view.count()
}
#[inline]
pub fn rv_f64_view(output: F64Buffer) -> F64View {
    output.view()
}
#[inline]
pub fn rv_f64_slice(view: F64View, start: u64, count: u64) -> F64View {
    view.part(start, count)
}
#[inline]
pub fn rv_f64_region(output: F64Buffer, start: u64, count: u64) -> F64Buffer {
    output.part(start, count)
}
#[inline]
pub fn rv_f64_get(view: F64View, index: u64) -> f64 {
    view.get(index)
}
#[inline]
pub fn rv_f64_set(output: F64Buffer, index: u64, value: f64) -> bool {
    output.set(index, value)
}

#[inline]
pub fn rv_u32_length(view: U32View) -> u64 {
    view.count()
}
#[inline]
pub fn rv_u32_view(output: U32Buffer) -> U32View {
    output.view()
}
#[inline]
pub fn rv_u32_slice(view: U32View, start: u64, count: u64) -> U32View {
    view.part(start, count)
}
#[inline]
pub fn rv_u32_region(output: U32Buffer, start: u64, count: u64) -> U32Buffer {
    output.part(start, count)
}
#[inline]
pub fn rv_u32_get(view: U32View, index: u64) -> u64 {
    u64::from(view.get(index))
}
#[inline]
pub fn rv_u32_set(output: U32Buffer, index: u64, value: u64) -> bool {
    let Ok(item) = u32::try_from(value) else { return false };
    output.set(index, item)
}
