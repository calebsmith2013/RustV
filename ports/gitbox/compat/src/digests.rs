#[allow(unused, nonstandard_style)]
#[allow(clippy::style, clippy::complexity, clippy::excessive_precision)]
#[forbid(unsafe_code)]
pub mod rustv {
use std::sync::Arc;

use std::convert::{TryFrom as _, TryInto as _};

// SPDX-License-Identifier: GPL-3.0-only
// Shared by native, embedded and browser runtimes. Host traits live in map_serde.rs.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RvList<T>(Arc<Vec<T>>);

// A dedicated wrapper prevents implicit field access through
// Arc's Deref implementation. A copy shares only immutable storage.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RvBox<T>(Arc<T>);

impl<T> RvBox<T> {
    pub fn new(value: T) -> Self {
        Self(Arc::new(value))
    }
}

impl<T> AsRef<T> for RvBox<T> {
    fn as_ref(&self) -> &T {
        &self.0
    }
}

// Both lists and ordered sets serialize as sequences.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RvSet<T: Ord>(Arc<std::collections::BTreeSet<T>>);

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct RvMap<K: Ord, V>(Arc<std::collections::BTreeMap<K, V>>);

mod __rustv_prelude {
use super::Arc;

pub use super::{RvBox, RvList, RvMap, RvSet};

use std::convert::{TryFrom as _, TryInto as _};

// SPDX-License-Identifier: GPL-3.0-only
// Shared by tasks, synchronous callbacks and freestanding native libraries.
pub fn rv_clamp(value: f32, lower: f32, upper: f32) -> f32 {
    value.clamp(lower, upper)
}

pub fn rv_bool_then_some<T>(condition: bool, value: T) -> Option<T> {
    condition.then_some(value)
}
pub fn rv_is_some<T>(value: Option<T>) -> bool {
    value.is_some()
}
pub fn rv_is_none<T>(value: Option<T>) -> bool {
    value.is_none()
}
pub fn rv_is_ok<T, E>(value: Result<T, E>) -> bool {
    value.is_ok()
}
pub fn rv_is_err<T, E>(value: Result<T, E>) -> bool {
    value.is_err()
}
pub fn rv_option_unwrap_or<T>(value: Option<T>, default: T) -> T {
    value.unwrap_or(default)
}
pub fn rv_option_ok_or<T, E>(value: Option<T>, error: E) -> Result<T, E> {
    value.ok_or(error)
}

// Propagating a failure changes only the success type. An implicit backend
// error conversion leaves E ambiguous in callbacks like |s| ok(parse_int(s)?).
#[diagnostic::on_unimplemented(
    message = "`?` expects an option or result",
    label = "found `{Self}`"
)]
pub trait RvPropagate {
    type Value;
    type Exit<U>;
    fn branch<U>(self) -> Result<Self::Value, Self::Exit<U>>;
}

impl<T> RvPropagate for Option<T> {
    type Value = T;
    type Exit<U> = Option<U>;

    #[inline]
    fn branch<U>(self) -> Result<T, Option<U>> { self.ok_or(None) }
}

impl<T, E> RvPropagate for Result<T, E> {
    type Value = T;
    type Exit<U> = Result<U, E>;

    #[inline]
    fn branch<U>(self) -> Result<T, Result<U, E>> { self.map_err(Err) }
}

// Use the same rules for + and +=. The text implementation lives with the
// other allocating value operations. Native libraries only need the numbers.
pub trait RvAdd: Sized {
    fn rv_add_assign(&mut self, rhs: Self);
    #[inline]
    fn rv_plus(mut self, rhs: Self) -> Self {
        self.rv_add_assign(rhs);
        self
    }
}

macro_rules! number_add {
    ($($number:ty),+) => {$(
        impl RvAdd for $number {
            #[inline]
            fn rv_add_assign(&mut self, rhs: Self) { *self += rhs; }
        }
    )+};
}
number_add!(u64, i64, u8, i8, u16, i16, u32, i32, f32, f64);

// The number bound permits arithmetic across the scalar number types.
// Floating-point values have a partial order, so sorting still requires ord.
pub trait RvNumber:
    Copy + RvAdd + PartialOrd
    + core::ops::Sub<Output = Self> + core::ops::SubAssign
    + core::ops::Mul<Output = Self> + core::ops::MulAssign
    + core::ops::Div<Output = Self> + core::ops::DivAssign
    + core::ops::Rem<Output = Self> + core::ops::RemAssign
{
    // A concrete rhs type matters for a propagating expression such as
    // value -= none()?. The Rust operator also accepts some references.
    #[inline]
    fn rv_sub_assign(&mut self, rhs: Self) { *self -= rhs; }
    #[inline]
    fn rv_mul_assign(&mut self, rhs: Self) { *self *= rhs; }
    #[inline]
    fn rv_div_assign(&mut self, rhs: Self) { *self /= rhs; }
    #[inline]
    fn rv_rem_assign(&mut self, rhs: Self) { *self %= rhs; }
}
impl RvNumber for u64 {}
impl RvNumber for i64 {}
impl RvNumber for u8 {}
impl RvNumber for i8 {}
impl RvNumber for u16 {}
impl RvNumber for i16 {}
impl RvNumber for u32 {}
impl RvNumber for i32 {}
impl RvNumber for f32 {}
impl RvNumber for f64 {}

#[diagnostic::on_unimplemented(
    message = "interpolation precision needs f32 or f64",
    label = "use a decimal value or omit the precision"
)]
pub trait RvFloatPart {
    fn decimal(self) -> f64;
}
impl RvFloatPart for f32 {
    fn decimal(self) -> f64 { self.into() }
}
impl RvFloatPart for f64 {
    fn decimal(self) -> f64 { self }
}

#[diagnostic::on_unimplemented(
    message = "binary, octal and hexadecimal formats need an integer",
    label = "use an integer or omit the base"
)]
pub trait RvIntegerPart {
    fn integer(self) -> u64;
}
// Formatting and bit operations use the bit pattern at the source
// width, including leading ones within a negative signed integer.
macro_rules! integer_parts {
    ($($ty:ty => $unsigned:ty),+) => {$(
        impl RvIntegerPart for $ty {
            #[inline]
            fn integer(self) -> u64 { self as $unsigned as u64 }
        }
    )+};
}
integer_parts!(u64 => u64, i64 => u64, u32 => u32, i32 => u32,
               u16 => u16, i16 => u16, u8 => u8, i8 => u8);

pub trait RvSigned: RvNumber + core::ops::Neg<Output = Self> {}
impl RvSigned for i64 {}
impl RvSigned for i8 {}
impl RvSigned for i16 {}
impl RvSigned for i32 {}
impl RvSigned for f32 {}
impl RvSigned for f64 {}

pub trait RvFloat: RvSigned + RvFloatPart {}
impl RvFloat for f32 {}
impl RvFloat for f64 {}

// The bound implies equivalence, but does not imply an ordering.
pub trait RvHash: Eq + core::hash::Hash {}
impl<T: Eq + core::hash::Hash> RvHash for T {}

pub trait RvInteger:
    RvNumber + RvHash + Ord + RvIntegerPart + core::ops::Not<Output = Self>
    + core::ops::BitAnd<Output = Self> + core::ops::BitAndAssign
    + core::ops::BitOr<Output = Self> + core::ops::BitOrAssign
    + core::ops::BitXor<Output = Self> + core::ops::BitXorAssign
    + core::ops::Shl<u64, Output = Self> + core::ops::ShlAssign<u64>
    + core::ops::Shr<u64, Output = Self> + core::ops::ShrAssign<u64>
{
    // The concrete endpoints select a range iterator without the unstable Step trait.
    type Open: Iterator<Item = Self> + Send;
    type Closed: Iterator<Item = Self> + Send;
    const WIDTH: u64;
    fn rv_wide(self) -> i128;
    fn rv_from_bits(bits: u64) -> Self;
    fn rv_range(self, end: Self) -> Self::Open;
    fn rv_range_inclusive(self, end: Self) -> Self::Closed;

    #[inline]
    fn bits(self) -> Self {
        self
    }
    #[inline]
    fn rv_and_assign(&mut self, mask: Self) { *self &= mask; }
    #[inline]
    fn rv_or_assign(&mut self, mask: Self) { *self |= mask; }
    #[inline]
    fn rv_xor_assign(&mut self, mask: Self) { *self ^= mask; }
    #[inline]
    fn rv_shift_left(self, count: u64) -> Self { self << (count % Self::WIDTH) }
    #[inline]
    fn rv_shift_right(self, count: u64) -> Self { self >> (count % Self::WIDTH) }
    #[inline]
    fn rv_shl_assign(&mut self, count: u64) { *self = self.rv_shift_left(count); }
    #[inline]
    fn rv_shr_assign(&mut self, count: u64) { *self = self.rv_shift_right(count); }
}
macro_rules! integer_ranges {
    ($($int:ty),+) => {$(
        impl RvInteger for $int {
            const WIDTH: u64 = <$int>::BITS as u64;
            #[inline]
            fn rv_wide(self) -> i128 { self as i128 }
            type Open = core::ops::Range<Self>;
            type Closed = core::ops::RangeInclusive<Self>;
            #[inline]
            fn rv_from_bits(bits: u64) -> Self { bits as Self }
            #[inline]
            fn rv_range(self, end: Self) -> Self::Open { self..end }
            #[inline]
            fn rv_range_inclusive(self, end: Self) -> Self::Closed { self..=end }
        }
    )+};
}
integer_ranges!(u64, i64, u8, i8, u16, i16, u32, i32);

pub fn rv_to_int<T: RvInteger>(value: T) -> Option<u64> {
    value.rv_wide().try_into().ok()
}
pub fn rv_to_i64<T: RvInteger>(value: T) -> Option<i64> {
    value.rv_wide().try_into().ok()
}
pub fn rv_to_u8<T: RvInteger>(value: T) -> Option<u8> {
    value.rv_wide().try_into().ok()
}
pub fn rv_to_i8<T: RvInteger>(value: T) -> Option<i8> {
    value.rv_wide().try_into().ok()
}
pub fn rv_to_u16<T: RvInteger>(value: T) -> Option<u16> {
    value.rv_wide().try_into().ok()
}
pub fn rv_to_i16<T: RvInteger>(value: T) -> Option<i16> {
    value.rv_wide().try_into().ok()
}
pub fn rv_to_u32<T: RvInteger>(value: T) -> Option<u32> {
    value.rv_wide().try_into().ok()
}
pub fn rv_to_i32<T: RvInteger>(value: T) -> Option<i32> {
    value.rv_wide().try_into().ok()
}

pub trait RvSequence {
    type Item;

    fn elements(&self) -> impl Iterator<Item = Self::Item> + '_;

    fn pairs(&self) -> impl Iterator<Item = (u64, Self::Item)> + '_ {
        (0u64..).zip(self.elements())
    }
}

pub trait RvWriteIndex {
    type Element;
    fn update(&mut self, index: u64, edit: impl FnOnce(&mut Self::Element));
}

// Fixed arrays own their slots inline. The length is part of the type and
// never has to be loaded from shared or dynamically allocated storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RvArray<T, const N: usize>(pub [T; N]);

impl<T, const N: usize> RvArray<T, N> {
    pub fn element_mut(&mut self, index: u64) -> &mut T {
        let i = usize::try_from(index).expect("array index exceeds platform size");
        self.0.get_mut(i).expect("array index out of bounds")
    }
}

impl<T: Clone, const N: usize> RvArray<T, N> {
    pub fn repeat(value: T) -> Self {
        Self(std::array::from_fn(|_| value.clone()))
    }

    pub fn element(&self, index: u64) -> T {
        let i = usize::try_from(index).expect("array index exceeds platform size");
        self.0.get(i).expect("array index out of bounds").clone()
    }
}

impl<T: Clone, const N: usize> RvSequence for RvArray<T, N> {
    type Item = T;

    fn elements(&self) -> impl Iterator<Item = T> + '_ {
        self.0.iter().cloned()
    }
}

impl<T, const N: usize> RvWriteIndex for RvArray<T, N> {
    type Element = T;
    fn update(&mut self, index: u64, edit: impl FnOnce(&mut T)) {
        edit(self.element_mut(index));
    }
}

pub fn rv_array_len<T, const N: usize>(values: RvArray<T, N>) -> u64 {
    values.0.len() as u64
}

pub fn rv_array_get<T: Clone, const N: usize>(values: RvArray<T, N>, index: u64) -> Option<T> {
    values.0.get(usize::try_from(index).ok()?).cloned()
}

// Floating-point operations provided by std or libm.
pub fn rv_sqrt(value: f32) -> f32 {
    value.sqrt()
}

// SPDX-License-Identifier: GPL-3.0-only
// Value operations shared by task-based programs and synchronous modules.
// Keep the seed constant for the lifetime of a process. Hashes are only
// used to select buckets. Never persist them or expose a specific encoding.
pub fn rv_hash_code<T: RvHash>(value: T) -> u64 {
    use std::hash::BuildHasher;
    static STATE: std::sync::LazyLock<std::collections::hash_map::RandomState> =
        std::sync::LazyLock::new(std::collections::hash_map::RandomState::new);
    STATE.hash_one(value)
}

pub fn rv_box<T>(value: T) -> RvBox<T> {
    RvBox::new(value)
}

pub fn rv_unbox<T: Clone>(value: RvBox<T>) -> T {
    Arc::unwrap_or_clone(value.0)
}

impl RvAdd for String {
    #[inline]
    fn rv_add_assign(&mut self, rhs: String) {
        self.push_str(&rhs);
    }
}

pub fn rv_f32_text(value: f32) -> String {
    format!("{:?}", f64::from(value))
}

// Direct reads are also used by embedded and compiled web programs.
// Keep the owning functions for callbacks and computed arguments.
pub struct RvRead;

pub fn rv_byte_at(data: Arc<[u8]>, index: u64) -> u64 {
    RvRead::rv_byte_at(&data, index)
}

pub fn rv_text_byte_at(input: String, index: u64) -> u64 {
    RvRead::rv_text_byte_at(&input, index)
}

impl RvRead {
    #[inline]
    pub fn rv_byte_at(data: &Arc<[u8]>, index: u64) -> u64 {
        Self::byte_at(data, index)
    }

    #[inline]
    pub fn rv_text_byte_at(input: &str, index: u64) -> u64 {
        Self::byte_at(input.as_bytes(), index)
    }

    #[inline]
    pub fn rv_int_text(value: u64) -> String {
        value.to_string()
    }

    #[inline]
    pub fn rv_i64_text(value: i64) -> String {
        value.to_string()
    }

    #[inline]
    pub fn rv_parse_int(input: &str) -> Result<u64, String> {
        input.parse::<u64>().map_err(|e| e.to_string())
    }

    #[inline]
    pub fn rv_parse_i64(input: &str) -> Result<i64, String> {
        input.parse::<i64>().map_err(|e| e.to_string())
    }

    #[inline]
    fn byte_at(data: &[u8], index: u64) -> u64 {
        usize::try_from(index)
            .ok()
            .and_then(|i| data.get(i))
            .map_or(256, |b| u64::from(*b))
    }
}

pub fn rv_int_text(value: u64) -> String {
    RvRead::rv_int_text(value)
}

pub fn rv_i64_text(value: i64) -> String {
    RvRead::rv_i64_text(value)
}

pub fn rv_parse_i64(value: String) -> Result<i64, String> {
    RvRead::rv_parse_i64(&value)
}
pub fn rv_text_join(parts: RvList<String>, separator: String) -> String {
    parts.0.join(&separator)
}
pub fn rv_text_split(text: String, separator: String) -> RvList<String> {
    RvList::new(text.split(&separator).map(str::to_owned).collect())
}
pub fn rv_path(text: String) -> std::path::PathBuf {
    std::path::PathBuf::from(text)
}
pub fn rv_path_text(path: std::path::PathBuf) -> Result<String, String> {
    path.into_os_string()
        .into_string()
        .map_err(|_| "path contains non-UTF-8 bytes".into())
}

pub fn rv_parse_int(text: String) -> Result<u64, String> {
    RvRead::rv_parse_int(&text)
}

pub fn rv_csv_row(cells: RvList<String>) -> String {
    cells
        .elements()
        .map(|s| {
            if s.contains([',', '"', '\r', '\n']) {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}
pub fn rv_json_string(text: String) -> String {
    use std::fmt::Write;
    let mut out = String::from("\"");
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c < ' ' => {
                write!(out, "\\u{:04x}", u32::from(c)).unwrap();
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn rv_text_words(text: String) -> RvList<String> {
    RvList::new(text.split_whitespace().map(str::to_owned).collect())
}

pub fn rv_text_contains(text: String, part: String) -> bool {
    text.contains(&part)
}
pub fn rv_text_replace(text: String, from: String, to: String) -> String {
    text.replace(&from, &to)
}

// Interpolated fields use the same text as the explicit conversion functions.
// In particular f32_text widens before formatting. No Debug dump of arbitrary
// records, paths or byte buffers is implied by placing a value inside braces.
#[diagnostic::on_unimplemented(
    message = "interpolation requires text, a number or a boolean",
    label = "choose a scalar value to display"
)]
pub trait RvTextPart: Sized {
    fn display(self) -> RvTextDisplay;
    fn append_to(self, output: &mut String) {
        use std::fmt::Write;
        write!(output, "{}", self.display()).unwrap();
    }
}

// A concrete type keeps the write! call well-typed even if the field
// doesn't implement RvTextPart. Report one error at the original expression.
pub enum RvTextDisplay {
    Text(String),
    Bool(bool),
    Int(u64),
    Signed(i64),
    Float(f64),
}
impl std::fmt::Display for RvTextDisplay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(s) => std::fmt::Display::fmt(s, f),
            Self::Bool(b) => std::fmt::Display::fmt(b, f),
            Self::Int(n) => std::fmt::Display::fmt(n, f),
            Self::Signed(n) => std::fmt::Display::fmt(n, f),
            // Width alone keeps the default float spelling, including 3.0.
            Self::Float(n) => std::fmt::Debug::fmt(n, f),
        }
    }
}

impl RvTextPart for String {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Text(self) }
    fn append_to(self, output: &mut String) { output.push_str(&self); }
}
impl RvTextPart for u64 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Int(self) }
}
impl RvTextPart for i64 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Signed(self) }
}
impl RvTextPart for u8 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Int(self.into()) }
}
impl RvTextPart for i8 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Signed(self.into()) }
}
impl RvTextPart for u16 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Int(self.into()) }
}
impl RvTextPart for i16 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Signed(self.into()) }
}
impl RvTextPart for u32 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Int(self.into()) }
}
impl RvTextPart for i32 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Signed(self.into()) }
}
impl RvTextPart for bool {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Bool(self) }
}
impl RvTextPart for f32 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Float(self.into()) }
}
impl RvTextPart for f64 {
    fn display(self) -> RvTextDisplay { RvTextDisplay::Float(self) }
}

// UTF-8 whitespace width at a byte offset, or zero for other input.
pub fn rv_whitespace_width(data: Arc<[u8]>, index: u64) -> u64 {
    RvRead::rv_whitespace_width(&data, index)
}

impl RvRead {
    #[inline]
    pub fn rv_whitespace_width(data: &Arc<[u8]>, index: u64) -> u64 {
        let Some(rest) = usize::try_from(index).ok().and_then(|i| data.get(i..)) else {
            return 0;
        };
        let Some(&first) = rest.first() else { return 0 };
        if first < 128 {
            return u64::from(char::from(first).is_whitespace());
        }
        let width = match first {
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf4 => 4,
            _ => return 0,
        };
        let scalar = rest
            .get(..width)
            .and_then(|s| std::str::from_utf8(s).ok())
            .and_then(|s| s.chars().next());
        if scalar.is_some_and(char::is_whitespace) {
            width as u64
        } else {
            0
        }
    }
}

impl<T> RvList<T> {
    pub fn from_vec(values: Vec<T>) -> Self {
        Self(Arc::new(values))
    }

    // SDK adapters use these to pass a snapshot between independent
    // generated runtimes. Each list still detaches on the first write.
    #[doc(hidden)]
    pub fn from_shared(values: Arc<Vec<T>>) -> Self {
        Self(values)
    }

    #[doc(hidden)]
    pub fn into_shared(self) -> Arc<Vec<T>> {
        self.0
    }

    /// Borrow a snapshot for read-only SDK algorithms. Comparing a key
    /// should not require cloning it or its enclosing list.
    pub fn as_slice(&self) -> &[T] {
        self.0.as_slice()
    }
}

impl<T: Clone> RvList<T> {
    /// Recover the host vector. A uniquely owned result reuses its allocation.
    pub fn into_vec(self) -> Vec<T> {
        Arc::unwrap_or_clone(self.0)
    }

    pub fn repeat(value: T, count: u64) -> Self {
        let length = usize::try_from(count).expect("list length exceeds platform size");
        Self::new(vec![value; length])
    }

    /// Validate before copying a shared snapshot. Nested writes copy only
    /// the lists on the path to the selected value.
    pub fn element_mut(&mut self, index: u64) -> &mut T {
        let i = self.edit_index(index, false);
        &mut Arc::make_mut(&mut self.0)[i]
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn new(values: Vec<T>) -> Self {
        Self(Arc::new(values))
    }

    #[inline]
    pub fn element_ref(&self, index: u64) -> &T {
        Self::slice_ref(&self.0, index)
    }

    /// Use the same checked lookup before and after sharing the list.
    #[inline]
    pub fn slice_ref(values: &[T], index: u64) -> &T {
        let i = usize::try_from(index).expect("list index exceeds platform size");
        values.get(i).expect("list index out of bounds")
    }

    pub fn element(&self, index: u64) -> T {
        self.element_ref(index).clone()
    }

    pub fn get_range(self, start: u64, end: Option<u64>, inclusive: bool) -> Option<Self> {
        let bounds = slice_bounds(self.0.len(), start, end, inclusive)?;
        if bounds == (0..self.0.len()) {
            return Some(self);
        }
        Some(Self::from_vec(self.0[bounds].to_vec()))
    }

    pub fn append(&mut self, value: T) {
        Arc::make_mut(&mut self.0).push(value);
    }

    pub fn extend_list(&mut self, source: Self) {
        if source.0.is_empty() {
            return;
        }
        if self.0.is_empty() {
            *self = source;
            return;
        }
        let destination = Arc::make_mut(&mut self.0);
        match Arc::try_unwrap(source.0) {
            Ok(items) => destination.extend(items),
            Err(items) => destination.extend_from_slice(&items),
        }
    }

    pub fn truncate(&mut self, length: u64) {
        let Ok(length) = usize::try_from(length) else {
            return;
        };
        if length >= self.0.len() {
            return;
        }
        if let Some(items) = Arc::get_mut(&mut self.0) {
            items.truncate(length);
        } else {
            self.0 = Arc::new(self.0[..length].to_vec());
        }
    }

    pub fn pop(&mut self) -> Option<T> {
        if self.0.is_empty() {
            return None;
        }
        Arc::make_mut(&mut self.0).pop()
    }

    fn edit_index(&self, index: u64, allow_end: bool) -> usize {
        let i = usize::try_from(index).expect("list index exceeds platform size");
        assert!(
            i < self.len() || (allow_end && i == self.len()),
            "list index out of bounds"
        );
        i
    }

    pub fn insert_at(&mut self, index: u64, value: T) {
        let i = self.edit_index(index, true);
        Arc::make_mut(&mut self.0).insert(i, value);
    }

    pub fn remove_at(&mut self, index: u64) -> T {
        let i = self.edit_index(index, false);
        Arc::make_mut(&mut self.0).remove(i)
    }

    pub fn swap(&mut self, first: u64, second: u64) {
        let first = self.edit_index(first, false);
        let second = self.edit_index(second, false);
        if first != second {
            Arc::make_mut(&mut self.0).swap(first, second);
        }
    }

    pub fn reverse(&mut self) {
        if self.len() > 1 {
            Arc::make_mut(&mut self.0).reverse();
        }
    }

    pub fn swap_remove(&mut self, index: u64) -> T {
        let i = self.edit_index(index, false);
        Arc::make_mut(&mut self.0).swap_remove(i)
    }

    pub fn split_off(&mut self, index: u64) -> Self {
        let i = self.edit_index(index, true);
        if i == self.len() {
            return Self::new(Vec::new());
        }
        if i == 0 {
            return std::mem::replace(self, Self::new(Vec::new()));
        }
        if let Some(items) = Arc::get_mut(&mut self.0) {
            return Self::new(items.split_off(i));
        }
        let tail = Self::new(self.0[i..].to_vec());
        self.0 = Arc::new(self.0[..i].to_vec());
        tail
    }

    pub fn replace_at(&mut self, index: u64, value: T) -> Option<T> {
        let i = usize::try_from(index).ok()?;
        if i >= self.0.len() {
            return None;
        }
        Some(std::mem::replace(&mut Arc::make_mut(&mut self.0)[i], value))
    }

    pub fn elements(&self) -> impl Iterator<Item = T> + '_ {
        self.0.iter().cloned()
    }
}

impl<T: Clone + PartialEq> RvList<T> {
    pub fn dedup(&mut self) {
        if let Some(items) = Arc::get_mut(&mut self.0) {
            items.dedup();
            return;
        }
        // Keep shared storage until the first duplicate. Copy only run leaders.
        let Some(first) = self.0.windows(2).position(|pair| pair[1] == pair[0]) else {
            return;
        };
        let mut kept = self.0[..=first].to_vec();
        for item in &self.0[first + 2..] {
            if Some(item) != kept.last() {
                kept.push(item.clone());
            }
        }
        self.0 = Arc::new(kept);
    }
}

impl<T: Clone> RvSequence for RvList<T> {
    type Item = T;

    fn elements(&self) -> impl Iterator<Item = T> + '_ {
        RvList::elements(self)
    }
}

impl RvSequence for [u8] {
    type Item = u64;

    fn elements(&self) -> impl Iterator<Item = u64> + '_ {
        self.iter().copied().map(u64::from)
    }
}

impl RvSequence for str {
    type Item = String;

    fn elements(&self) -> impl Iterator<Item = String> + '_ {
        self.chars().map(|ch| ch.to_string())
    }

    fn pairs(&self) -> impl Iterator<Item = (u64, String)> + '_ {
        self.char_indices().map(|(byte, ch)| (byte as u64, ch.to_string()))
    }
}

pub fn rv_list_len<T>(values: RvList<T>) -> u64 {
    values.0.len() as u64
}

pub fn rv_list_first<T: Clone>(values: RvList<T>) -> Option<T> {
    RvRead::rv_list_first(&values)
}

impl RvRead {
    #[inline]
    pub fn rv_list_first<T: Clone>(values: &RvList<T>) -> Option<T> {
        values.0.first().cloned()
    }
}

pub fn rv_list_last<T: Clone>(values: RvList<T>) -> Option<T> {
    RvRead::rv_list_last(&values)
}

impl RvRead {
    #[inline]
    pub fn rv_list_last<T: Clone>(values: &RvList<T>) -> Option<T> {
        values.0.last().cloned()
    }
}

pub fn rv_list_contains<T: PartialEq>(values: RvList<T>, value: T) -> bool {
    RvRead::rv_list_contains(&values, &value)
}

impl RvRead {
    #[inline]
    pub fn rv_list_contains<T: PartialEq>(values: &RvList<T>, value: &T) -> bool {
        values.0.contains(value)
    }
}

pub fn rv_list_get<T: Clone>(values: RvList<T>, index: u64) -> Option<T> {
    RvRead::rv_list_get(&values, index)
}

impl RvRead {
    #[inline]
    pub fn rv_list_get<T: Clone>(values: &RvList<T>, index: u64) -> Option<T> {
        usize::try_from(index)
            .ok()
            .and_then(|i| values.0.get(i))
            .cloned()
    }
}

pub fn rv_list_get_range<T: Clone>(
    values: RvList<T>, start: u64, end: Option<u64>, inclusive: bool,
) -> Option<RvList<T>> {
    values.get_range(start, end, inclusive)
}

pub fn rv_array_to_list<T, const N: usize>(values: RvArray<T, N>) -> RvList<T> {
    RvList::from_vec(Vec::from(values.0))
}

// SPDX-License-Identifier: GPL-3.0-only
// Copies and active iterators keep their original tree. A no-op edit on
// shared storage should not copy the whole tree just to report false.
impl<T: Ord> From<std::collections::BTreeSet<T>> for RvSet<T> {
    fn from(values: std::collections::BTreeSet<T>) -> Self {
        Self(Arc::new(values))
    }
}

impl<T: Ord> RvSet<T> {
    pub fn new() -> Self {
        Self(Arc::default())
    }

    pub fn as_set(&self) -> &std::collections::BTreeSet<T> {
        &self.0
    }

    pub fn clear(&mut self) {
        if !self.0.is_empty() {
            *self = Self::new();
        }
    }
}

impl<T: Ord + Clone> RvSet<T> {
    pub fn insert(&mut self, value: T) -> bool {
        if let Some(items) = Arc::get_mut(&mut self.0) {
            return items.insert(value);
        }
        !self.0.contains(&value) && Arc::make_mut(&mut self.0).insert(value)
    }

    pub fn remove(&mut self, value: T) -> bool {
        if let Some(items) = Arc::get_mut(&mut self.0) {
            return items.remove(&value);
        }
        self.0.contains(&value) && Arc::make_mut(&mut self.0).remove(&value)
    }
}

impl<T: Ord + Clone> RvSequence for RvSet<T> {
    type Item = T;

    fn elements(&self) -> impl Iterator<Item = T> + '_ {
        self.0.iter().cloned()
    }
}

pub fn rv_set_from<T: Ord + Clone>(items: RvList<T>) -> RvSet<T> {
    RvSet(Arc::new(
        Arc::unwrap_or_clone(items.0).into_iter().collect(),
    ))
}

pub fn rv_set_values<T: Ord + Clone>(items: RvSet<T>) -> RvList<T> {
    let values = match Arc::try_unwrap(items.0) {
        Ok(tree) => tree.into_iter().collect(),
        Err(tree) => tree.iter().cloned().collect(),
    };
    RvList::new(values)
}

pub fn rv_set_len<T: Ord>(items: RvSet<T>) -> u64 {
    RvRead::rv_set_len(&items)
}

impl RvRead {
    #[inline]
    pub fn rv_set_len<T: Ord>(items: &RvSet<T>) -> u64 {
        items.0.len() as u64
    }
}

pub fn rv_set_contains<T: Ord>(items: RvSet<T>, value: T) -> bool {
    RvRead::rv_set_contains(&items, &value)
}

impl RvRead {
    #[inline]
    pub fn rv_set_contains<T: Ord>(items: &RvSet<T>, value: &T) -> bool {
        items.0.contains(value)
    }
}

pub fn rv_set_is_subset<T: Ord>(items: RvSet<T>, other: RvSet<T>) -> bool {
    items.0.is_subset(&other.0)
}

pub fn rv_set_is_disjoint<T: Ord>(left: RvSet<T>, right: RvSet<T>) -> bool {
    left.0.is_disjoint(&right.0)
}

pub fn rv_set_union<T: Ord + Clone>(left: RvSet<T>, right: RvSet<T>) -> RvSet<T> {
    if left.0.is_empty() {
        return right;
    }
    if right.0.is_empty() || Arc::ptr_eq(&left.0, &right.0) {
        return left;
    }
    RvSet(Arc::new(&*left.0 | &*right.0))
}

pub fn rv_set_intersection<T: Ord + Clone>(left: RvSet<T>, right: RvSet<T>) -> RvSet<T> {
    if left.0.is_empty() || Arc::ptr_eq(&left.0, &right.0) {
        return left;
    }
    if right.0.is_empty() {
        return right;
    }
    RvSet(Arc::new(&*left.0 & &*right.0))
}

pub fn rv_set_difference<T: Ord + Clone>(left: RvSet<T>, right: RvSet<T>) -> RvSet<T> {
    if left.0.is_empty() || right.0.is_empty() {
        return left;
    }
    if Arc::ptr_eq(&left.0, &right.0) {
        return RvSet::new();
    }
    RvSet(Arc::new(&*left.0 - &*right.0))
}

pub fn rv_set_symmetric_difference<T: Ord + Clone>(
    left: RvSet<T>,
    right: RvSet<T>,
) -> RvSet<T> {
    if left.0.is_empty() {
        return right;
    }
    if right.0.is_empty() {
        return left;
    }
    if Arc::ptr_eq(&left.0, &right.0) {
        return RvSet::new();
    }
    RvSet(Arc::new(&*left.0 ^ &*right.0))
}

impl<K: Ord, V> From<std::collections::BTreeMap<K, V>> for RvMap<K, V> {
    fn from(table: std::collections::BTreeMap<K, V>) -> Self {
        Self(Arc::new(table))
    }
}

impl<K: Ord, V> RvMap<K, V> {
    pub fn new() -> Self {
        Self(Arc::new(std::collections::BTreeMap::new()))
    }
    pub fn clear(&mut self) {
        if self.0.is_empty() {
            return;
        }
        if let Some(table) = Arc::get_mut(&mut self.0) {
            table.clear();
        } else {
            *self = Self::new();
        }
    }

    /// Borrow the ordered index without cloning any keys or values.
    pub fn as_map(&self) -> &std::collections::BTreeMap<K, V> {
        &self.0
    }

    pub fn entries(&self) -> impl Iterator<Item = (&K, &V)> {
        self.as_map().iter()
    }
}

impl<K: Ord + Clone, V: Clone> RvMap<K, V> {
    /// Recover the host index. A unique result keeps the existing tree.
    pub fn into_map(self) -> std::collections::BTreeMap<K, V> {
        Arc::unwrap_or_clone(self.0)
    }

    pub fn pairs(&self) -> impl Iterator<Item = (K, V)> + '_ {
        self.entries()
            .map(|(key, value)| (key.clone(), value.clone()))
    }

    pub fn take_key(&mut self, key: K) -> Option<V> {
        if let Some(table) = Arc::get_mut(&mut self.0) {
            return table.remove(&key);
        }
        if !self.0.contains_key(&key) {
            return None;
        }
        Arc::make_mut(&mut self.0).remove(&key)
    }
    pub fn insert(&mut self, key: K, value: V) {
        self.set(key, value);
    }

    pub fn set(&mut self, key: K, value: V) -> Option<V> {
        Arc::make_mut(&mut self.0).insert(key, value)
    }
}

pub fn rv_map_len<K: Ord, V>(values: RvMap<K, V>) -> u64 {
    RvRead::rv_map_len(&values)
}

impl RvRead {
    #[inline]
    pub fn rv_map_len<K: Ord, V>(values: &RvMap<K, V>) -> u64 {
        values.0.len() as u64
    }
}

pub fn rv_map_contains<K: Ord, V>(values: RvMap<K, V>, key: K) -> bool {
    RvRead::rv_map_contains(&values, &key)
}

impl RvRead {
    #[inline]
    pub fn rv_map_contains<K: Ord, V>(values: &RvMap<K, V>, key: &K) -> bool {
        values.0.contains_key(key)
    }
}

pub fn rv_map_get<K: Ord, V: Clone>(values: RvMap<K, V>, key: K) -> Option<V> {
    RvRead::rv_map_get(&values, &key)
}

impl RvRead {
    #[inline]
    pub fn rv_map_get<K: Ord, V: Clone>(values: &RvMap<K, V>, key: &K) -> Option<V> {
        values.0.get(key).cloned()
    }
}

/// Value at the greatest key strictly below the requested upper bound.
pub fn rv_map_get_before<K: Ord, V: Clone>(values: RvMap<K, V>, end: K) -> Option<V> {
    values.0.range(..end).next_back().map(|(_, value)| value.clone())
}

pub fn rv_map_first_key<K: Ord + Clone, V>(values: RvMap<K, V>) -> Option<K> {
    values.0.first_key_value().map(|(key, _)| key.clone())
}

pub fn rv_map_last_key<K: Ord + Clone, V>(values: RvMap<K, V>) -> Option<K> {
    values.0.last_key_value().map(|(key, _)| key.clone())
}

pub fn rv_map_keys<K: Ord + Clone, V>(values: RvMap<K, V>) -> RvList<K> {
    let items = match Arc::try_unwrap(values.0) {
        Ok(table) => table.into_keys().collect(),
        Err(table) => table.keys().cloned().collect(),
    };
    RvList::from_vec(items)
}

pub fn rv_map_values<K: Ord, V: Clone>(values: RvMap<K, V>) -> RvList<V> {
    let items = match Arc::try_unwrap(values.0) {
        Ok(table) => table.into_values().collect(),
        Err(table) => table.values().cloned().collect(),
    };
    RvList::from_vec(items)
}

#[derive(Clone)]
pub struct RvMapKeys<K: Ord, V>(RvMap<K, V>);

pub fn rv_map_iter_keys<K: Ord, V>(table: RvMap<K, V>) -> RvMapKeys<K, V> {
    RvMapKeys(table)
}

impl<K: Ord + Clone, V> RvSequence for RvMapKeys<K, V> {
    type Item = K;

    fn elements(&self) -> impl Iterator<Item = K> + '_ {
        self.0.entries().map(|(key, _)| key.clone())
    }
}

#[derive(Clone)]
pub struct RvMapValues<K: Ord, V>(RvMap<K, V>);

pub fn rv_map_iter_values<K: Ord, V>(table: RvMap<K, V>) -> RvMapValues<K, V> {
    RvMapValues(table)
}

impl<K: Ord, V: Clone> RvSequence for RvMapValues<K, V> {
    type Item = V;

    fn elements(&self) -> impl Iterator<Item = V> + '_ {
        self.0.entries().map(|(_, value)| value.clone())
    }
}

// Half-open bounds after converting the optional inclusive end.
pub fn slice_bounds(
    len: usize,
    start: u64,
    end: Option<u64>,
    inclusive: bool,
) -> Option<std::ops::Range<usize>> {
    let first = usize::try_from(start).ok()?;
    let last = match (end, inclusive) {
        (Some(index), true) => usize::try_from(index).ok()?.checked_add(1)?,
        (Some(index), false) => usize::try_from(index).ok()?,
        (None, false) => len,
        (None, true) => return None,
    };
    (first <= last && last <= len).then_some(first..last)
}

pub trait RvSlice: Sized {
    const RANGE_ERROR: &'static str;

    fn get_range(self, start: u64, end: Option<u64>, inclusive: bool) -> Option<Self>;

    fn slice(self, start: u64, end: Option<u64>, inclusive: bool) -> Self {
        self.get_range(start, end, inclusive)
            .expect(Self::RANGE_ERROR)
    }
}

impl<T: Clone> RvSlice for RvList<T> {
    const RANGE_ERROR: &'static str = "list range out of bounds";

    fn get_range(self, start: u64, end: Option<u64>, inclusive: bool) -> Option<Self> {
        RvList::get_range(self, start, end, inclusive)
    }
}

impl RvRead {
    #[inline]
    pub fn rv_text_slice(text: &str, start: u64, end: Option<u64>, inclusive: bool) -> String {
        slice_bounds(text.len(), start, end, inclusive)
            .and_then(|bounds| text.get(bounds))
            .expect(String::RANGE_ERROR)
            .to_owned()
    }
}

impl RvSlice for String {
    const RANGE_ERROR: &'static str = "text range out of bounds or off a UTF-8 boundary";

    fn get_range(self, start: u64, end: Option<u64>, inclusive: bool) -> Option<Self> {
        let bounds = slice_bounds(self.len(), start, end, inclusive)?;
        if bounds == (0..self.len()) {
            return Some(self);
        }
        self.get(bounds).map(str::to_owned)
    }
}

impl RvSlice for Arc<[u8]> {
    const RANGE_ERROR: &'static str = "byte range out of bounds";

    fn get_range(self, start: u64, end: Option<u64>, inclusive: bool) -> Option<Self> {
        let bounds = slice_bounds(self.len(), start, end, inclusive)?;
        if bounds == (0..self.len()) {
            return Some(self);
        }
        Some(Arc::from(&self[bounds]))
    }
}

pub trait RvByteIndex {
    fn element(&self, index: u64) -> u64;
}

impl RvByteIndex for [u8] {
    fn element(&self, index: u64) -> u64 {
        u64::from(self[usize::try_from(index).expect("byte index exceeds platform size")])
    }
}

impl<T: Clone> RvWriteIndex for RvList<T> {
    type Element = T;
    fn update(&mut self, index: u64, edit: impl FnOnce(&mut T)) {
        edit(self.element_mut(index));
    }
}

// Byte expressions use int. Widen one slot for compound arithmetic and
// narrow only the final result, after evaluating the right side once.
impl RvWriteIndex for Arc<[u8]> {
    type Element = u64;
    fn update(&mut self, index: u64, edit: impl FnOnce(&mut u64)) {
        let i = usize::try_from(index).expect("byte index exceeds platform size");
        let mut value = u64::from(*self.get(i).expect("byte index out of bounds"));
        edit(&mut value);
        let next = u8::try_from(value).expect("byte value outside 0..=255");
        if next != self[i] {
            Arc::make_mut(self)[i] = next;
        }
    }
}

pub fn try_replace_byte(data: &mut Arc<[u8]>, index: u64, value: u64) -> Option<u64> {
    let i = usize::try_from(index).ok()?;
    let next = u8::try_from(value).ok()?;
    let old = *data.get(i)?;
    if old != next {
        Arc::make_mut(data)[i] = next;
    }
    Some(u64::from(old))
}

pub fn try_push_codepoint(text: &mut String, value: u64) -> bool {
    let Some(ch) = u32::try_from(value).ok().and_then(char::from_u32) else {
        return false;
    };
    text.push(ch);
    true
}

impl<T: Clone + Ord> RvList<T> {
    pub fn sort_unstable(&mut self) {
        if self.0.len() > 1 {
            Arc::make_mut(&mut self.0).sort_unstable();
        }
    }

    pub fn sort(&mut self) {
        if self.0.len() > 1 {
            Arc::make_mut(&mut self.0).sort();
        }
    }
}

pub fn rv_list_is_sorted<T: Ord>(values: RvList<T>) -> bool {
    values.0.is_sorted()
}

pub fn rv_sort_keys<T: Clone, K: Ord>(
    list: RvList<T>,
    key: impl Fn(T) -> K,
) -> RvList<T> {
    let mut keyed = Vec::with_capacity(list.0.len());
    for item in list.elements() {
        let k = key(item.clone());
        keyed.push((k, item));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    RvList::new(keyed.into_iter().map(|(_, v)| v).collect())
}

pub fn rv_sort_keys_limit<T: Clone, K: Ord>(
    list: RvList<T>,
    key: impl Fn(T) -> K,
    limit: u64,
) -> RvList<T> {
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    if limit >= list.len() {
        return rv_sort_keys(list, key);
    }

    // The largest (key, index) is the first candidate to evict. The index
    // keeps earlier input elements ahead of later ones when keys tie.
    let mut best = std::collections::BinaryHeap::with_capacity(limit);
    for (index, item) in list.elements().enumerate() {
        let entry = (key(item), index);
        if best.len() < limit {
            best.push(entry);
        } else if best.peek().is_some_and(|worst| entry < *worst) {
            *best.peek_mut().unwrap() = entry;
        }
    }
    let items = best
        .into_sorted_vec()
        .into_iter()
        .map(|(_, index)| list.0[index].clone())
        .collect();
    RvList::from_vec(items)
}

/// Stable bottom-up merge sort. Evaluate the RustV callback in order, without
/// blocking the executor or requiring a nested runtime. Reorder only indices
/// until the last pass so large items stay in the source list.
pub fn rv_sort_with<T: Clone>(
    values: RvList<T>,
    before: impl Fn(T, T) -> bool,
) -> RvList<T> {
    let n = values.len();
    if n < 2 {
        return values;
    }
    let mut indices = (0..n).collect::<Vec<_>>();
    let mut merged = Vec::with_capacity(n);
    let mut width = 1usize;
    while width < n {
        merged.clear();
        for run in indices.chunks(width.saturating_mul(2)) {
            let (left, right) = run.split_at(width.min(run.len()));
            let (mut i, mut j) = (0, 0);
            while i < left.len() && j < right.len() {
                let (a, b) = (left[i], right[j]);
                if before(values.0[b].clone(), values.0[a].clone()) {
                    merged.push(b);
                    j += 1;
                } else {
                    merged.push(a);
                    i += 1;
                }
            }
            merged.extend_from_slice(&left[i..]);
            merged.extend_from_slice(&right[j..]);
        }
        std::mem::swap(&mut indices, &mut merged);
        width = width.saturating_mul(2);
    }
    RvList::new(indices.into_iter().map(|i| values.0[i].clone()).collect())
}

pub fn rv_print(text: String) { println!("{text}"); }

pub fn rv_stderr(text: String) { eprintln!("{text}"); }

}
pub use self::__rustv_prelude::*;

mod rustv_modules {
pub mod math {
// SPDX-License-Identifier: GPL-3.0-only
// Panic boundary for the scalar math module.

pub(crate) mod host {
    // Report the original floating-point bounds when a clamp range is invalid.
    pub(crate) fn rv_invalid_bounds(lower: f64, upper: f64) -> f64 {
        panic!("invalid clamp bounds: {:?}..{:?}", lower, upper)
    }
}

use super::super::{rustv_modules, rv_option_unwrap_or, rv_to_i64, rv_to_int, rv_to_u32, RvAdd, RvInteger};
mod source_0 { use super::*;
#[inline] pub fn rv__bit_width<rv_T: Clone + RvInteger>(p_value: rv_T) -> u64 {
let p_zero = (Clone::clone(&p_value) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_value)))));
let p_one = (!RvInteger::bits(RvInteger::rv_shift_left((!RvInteger::bits(Clone::clone(&p_zero))),1u64)));
let p_eight = RvInteger::rv_shift_left(RvInteger::rv_shift_left(Clone::clone(&p_one),4u64),4u64);
if (p_eight == p_zero) {
return 8u64;
}
let p_sixteen = RvInteger::rv_shift_left(Clone::clone(&p_eight),8u64);
if (p_sixteen == p_zero) {
return 16u64;
}
let p_thirty_two = RvInteger::rv_shift_left(Clone::clone(&p_sixteen),16u64);
if (p_thirty_two == p_zero) {
return 32u64;
}
64u64
}
#[inline] pub fn rv__word_bits<rv_T: Clone + RvInteger>(p_value: rv_T,p_width: u64) -> u64 {
if (Clone::clone(&p_value) < (Clone::clone(&p_value) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_value)))))) {
let p_mask = RvInteger::rv_shift_right((!RvInteger::bits(0u64)),(64u64 - p_width));
return (p_mask ^ RvInteger::bits(rv_option_unwrap_or(rv_to_int((!RvInteger::bits(Clone::clone(&p_value)))),0u64)));
}
rv_option_unwrap_or(rv_to_int(p_value),0u64)
}
#[inline] pub fn rv_bits(p_value: f32) -> u64 {
rv_option_unwrap_or(::core::option::Option::Some(<u64>::from(u32::from_ne_bytes((p_value).to_ne_bytes()))),0u64)
}
#[inline] pub fn rv_from_bits(p_bits: u64) -> f32 {
let p_word = rv_option_unwrap_or(rv_to_u32((p_bits & RvInteger::bits(4294967295u64))),0u32);
f32::from_ne_bytes((Clone::clone(&p_word)).to_ne_bytes())
}
#[inline] pub fn rv_bits64(p_value: f64) -> u64 {
u64::from_ne_bytes((p_value).to_ne_bytes())
}
#[inline] pub fn rv_from_bits64(p_bits: u64) -> f64 {
f64::from_ne_bytes((p_bits).to_ne_bytes())
}
#[inline] pub fn rv_i64_bits(p_value: i64) -> u64 {
u64::from_ne_bytes((p_value).to_ne_bytes())
}
#[inline] pub fn rv_i64_from_bits(p_bits: u64) -> i64 {
i64::from_ne_bytes((p_bits).to_ne_bytes())
}
#[inline] pub fn rv__ones(p_value: u64) -> u64 {
let mut p_word = (p_value - (RvInteger::rv_shift_right(p_value,1u64) & RvInteger::bits(6148914691236517205u64)));
p_word = RvAdd::rv_plus((p_word & RvInteger::bits(3689348814741910323u64)),(RvInteger::rv_shift_right(p_word,2u64) & RvInteger::bits(3689348814741910323u64)));
p_word = (RvAdd::rv_plus(p_word,RvInteger::rv_shift_right(p_word,4u64)) & RvInteger::bits(1085102592571150095u64));
{let rhs = RvInteger::rv_shift_right(p_word,8u64); RvAdd::rv_add_assign(&mut p_word, rhs);}
{let rhs = RvInteger::rv_shift_right(p_word,16u64); RvAdd::rv_add_assign(&mut p_word, rhs);}
{let rhs = RvInteger::rv_shift_right(p_word,32u64); RvAdd::rv_add_assign(&mut p_word, rhs);}
(p_word & RvInteger::bits(255u64))
}
#[inline] pub fn rv_count_ones<rv_T: Clone + RvInteger>(p_value: rv_T) -> u64 {
rv__ones(rv__word_bits(Clone::clone(&p_value),rv__bit_width(p_value)))
}
#[inline] pub fn rv_leading_zeros<rv_T: Clone + RvInteger>(p_value: rv_T) -> u64 {
let p_width = rv__bit_width(Clone::clone(&p_value));
if (Clone::clone(&p_value) == (Clone::clone(&p_value) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_value)))))) {
return p_width;
}
let mut p_word = rv__word_bits(Clone::clone(&p_value),p_width);
{let rhs = RvInteger::rv_shift_right(p_word,1u64); RvInteger::rv_or_assign(&mut p_word, rhs);}
{let rhs = RvInteger::rv_shift_right(p_word,2u64); RvInteger::rv_or_assign(&mut p_word, rhs);}
{let rhs = RvInteger::rv_shift_right(p_word,4u64); RvInteger::rv_or_assign(&mut p_word, rhs);}
{let rhs = RvInteger::rv_shift_right(p_word,8u64); RvInteger::rv_or_assign(&mut p_word, rhs);}
{let rhs = RvInteger::rv_shift_right(p_word,16u64); RvInteger::rv_or_assign(&mut p_word, rhs);}
{let rhs = RvInteger::rv_shift_right(p_word,32u64); RvInteger::rv_or_assign(&mut p_word, rhs);}
(p_width - rv__ones(p_word))
}
#[inline] pub fn rv_trailing_zeros<rv_T: Clone + RvInteger>(p_value: rv_T) -> u64 {
let p_width = rv__bit_width(Clone::clone(&p_value));
let p_word = rv__word_bits(Clone::clone(&p_value),p_width);
if (p_word == 0u64) {
return p_width;
}
rv__ones(((p_word - 1u64) & RvInteger::bits((!RvInteger::bits(p_word)))))
}
#[inline] pub fn rv__exchange<rv_T: Clone + RvInteger>(p_value: rv_T,p_width: u64,p_step: u64) -> rv_T {
let p_zero = (Clone::clone(&p_value) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_value)))));
let mut p_mask = (!RvInteger::bits(RvInteger::rv_shift_left((!RvInteger::bits(Clone::clone(&p_zero))),p_step)));
let mut p_distance = RvAdd::rv_plus(p_step,p_step);
while (p_distance < p_width) {
{let rhs = RvInteger::rv_shift_left(Clone::clone(&p_mask),p_distance); RvInteger::rv_or_assign(&mut p_mask, rhs);}
{let rhs = p_distance; RvAdd::rv_add_assign(&mut p_distance, rhs);}
}
((RvInteger::rv_shift_right(Clone::clone(&p_value),p_step) & RvInteger::bits(Clone::clone(&p_mask))) | RvInteger::bits(RvInteger::rv_shift_left((Clone::clone(&p_value) & RvInteger::bits(Clone::clone(&p_mask))),p_step)))
}
#[inline] pub fn rv_swap_bytes64<rv_T: Clone + RvInteger>(p_bits: rv_T) -> rv_T {
let p_width = rv__bit_width(Clone::clone(&p_bits));
if (p_width == 8u64) {
return p_bits;
}
let p_pairs = rv__exchange(Clone::clone(&p_bits),p_width,8u64);
if (p_width == 16u64) {
return p_pairs;
}
let p_halves = rv__exchange(Clone::clone(&p_pairs),p_width,16u64);
if (p_width == 32u64) {
return p_halves;
}
rv__exchange(p_halves,p_width,32u64)
}
#[inline] pub fn rv_reverse_bits<rv_T: Clone + RvInteger>(p_value: rv_T) -> rv_T {
let p_width = rv__bit_width(Clone::clone(&p_value));
let p_pairs = rv__exchange(Clone::clone(&p_value),p_width,1u64);
let p_fours = rv__exchange(Clone::clone(&p_pairs),p_width,2u64);
rv_swap_bytes64(rv__exchange(p_fours,p_width,4u64))
}
#[inline] pub fn rv__checked<rv_T: Clone + RvInteger>(p_pair: (rv_T,bool,)) -> Option<rv_T> {
if p_pair.1 {
Option::None
}
else {
Option::Some(Clone::clone(&p_pair.0))
}
}
#[inline] pub fn rv_checked_add<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> Option<rv_T> {
rv__checked(rustv_modules::math::rv_overflowing_add(p_a,p_b))
}
#[inline] pub fn rv_checked_sub<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> Option<rv_T> {
rv__checked(rustv_modules::math::rv_overflowing_sub(p_a,p_b))
}
#[inline] pub fn rv_checked_mul<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> Option<rv_T> {
rv__checked(rustv_modules::math::rv_overflowing_mul(p_a,p_b))
}
#[inline] pub fn rv_wrapping_add<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> rv_T {
let p_zero = (Clone::clone(&p_a) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_a)))));
let p_one = (!RvInteger::bits(RvInteger::rv_shift_left((!RvInteger::bits(Clone::clone(&p_zero))),1u64)));
let p_high = RvAdd::rv_plus(RvAdd::rv_plus(RvInteger::rv_shift_right(Clone::clone(&p_a),1u64),RvInteger::rv_shift_right(Clone::clone(&p_b),1u64)),((Clone::clone(&p_a) & RvInteger::bits(Clone::clone(&p_b))) & RvInteger::bits(Clone::clone(&p_one))));
(RvInteger::rv_shift_left(Clone::clone(&p_high),1u64) | RvInteger::bits(((Clone::clone(&p_a) ^ RvInteger::bits(Clone::clone(&p_b))) & RvInteger::bits(Clone::clone(&p_one)))))
}
#[inline] pub fn rv_wrapping_sub<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> rv_T {
let p_zero = (Clone::clone(&p_a) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_a)))));
let p_one = (!RvInteger::bits(RvInteger::rv_shift_left((!RvInteger::bits(Clone::clone(&p_zero))),1u64)));
let p_high = RvAdd::rv_plus(RvAdd::rv_plus(RvInteger::rv_shift_right(Clone::clone(&p_a),1u64),RvInteger::rv_shift_right((!RvInteger::bits(Clone::clone(&p_b))),1u64)),((Clone::clone(&p_a) | RvInteger::bits((!RvInteger::bits(Clone::clone(&p_b))))) & RvInteger::bits(Clone::clone(&p_one))));
(RvInteger::rv_shift_left(Clone::clone(&p_high),1u64) | RvInteger::bits(((Clone::clone(&p_a) ^ RvInteger::bits(Clone::clone(&p_b))) & RvInteger::bits(Clone::clone(&p_one)))))
}
#[inline] pub fn rv_overflowing_add<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> (rv_T,bool,) {
let p_zero = (Clone::clone(&p_a) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_a)))));
let p_sum = rv_wrapping_add(Clone::clone(&p_a),Clone::clone(&p_b));
let p_overflow = (if ((!RvInteger::bits(Clone::clone(&p_zero))) < Clone::clone(&p_zero)) {
(((Clone::clone(&p_a) ^ RvInteger::bits(Clone::clone(&p_sum))) & RvInteger::bits((Clone::clone(&p_b) ^ RvInteger::bits(Clone::clone(&p_sum))))) < Clone::clone(&p_zero))
}
else {
(p_sum < p_a)
}
);
(p_sum,p_overflow,)
}
#[inline] pub fn rv_overflowing_sub<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> (rv_T,bool,) {
let p_zero = (Clone::clone(&p_a) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_a)))));
let p_diff = rv_wrapping_sub(Clone::clone(&p_a),Clone::clone(&p_b));
let p_overflow = (if ((!RvInteger::bits(Clone::clone(&p_zero))) < Clone::clone(&p_zero)) {
(((Clone::clone(&p_a) ^ RvInteger::bits(Clone::clone(&p_diff))) & RvInteger::bits((Clone::clone(&p_a) ^ RvInteger::bits(Clone::clone(&p_b))))) < Clone::clone(&p_zero))
}
else {
(p_a < p_b)
}
);
(p_diff,p_overflow,)
}
#[inline] pub fn rv_wrapping_mul<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> rv_T {
let p_zero = (Clone::clone(&p_a) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_a)))));
let p_one = (!RvInteger::bits(RvInteger::rv_shift_left((!RvInteger::bits(Clone::clone(&p_zero))),1u64)));
let p_half = RvInteger::rv_shift_right(rv__bit_width(Clone::clone(&p_a)),1u64);
let p_mask = (!RvInteger::bits(RvInteger::rv_shift_left((!RvInteger::bits(Clone::clone(&p_zero))),p_half)));
let p_x = (Clone::clone(&p_a) & RvInteger::bits(Clone::clone(&p_mask)));
let p_y = (Clone::clone(&p_b) & RvInteger::bits(Clone::clone(&p_mask)));
let p_low = (if ((!RvInteger::bits(Clone::clone(&p_zero))) > Clone::clone(&p_zero)) {
(Clone::clone(&p_x) * Clone::clone(&p_y))
}
else {
let p_upper = (Clone::clone(&p_x) * RvInteger::rv_shift_right(Clone::clone(&p_y),1u64));
if ((Clone::clone(&p_y) & RvInteger::bits(Clone::clone(&p_one))) == Clone::clone(&p_zero)) {
RvInteger::rv_shift_left(Clone::clone(&p_upper),1u64)
}
else {
(RvInteger::rv_shift_left(RvAdd::rv_plus(Clone::clone(&p_upper),RvInteger::rv_shift_right(Clone::clone(&p_x),1u64)),1u64) | RvInteger::bits((Clone::clone(&p_x) & RvInteger::bits(Clone::clone(&p_one)))))
}
}
);
let p_high = RvAdd::rv_plus(RvAdd::rv_plus(RvInteger::rv_shift_right(Clone::clone(&p_low),p_half),((RvInteger::rv_shift_right(Clone::clone(&p_a),p_half) * Clone::clone(&p_y)) & RvInteger::bits(Clone::clone(&p_mask)))),((RvInteger::rv_shift_right(Clone::clone(&p_b),p_half) * Clone::clone(&p_x)) & RvInteger::bits(Clone::clone(&p_mask))));
((Clone::clone(&p_low) & RvInteger::bits(Clone::clone(&p_mask))) | RvInteger::bits(RvInteger::rv_shift_left(Clone::clone(&p_high),p_half)))
}
#[inline] pub fn rv_overflowing_mul<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> (rv_T,bool,) {
let p_zero = (Clone::clone(&p_a) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_a)))));
if (p_b == p_zero) {
return (p_zero,false,);
}
let p_product = rv_wrapping_mul(Clone::clone(&p_a),Clone::clone(&p_b));
if (!{ let operand: bool = rv__divides(Clone::clone(&p_product),Clone::clone(&p_b)); operand }) {
return (p_product,true,);
}
(Clone::clone(&p_product),((Clone::clone(&p_product) / Clone::clone(&p_b)) != Clone::clone(&p_a)),)
}
#[inline] pub fn rv__saturate<rv_T: Clone + RvInteger>(p_pair: (rv_T,bool,),p_low: bool,p_width: u64) -> rv_T {
if (!{ let operand: bool = p_pair.1; operand }) {
return Clone::clone(&p_pair.0);
}
let p_zero = (Clone::clone(&p_pair.0) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_pair.0)))));
let p_last = (p_width - 1u64);
let p_least = (if ((!RvInteger::bits(Clone::clone(&p_zero))) < Clone::clone(&p_zero)) {
RvInteger::rv_shift_left((!RvInteger::bits(Clone::clone(&p_zero))),p_last)
}
else {
Clone::clone(&p_zero)
}
);
if p_low {
Clone::clone(&p_least)
}
else {
(!RvInteger::bits(Clone::clone(&p_least)))
}
}
#[inline] pub fn rv_saturating_add<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> rv_T {
let p_zero = (Clone::clone(&p_a) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_a)))));
rv__saturate(rustv_modules::math::rv_overflowing_add(Clone::clone(&p_a),Clone::clone(&p_b)),(p_a < p_zero),rv__bit_width(Clone::clone(&p_zero)))
}
#[inline] pub fn rv_saturating_sub<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> rv_T {
rv__saturate(rustv_modules::math::rv_overflowing_sub(Clone::clone(&p_a),Clone::clone(&p_b)),(p_a < p_b),rv__bit_width(Clone::clone(&p_a)))
}
#[inline] pub fn rv_saturating_mul<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> rv_T {
let p_zero = (Clone::clone(&p_a) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_a)))));
rv__saturate(rustv_modules::math::rv_overflowing_mul(Clone::clone(&p_a),Clone::clone(&p_b)),((Clone::clone(&p_a) ^ RvInteger::bits(Clone::clone(&p_b))) < Clone::clone(&p_zero)),rv__bit_width(Clone::clone(&p_zero)))
}
#[inline] pub fn rv__divides<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> bool {
let p_zero = (Clone::clone(&p_a) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_a)))));
if (p_b == p_zero) {
return false;
}
if ((p_a >= p_zero) || (Clone::clone(&p_b) != (!RvInteger::bits(Clone::clone(&p_zero))))) {
return true;
}
return (RvInteger::rv_shift_left(Clone::clone(&p_a),1u64) != Clone::clone(&p_zero));
}
#[inline] pub fn rv_checked_div<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> Option<rv_T> {
if rv__divides(Clone::clone(&p_a),Clone::clone(&p_b)) {
Option::Some((Clone::clone(&p_a) / Clone::clone(&p_b)))
}
else {
Option::None
}
}
#[inline] pub fn rv_checked_rem<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> Option<rv_T> {
if rv__divides(Clone::clone(&p_a),Clone::clone(&p_b)) {
Option::Some((Clone::clone(&p_a) % Clone::clone(&p_b)))
}
else {
Option::None
}
}
#[inline] pub fn rv_checked_div_euclid<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> Option<rv_T> {
if (!{ let operand: bool = rv__divides(Clone::clone(&p_a),Clone::clone(&p_b)); operand }) {
return Option::None;
}
let p_zero = (Clone::clone(&p_a) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_a)))));
let p_q = (Clone::clone(&p_a) / Clone::clone(&p_b));
if ((Clone::clone(&p_a) % Clone::clone(&p_b)) >= Clone::clone(&p_zero)) {
return Option::Some(p_q);
}
let p_one = (!RvInteger::bits(RvInteger::rv_shift_left((!RvInteger::bits(Clone::clone(&p_zero))),1u64)));
Option::Some((if (p_b < p_zero) {
RvAdd::rv_plus(Clone::clone(&p_q),Clone::clone(&p_one))
}
else {
(Clone::clone(&p_q) - Clone::clone(&p_one))
}
))
}
#[inline] pub fn rv_checked_rem_euclid<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> Option<rv_T> {
if (!{ let operand: bool = rv__divides(Clone::clone(&p_a),Clone::clone(&p_b)); operand }) {
return Option::None;
}
let p_zero = (Clone::clone(&p_a) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_a)))));
let p_r = (Clone::clone(&p_a) % Clone::clone(&p_b));
if (p_r >= p_zero) {
return Option::Some(p_r);
}
Option::Some((if (p_b < p_zero) {
(Clone::clone(&p_r) - Clone::clone(&p_b))
}
else {
RvAdd::rv_plus(Clone::clone(&p_r),Clone::clone(&p_b))
}
))
}
#[inline] pub fn rv_abs_diff<rv_T: Clone + RvInteger>(p_a: rv_T,p_b: rv_T) -> u64 {
let (p_high,p_low,) = ((if (p_a >= p_b) {
(Clone::clone(&p_a),Clone::clone(&p_b),)
}
else {
(Clone::clone(&p_b),Clone::clone(&p_a),)
}
));
let p_zero = (Clone::clone(&p_a) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_a)))));
if ((p_high >= p_zero) && (p_low < p_zero)) {
return RvAdd::rv_plus(RvAdd::rv_plus(rv_option_unwrap_or(rv_to_int(Clone::clone(&p_high)),0u64),rv_option_unwrap_or(rv_to_int((!RvInteger::bits(Clone::clone(&p_low)))),0u64)),1u64);
}
rv_option_unwrap_or(rv_to_int((p_high - p_low)),0u64)
}
#[inline] pub fn rv_checked_shl<rv_T: Clone + RvInteger>(p_value: rv_T,p_count: u64) -> Option<rv_T> {
if (p_count < rv__bit_width(Clone::clone(&p_value))) {
Option::Some(RvInteger::rv_shift_left(Clone::clone(&p_value),p_count))
}
else {
Option::None
}
}
#[inline] pub fn rv_checked_shr<rv_T: Clone + RvInteger>(p_value: rv_T,p_count: u64) -> Option<rv_T> {
if (p_count < rv__bit_width(Clone::clone(&p_value))) {
Option::Some(RvInteger::rv_shift_right(Clone::clone(&p_value),p_count))
}
else {
Option::None
}
}
#[inline] pub fn rv_count_zeros<rv_T: Clone + RvInteger>(p_value: rv_T) -> u64 {
rustv_modules::math::rv_count_ones((!RvInteger::bits(Clone::clone(&p_value))))
}
#[inline] pub fn rv_rotate_left<rv_T: Clone + RvInteger>(p_value: rv_T,p_count: u64) -> rv_T {
let p_zero = (Clone::clone(&p_value) & RvInteger::bits((!RvInteger::bits(Clone::clone(&p_value)))));
let p_width = rv__bit_width(Clone::clone(&p_zero));
let p_n = (p_count % p_width);
if (p_n == 0u64) {
return p_value;
}
let p_mask = (!RvInteger::bits(RvInteger::rv_shift_left((!RvInteger::bits(Clone::clone(&p_zero))),p_n)));
(RvInteger::rv_shift_left(Clone::clone(&p_value),p_n) | RvInteger::bits((RvInteger::rv_shift_right(Clone::clone(&p_value),(p_width - p_n)) & RvInteger::bits(Clone::clone(&p_mask)))))
}
#[inline] pub fn rv_rotate_right<rv_T: Clone + RvInteger>(p_value: rv_T,p_count: u64) -> rv_T {
let p_width = rv__bit_width(Clone::clone(&p_value));
rustv_modules::math::rv_rotate_left(Clone::clone(&p_value),(p_width - (p_count % p_width)))
}
#[inline] pub fn rv_add_i64(p_a: i64,p_b: i64) -> Option<i64> {
rustv_modules::math::rv_checked_add(p_a,p_b)
}
#[inline] pub fn rv_sub_i64(p_a: i64,p_b: i64) -> Option<i64> {
rustv_modules::math::rv_checked_sub(p_a,p_b)
}
#[inline] pub fn rv_mul_i64(p_a: i64,p_b: i64) -> Option<i64> {
rustv_modules::math::rv_checked_mul(p_a,p_b)
}
#[inline] pub fn rv_div_i64(p_a: i64,p_b: i64) -> Option<i64> {
rustv_modules::math::rv_checked_div(p_a,p_b)
}
#[inline] pub fn rv_rem_i64(p_a: i64,p_b: i64) -> Option<i64> {
rustv_modules::math::rv_checked_rem(p_a,p_b)
}
#[inline] pub fn rv_div_euclid_i64(p_a: i64,p_b: i64) -> Option<i64> {
rustv_modules::math::rv_checked_div_euclid(p_a,p_b)
}
#[inline] pub fn rv_rem_euclid_i64(p_a: i64,p_b: i64) -> Option<i64> {
rustv_modules::math::rv_checked_rem_euclid(p_a,p_b)
}
#[inline] pub fn rv_magnitude(p_value: i64) -> u64 {
let p_word = rustv_modules::math::rv_i64_bits(p_value);
if (p_value < 0i64) {
RvAdd::rv_plus((!RvInteger::bits(p_word)),1u64)
}
else {
p_word
}
}
#[inline] pub fn rv_floor_multiple_i64(p_value: i64,p_step: i64) -> Option<i64> {
if (p_step <= 0i64) {
return Option::None;
}
if let Option::Some(p_offset) = (rustv_modules::math::rv_checked_rem_euclid(p_value,p_step)) {
return rustv_modules::math::rv_checked_sub(p_value,p_offset);
}
Option::None
}
#[inline] pub fn rv_swap_bytes16(p_bits: u64) -> u64 {
(RvInteger::rv_shift_left((p_bits & RvInteger::bits(255u64)),8u64) | RvInteger::bits((RvInteger::rv_shift_right(p_bits,8u64) & RvInteger::bits(255u64))))
}
#[inline] pub fn rv_swap_bytes32(p_bits: u64) -> u64 {
(RvInteger::rv_shift_left(rv_swap_bytes16(p_bits),16u64) | RvInteger::bits(rv_swap_bytes16(RvInteger::rv_shift_right(p_bits,16u64))))
}
#[inline] pub fn rv_isqrt(p_value: u64) -> u64 {
if (p_value < 2u64) {
return p_value;
}
let mut p_root = RvInteger::rv_shift_left(1u64,RvInteger::rv_shift_right((65u64 - rustv_modules::math::rv_leading_zeros(p_value)),1u64));
loop {
let p_next = RvInteger::rv_shift_right(RvAdd::rv_plus(p_root,(p_value / p_root)),1u64);
if (p_next >= p_root) {
return p_root;
}
p_root = p_next;
}
}
#[inline] pub fn rv_mul_high(p_x: u64,p_y: u64) -> u64 {
let p_a = RvInteger::rv_shift_right(p_x,32u64);
let p_b = (p_x & RvInteger::bits(4294967295u64));
let p_c = RvInteger::rv_shift_right(p_y,32u64);
let p_d = (p_y & RvInteger::bits(4294967295u64));
let p_middle = RvAdd::rv_plus((p_a * p_d),RvInteger::rv_shift_right((p_b * p_d),32u64));
let p_carry = RvInteger::rv_shift_right(RvAdd::rv_plus((p_middle & RvInteger::bits(4294967295u64)),(p_b * p_c)),32u64);
RvAdd::rv_plus(RvAdd::rv_plus((p_a * p_c),RvInteger::rv_shift_right(p_middle,32u64)),p_carry)
}
#[inline] pub fn rv_mul_div(p_value: u64,p_multiplier: u64,p_divisor: u64) -> Option<u64> {
if (p_divisor == 0u64) {
return Option::None;
}
let mut p_high = rv_mul_high(p_value,p_multiplier);
if (p_high >= p_divisor) {
return Option::None;
}
let mut p_low = rustv_modules::math::rv_wrapping_mul(p_value,p_multiplier);
if (p_high == 0u64) {
return Option::Some((Clone::clone(&p_low) / p_divisor));
}
for _ in RvInteger::rv_range(0u64, 64u64) {
let p_carry = RvInteger::rv_shift_right(p_high,63u64);
p_high = (RvInteger::rv_shift_left(p_high,1u64) | RvInteger::bits(RvInteger::rv_shift_right(Clone::clone(&p_low),63u64)));
p_low = RvInteger::rv_shift_left(Clone::clone(&p_low),1u64);
if ((p_carry != 0u64) || (p_high >= p_divisor)) {
p_high = rustv_modules::math::rv_wrapping_sub(p_high,p_divisor);
{let rhs = 1u64; RvAdd::rv_add_assign(&mut p_low, rhs);}
}
}
Option::Some(p_low)
}
#[inline] pub fn rv_hypot_int(p_x: u64,p_y: u64) -> Option<u64> {
let (p_low,p_carry,) = (rustv_modules::math::rv_overflowing_add(rustv_modules::math::rv_wrapping_mul(p_x,p_x),rustv_modules::math::rv_wrapping_mul(p_y,p_y)));
let (p_sum,p_overflow,) = (rustv_modules::math::rv_overflowing_add(rv_mul_high(p_x,p_x),rv_mul_high(p_y,p_y)));
if (Clone::clone(&p_overflow) || (Clone::clone(&p_carry) && (Clone::clone(&p_sum) == (!RvInteger::bits(0u64))))) {
return Option::None;
}
let p_high = (if Clone::clone(&p_carry) {
RvAdd::rv_plus(Clone::clone(&p_sum),1u64)
}
else {
Clone::clone(&p_sum)
}
);
if (p_high == 0u64) {
return Option::Some(rustv_modules::math::rv_isqrt(p_low));
}
let mut p_lower = (if (p_x > p_y) {
p_x
}
else {
p_y
}
);
let mut p_upper = rustv_modules::math::rv_saturating_add(p_x,p_y);
while (p_lower < p_upper) {
let p_width = (Clone::clone(&p_upper) - Clone::clone(&p_lower));
let p_mid = RvAdd::rv_plus(RvAdd::rv_plus(Clone::clone(&p_lower),RvInteger::rv_shift_right(Clone::clone(&p_width),1u64)),(Clone::clone(&p_width) & RvInteger::bits(1u64)));
let p_top = rv_mul_high(Clone::clone(&p_mid),Clone::clone(&p_mid));
if ((p_top < p_high) || ((p_top == p_high) && (rustv_modules::math::rv_wrapping_mul(Clone::clone(&p_mid),Clone::clone(&p_mid)) <= Clone::clone(&p_low)))) {
p_lower = Clone::clone(&p_mid);
}
else {
p_upper = (Clone::clone(&p_mid) - 1u64);
}
}
Option::Some(p_lower)
}
#[inline] pub fn rv_abs(p_value: f32) -> f32 {
rustv_modules::math::rv_from_bits((rustv_modules::math::rv_bits(p_value) & RvInteger::bits(2147483647u64)))
}
#[inline] pub fn rv_abs64(p_value: f64) -> f64 {
rustv_modules::math::rv_from_bits64((rustv_modules::math::rv_bits64(p_value) & RvInteger::bits(9223372036854775807u64)))
}
#[inline] pub fn rv_finite(p_value: f32) -> bool {
((rustv_modules::math::rv_bits(p_value) & RvInteger::bits(2139095040u64)) != 2139095040u64)
}
#[inline] pub fn rv_finite64(p_value: f64) -> bool {
((rustv_modules::math::rv_bits64(p_value) & RvInteger::bits(9218868437227405312u64)) != 9218868437227405312u64)
}
#[inline] pub fn rv_is_nan(p_value: f32) -> bool {
((rustv_modules::math::rv_bits(p_value) & RvInteger::bits(2147483647u64)) > 2139095040u64)
}
#[inline] pub fn rv_is_nan64(p_value: f64) -> bool {
((rustv_modules::math::rv_bits64(p_value) & RvInteger::bits(9223372036854775807u64)) > 9218868437227405312u64)
}
#[inline] pub fn rv_is_infinite(p_value: f32) -> bool {
((rustv_modules::math::rv_bits(p_value) & RvInteger::bits(2147483647u64)) == 2139095040u64)
}
#[inline] pub fn rv_is_infinite64(p_value: f64) -> bool {
((rustv_modules::math::rv_bits64(p_value) & RvInteger::bits(9223372036854775807u64)) == 9218868437227405312u64)
}
#[inline] pub fn rv_signum(p_value: f32) -> f32 {
if rustv_modules::math::rv_is_nan(p_value) {
return rustv_modules::math::rv_from_bits(2143289344u64);
}
rustv_modules::math::rv_from_bits(((rustv_modules::math::rv_bits(p_value) & RvInteger::bits(2147483648u64)) | RvInteger::bits(1065353216u64)))
}
#[inline] pub fn rv_min(p_a: f32,p_b: f32) -> f32 {
if ((p_a < p_b) || rustv_modules::math::rv_is_nan(p_b)) {
p_a
}
else {
p_b
}
}
#[inline] pub fn rv_max(p_a: f32,p_b: f32) -> f32 {
if ((p_a > p_b) || rustv_modules::math::rv_is_nan(p_b)) {
p_a
}
else {
p_b
}
}
#[inline] pub fn rv_min64(p_a: f64,p_b: f64) -> f64 {
if ((p_a < p_b) || rustv_modules::math::rv_is_nan64(p_b)) {
p_a
}
else {
p_b
}
}
#[inline] pub fn rv_max64(p_a: f64,p_b: f64) -> f64 {
if ((p_a > p_b) || rustv_modules::math::rv_is_nan64(p_b)) {
p_a
}
else {
p_b
}
}
#[inline] pub fn rv__integral(p_bits: u64,p_sign: u64,p_fraction: u64,p_bias: u64,p_nearest: bool,p_up: bool) -> u64 {
let p_magnitude = (p_bits & RvInteger::bits((p_sign - 1u64)));
let p_exponent = RvInteger::rv_shift_right(p_magnitude,p_fraction);
if ((p_magnitude == 0u64) || (p_exponent >= RvAdd::rv_plus(p_bias,p_fraction))) {
return p_bits;
}
let p_negative = (p_bits & RvInteger::bits(p_sign));
let p_outward = ((p_negative == 0u64) == p_up);
if (p_exponent < p_bias) {
let p_one = (if p_nearest {
(p_exponent == (p_bias - 1u64))
}
else {
p_outward
}
);
if Clone::clone(&p_one) {
return (p_negative | RvInteger::bits(RvInteger::rv_shift_left(p_bias,p_fraction)));
}
return p_negative;
}
rv__whole_bits(p_bits,p_magnitude,(RvAdd::rv_plus(p_bias,p_fraction) - p_exponent),p_nearest,p_outward)
}
#[inline] pub fn rv__whole_bits(p_bits: u64,p_magnitude: u64,p_shift: u64,p_nearest: bool,p_outward: bool) -> u64 {
let p_unit_bit = RvInteger::rv_shift_left(1u64,p_shift);
let p_mask = (p_unit_bit - 1u64);
let p_tail = (p_magnitude & RvInteger::bits(p_mask));
if (p_tail == 0u64) {
return p_bits;
}
let p_whole = (p_bits & RvInteger::bits((!RvInteger::bits(p_mask))));
let p_increment = (if p_nearest {
(p_tail >= RvInteger::rv_shift_right(p_unit_bit,1u64))
}
else {
p_outward
}
);
if Clone::clone(&p_increment) {
RvAdd::rv_plus(p_whole,p_unit_bit)
}
else {
p_whole
}
}
#[inline] pub fn rv_floor(p_value: f32) -> f32 {
rustv_modules::math::rv_from_bits(rv__integral(rustv_modules::math::rv_bits(p_value),2147483648u64,23u64,127u64,false,false))
}
#[inline] pub fn rv_ceil(p_value: f32) -> f32 {
rustv_modules::math::rv_from_bits(rv__integral(rustv_modules::math::rv_bits(p_value),2147483648u64,23u64,127u64,false,true))
}
#[inline] pub fn rv_round(p_value: f32) -> f32 {
rustv_modules::math::rv_from_bits(rv__integral(rustv_modules::math::rv_bits(p_value),2147483648u64,23u64,127u64,true,false))
}
#[inline] pub fn rv_floor64(p_value: f64) -> f64 {
rustv_modules::math::rv_from_bits64(rv__integral(rustv_modules::math::rv_bits64(p_value),9223372036854775808u64,52u64,1023u64,false,false))
}
#[inline] pub fn rv_ceil64(p_value: f64) -> f64 {
rustv_modules::math::rv_from_bits64(rv__integral(rustv_modules::math::rv_bits64(p_value),9223372036854775808u64,52u64,1023u64,false,true))
}
#[inline] pub fn rv_round64(p_value: f64) -> f64 {
rustv_modules::math::rv_from_bits64(rv__integral(rustv_modules::math::rv_bits64(p_value),9223372036854775808u64,52u64,1023u64,true,false))
}
#[inline] pub fn rv__order(p_word: u64,p_sign: u64) -> u64 {
if (p_word < p_sign) {
(p_word | RvInteger::bits(p_sign))
}
else {
((p_sign | RvInteger::bits((p_sign - 1u64))) ^ RvInteger::bits(p_word))
}
}
#[inline] pub fn rv_total_less(p_a: f32,p_b: f32) -> bool {
(rv__order(rustv_modules::math::rv_bits(p_a),2147483648u64) < rv__order(rustv_modules::math::rv_bits(p_b),2147483648u64))
}
#[inline] pub fn rv_total_less64(p_a: f64,p_b: f64) -> bool {
(rv__order(rustv_modules::math::rv_bits64(p_a),9223372036854775808u64) < rv__order(rustv_modules::math::rv_bits64(p_b),9223372036854775808u64))
}
#[inline] pub fn rv_half_bits(p_value: f32) -> u64 {
let p_bits = rustv_modules::math::rv_bits(p_value);
let p_sign = (RvInteger::rv_shift_right(p_bits,16u64) & RvInteger::bits(32768u64));
let p_size = (p_bits & RvInteger::bits(2147483647u64));
if (p_size > 2139095040u64) {
return (p_sign | RvInteger::bits(32256u64));
}
if (p_size >= 1199570944u64) {
return (p_sign | RvInteger::bits(31744u64));
}
if (p_size >= 947912704u64) {
return (p_sign | RvInteger::bits(RvInteger::rv_shift_right(RvAdd::rv_plus(RvAdd::rv_plus((p_size - 939524096u64),4095u64),(RvInteger::rv_shift_right(p_size,13u64) & RvInteger::bits(1u64))),13u64)));
}
if (p_size < 855638016u64) {
return p_sign;
}
let p_shift = (126u64 - RvInteger::rv_shift_right(p_size,23u64));
let p_mantissa = (8388608u64 | RvInteger::bits((p_size & RvInteger::bits(8388607u64))));
let p_halfway = RvInteger::rv_shift_left(1u64,(p_shift - 1u64));
(p_sign | RvInteger::bits(RvInteger::rv_shift_right(RvAdd::rv_plus((RvAdd::rv_plus(p_mantissa,p_halfway) - 1u64),(RvInteger::rv_shift_right(p_mantissa,p_shift) & RvInteger::bits(1u64))),p_shift)))
}
#[inline] pub fn rv_from_half_bits(p_bits: u64) -> f32 {
let p_sign = RvInteger::rv_shift_left((p_bits & RvInteger::bits(32768u64)),16u64);
let p_fraction = (p_bits & RvInteger::bits(1023u64));
let p_exponent = (RvInteger::rv_shift_right(p_bits,10u64) & RvInteger::bits(31u64));
if (p_exponent == 0u64) {
if (p_fraction == 0u64) {
return rustv_modules::math::rv_from_bits(p_sign);
}
let p_shift = (rustv_modules::math::rv_leading_zeros(p_fraction) - 53u64);
return rustv_modules::math::rv_from_bits(((p_sign | RvInteger::bits(RvInteger::rv_shift_left((113u64 - p_shift),23u64))) | RvInteger::bits(RvInteger::rv_shift_left((RvInteger::rv_shift_left(p_fraction,p_shift) & RvInteger::bits(1023u64)),13u64))));
}
let p_expanded = (if (p_exponent == 31u64) {
255u64
}
else {
RvAdd::rv_plus(p_exponent,112u64)
}
);
rustv_modules::math::rv_from_bits(((p_sign | RvInteger::bits(RvInteger::rv_shift_left(Clone::clone(&p_expanded),23u64))) | RvInteger::bits(RvInteger::rv_shift_left(p_fraction,13u64))))
}
#[inline] pub fn rv_bfloat_bits(p_value: f32) -> u64 {
let p_bits = rustv_modules::math::rv_bits(p_value);
if ((p_bits & RvInteger::bits(2147483647u64)) > 2139095040u64) {
return ((RvInteger::rv_shift_right(p_bits,16u64) & RvInteger::bits(32768u64)) | RvInteger::bits(32704u64));
}
RvInteger::rv_shift_right(RvAdd::rv_plus(RvAdd::rv_plus(p_bits,32767u64),(RvInteger::rv_shift_right(p_bits,16u64) & RvInteger::bits(1u64))),16u64)
}
#[inline] pub fn rv_from_bfloat_bits(p_bits: u64) -> f32 {
rustv_modules::math::rv_from_bits(RvInteger::rv_shift_left((p_bits & RvInteger::bits(65535u64)),16u64))
}
#[inline] pub fn rv__nearest(p_word: u64,p_distance: u64) -> u64 {
let p_keep = RvInteger::rv_shift_right(p_word,p_distance);
let p_tail = (p_word & RvInteger::bits((RvInteger::rv_shift_left(1u64,p_distance) - 1u64)));
let p_half = RvInteger::rv_shift_left(1u64,(p_distance - 1u64));
if ((p_tail > p_half) || ((p_tail == p_half) && ((p_keep & RvInteger::bits(1u64)) == 1u64))) {
return RvAdd::rv_plus(p_keep,1u64);
}
p_keep
}
#[inline] pub fn rv__pair32(p_word: u64) -> f32 {
let p_high = (rustv_modules::math::rv_from_bits((1258291200u64 | RvInteger::bits(RvInteger::rv_shift_right(p_word,23u64)))) - 8388608.0f32);
let p_low = (rustv_modules::math::rv_from_bits((1258291200u64 | RvInteger::bits((p_word & RvInteger::bits(8388607u64))))) - 8388608.0f32);
RvAdd::rv_plus((p_high * 8388608.0f32),p_low)
}
#[inline] pub fn rv_from_int(p_value: u64) -> f32 {
if (p_value < 8388608u64) {
return (rustv_modules::math::rv_from_bits((1258291200u64 | RvInteger::bits(p_value))) - 8388608.0f32);
}
if (p_value < 16777216u64) {
return rustv_modules::math::rv_from_bits(RvAdd::rv_plus(1249902592u64,p_value));
}
if (p_value < 70368744177664u64) {
return rv__pair32(p_value);
}
let p_sticky = (if ((p_value & RvInteger::bits(262143u64)) == 0u64) {
0u64
}
else {
1u64
}
);
(rv__pair32((RvInteger::rv_shift_right(p_value,18u64) | RvInteger::bits(Clone::clone(&p_sticky)))) * 262144.0f32)
}
#[inline] pub fn rv_from_i64(p_value: i64) -> f32 {
let p_number = rv_from_int(rv_magnitude(p_value));
if (p_value < 0i64) {
(-p_number)
}
else {
p_number
}
}
#[inline] pub fn rv_real(p_value: u64) -> f64 {
let p_high = (rustv_modules::math::rv_from_bits64((4841369599423283200u64 | RvInteger::bits(RvInteger::rv_shift_right(p_value,32u64)))) - 4503599627370496.0f64);
let p_low = (rustv_modules::math::rv_from_bits64((4841369599423283200u64 | RvInteger::bits((p_value & RvInteger::bits(4294967295u64))))) - 4503599627370496.0f64);
RvAdd::rv_plus((p_high * 4294967296.0f64),p_low)
}
#[inline] pub fn rv_real_i64(p_value: i64) -> f64 {
let p_number = rv_real(rv_magnitude(p_value));
if (p_value < 0i64) {
(-p_number)
}
else {
p_number
}
}
#[inline] pub fn rv__whole_magnitude(p_bits: u64,p_fraction: u64,p_bias: u64) -> u64 {
let p_exponent = RvInteger::rv_shift_right(p_bits,p_fraction);
if (p_exponent < p_bias) {
return 0u64;
}
let p_places = (p_exponent - p_bias);
if (p_places >= 64u64) {
return (!RvInteger::bits(0u64));
}
let p_top = RvInteger::rv_shift_left(1u64,p_fraction);
let p_digits = (p_top | RvInteger::bits((p_bits & RvInteger::bits((p_top - 1u64)))));
if (p_places < p_fraction) {
return RvInteger::rv_shift_right(p_digits,(p_fraction - p_places));
}
RvInteger::rv_shift_left(p_digits,(p_places - p_fraction))
}
#[inline] pub fn rv__to_unsigned(p_bits: u64,p_fraction: u64,p_bias: u64,p_infinity: u64) -> u64 {
if (p_bits > p_infinity) {
return 0u64;
}
rv__whole_magnitude(p_bits,p_fraction,p_bias)
}
#[inline] pub fn rv__to_signed(p_bits: u64,p_fraction: u64,p_bias: u64,p_infinity: u64,p_sign: u64) -> i64 {
let p_positive = (p_bits & RvInteger::bits((p_sign - 1u64)));
if (p_positive > p_infinity) {
return 0i64;
}
let p_value = rv__whole_magnitude(p_positive,p_fraction,p_bias);
if (p_value >= 9223372036854775808u64) {
if ((p_bits & RvInteger::bits(p_sign)) != 0u64) {
return (-9223372036854775808i64);
}
return 9223372036854775807i64;
}
let p_whole = rv_option_unwrap_or(rv_to_i64(p_value),0i64);
if ((p_bits & RvInteger::bits(p_sign)) != 0u64) {
(0i64 - Clone::clone(&p_whole))
}
else {
Clone::clone(&p_whole)
}
}
#[inline] pub fn rv_saturating_int(p_value: f32) -> u64 {
rv__to_unsigned(rustv_modules::math::rv_bits(p_value),23u64,127u64,2139095040u64)
}
#[inline] pub fn rv_saturating_int64(p_value: f64) -> u64 {
rv__to_unsigned(rustv_modules::math::rv_bits64(p_value),52u64,1023u64,9218868437227405312u64)
}
#[inline] pub fn rv_saturating_i64(p_value: f32) -> i64 {
rv__to_signed(rustv_modules::math::rv_bits(p_value),23u64,127u64,2139095040u64,2147483648u64)
}
#[inline] pub fn rv_trunc_i64(p_value: f64) -> i64 {
rv__to_signed(rustv_modules::math::rv_bits64(p_value),52u64,1023u64,9218868437227405312u64,9223372036854775808u64)
}
#[inline] pub fn rv_widen(p_value: f32) -> f64 {
let p_bits = rustv_modules::math::rv_bits(p_value);
let p_sign = RvInteger::rv_shift_left((p_bits & RvInteger::bits(2147483648u64)),32u64);
let p_exponent = (RvInteger::rv_shift_right(p_bits,23u64) & RvInteger::bits(255u64));
let p_tail = (p_bits & RvInteger::bits(8388607u64));
if (p_exponent == 255u64) {
let p_payload = (if (p_tail == 0u64) {
0u64
}
else {
(RvInteger::rv_shift_left(p_tail,29u64) | RvInteger::bits(2251799813685248u64))
}
);
return rustv_modules::math::rv_from_bits64(((p_sign | RvInteger::bits(9218868437227405312u64)) | RvInteger::bits(Clone::clone(&p_payload))));
}
if (p_exponent != 0u64) {
return rustv_modules::math::rv_from_bits64(((p_sign | RvInteger::bits(RvInteger::rv_shift_left(RvAdd::rv_plus(p_exponent,896u64),52u64))) | RvInteger::bits(RvInteger::rv_shift_left(p_tail,29u64))));
}
if (p_tail == 0u64) {
return rustv_modules::math::rv_from_bits64(p_sign);
}
let p_top = (63u64 - rv_leading_zeros(p_tail));
let p_fraction = RvInteger::rv_shift_left((p_tail ^ RvInteger::bits(RvInteger::rv_shift_left(1u64,p_top))),(52u64 - p_top));
rustv_modules::math::rv_from_bits64(((p_sign | RvInteger::bits(RvInteger::rv_shift_left(RvAdd::rv_plus(874u64,p_top),52u64))) | RvInteger::bits(p_fraction)))
}
#[inline] pub fn rv_narrow(p_value: f64) -> f32 {
let p_bits = rustv_modules::math::rv_bits64(p_value);
let p_sign = (RvInteger::rv_shift_right(p_bits,32u64) & RvInteger::bits(2147483648u64));
let p_magnitude = (p_bits & RvInteger::bits(9223372036854775807u64));
if ((p_magnitude >= 4039728865751334912u64) && (p_magnitude < 5183643171103440896u64)) {
let p_keep = (RvInteger::rv_shift_right(p_magnitude,29u64) & RvInteger::bits(1u64));
let p_rounded = RvInteger::rv_shift_right(RvAdd::rv_plus(RvAdd::rv_plus(p_magnitude,268435455u64),p_keep),29u64);
return rustv_modules::math::rv_from_bits((p_sign | RvInteger::bits((p_rounded - 7516192768u64))));
}
let p_exponent = (RvInteger::rv_shift_right(p_bits,52u64) & RvInteger::bits(2047u64));
let p_tail = (p_bits & RvInteger::bits(4503599627370495u64));
if ((p_exponent == 2047u64) && (p_tail != 0u64)) {
return rustv_modules::math::rv_from_bits(((p_sign | RvInteger::bits(2143289344u64)) | RvInteger::bits(RvInteger::rv_shift_right(p_tail,29u64))));
}
if (p_exponent > 1150u64) {
return rustv_modules::math::rv_from_bits((p_sign | RvInteger::bits(2139095040u64)));
}
if (p_exponent < 873u64) {
return rustv_modules::math::rv_from_bits(p_sign);
}
let p_digits = (4503599627370496u64 | RvInteger::bits(p_tail));
rustv_modules::math::rv_from_bits((p_sign | RvInteger::bits(rv__nearest(p_digits,(926u64 - p_exponent)))))
}
#[inline] pub fn rv_rem_euclid(p_value: f32,p_divisor: f32) -> f32 {
let p_remainder = (p_value % p_divisor);
if (p_remainder < 0.0f32) {
RvAdd::rv_plus(p_remainder,rv_abs(p_divisor))
}
else {
p_remainder
}
}
#[inline] pub fn rv_rem_euclid64(p_value: f64,p_divisor: f64) -> f64 {
let p_remainder = (p_value % p_divisor);
if (p_remainder < 0.0f64) {
RvAdd::rv_plus(p_remainder,rv_abs64(p_divisor))
}
else {
p_remainder
}
}
#[inline] pub fn rv_truncate_u64(p_value: f64) -> Option<u64> {
if ((p_value >= 0.0f64) && (p_value < 1.8446744073709552e19f64)) {
return Option::Some(rustv_modules::math::rv_saturating_int64(p_value));
}
Option::None
}
#[inline] pub fn rv_floor_int(p_value: f64) -> Option<u64> {
rustv_modules::math::rv_truncate_u64(p_value)
}
#[inline] pub fn rv_integer(p_value: f64) -> Option<u64> {
if let Option::Some(p_number) = (rustv_modules::math::rv_truncate_u64(p_value)) {
if (rustv_modules::math::rv_real(Clone::clone(&p_number)) == p_value) {
return Option::Some(p_number);
}
}
Option::None
}
#[inline] pub fn rv_pi() -> f32 {
rustv_modules::math::rv_from_bits(1078530011u64)
}
#[inline] pub fn rv_pi64() -> f64 {
rustv_modules::math::rv_from_bits64(4614256656552045848u64)
}
#[inline] pub fn rv_radians(p_degrees: f32) -> f32 {
(p_degrees * 0.017453292f32)
}
#[inline] pub fn rv_radians64(p_degrees: f64) -> f64 {
(p_degrees * 0.017453292519943295f64)
}
#[inline] pub fn rv_degrees(p_radians: f32) -> f32 {
(p_radians * 57.29578f32)
}
#[inline] pub fn rv_degrees64(p_radians: f64) -> f64 {
(p_radians * 57.29577951308232f64)
}

}
pub use self::source_0::{rv__bit_width, rv__word_bits, rv_bits, rv_from_bits, rv_bits64, rv_from_bits64, rv_i64_bits, rv_i64_from_bits, rv__ones, rv_count_ones, rv_leading_zeros, rv_trailing_zeros, rv__exchange, rv_swap_bytes64, rv_reverse_bits, rv__checked, rv_checked_add, rv_checked_sub, rv_checked_mul, rv_wrapping_add, rv_wrapping_sub, rv_overflowing_add, rv_overflowing_sub, rv_wrapping_mul, rv_overflowing_mul, rv__saturate, rv_saturating_add, rv_saturating_sub, rv_saturating_mul, rv__divides, rv_checked_div, rv_checked_rem, rv_checked_div_euclid, rv_checked_rem_euclid, rv_abs_diff, rv_checked_shl, rv_checked_shr, rv_count_zeros, rv_rotate_left, rv_rotate_right, rv_add_i64, rv_sub_i64, rv_mul_i64, rv_div_i64, rv_rem_i64, rv_div_euclid_i64, rv_rem_euclid_i64, rv_magnitude, rv_floor_multiple_i64, rv_swap_bytes16, rv_swap_bytes32, rv_isqrt, rv_mul_high, rv_mul_div, rv_hypot_int, rv_abs, rv_abs64, rv_finite, rv_finite64, rv_is_nan, rv_is_nan64, rv_is_infinite, rv_is_infinite64, rv_signum, rv_min, rv_max, rv_min64, rv_max64, rv__integral, rv__whole_bits, rv_floor, rv_ceil, rv_round, rv_floor64, rv_ceil64, rv_round64, rv__order, rv_total_less, rv_total_less64, rv_half_bits, rv_from_half_bits, rv_bfloat_bits, rv_from_bfloat_bits, rv__nearest, rv__pair32, rv_from_int, rv_from_i64, rv_real, rv_real_i64, rv__whole_magnitude, rv__to_unsigned, rv__to_signed, rv_saturating_int, rv_saturating_int64, rv_saturating_i64, rv_trunc_i64, rv_widen, rv_narrow, rv_rem_euclid, rv_rem_euclid64, rv_truncate_u64, rv_floor_int, rv_integer, rv_pi, rv_pi64, rv_radians, rv_radians64, rv_degrees, rv_degrees64};
mod source_1 { use super::*;
#[inline] pub fn rv__square_tail(p_value: f64,p_square: f64) -> f64 {
let p_expanded = (p_value * 134217729.0f64);
let p_upper = (p_expanded - (p_expanded - p_value));
let p_lower = (p_value - p_upper);
RvAdd::rv_plus(RvAdd::rv_plus(((p_upper * p_upper) - p_square),(RvAdd::rv_plus(p_upper,p_upper) * p_lower)),(p_lower * p_lower))
}
#[inline] pub fn rv_sqrt64(p_value: f64) -> f64 {
let p_bits = rustv_modules::math::rv_bits64(p_value);
let p_magnitude = (p_bits & RvInteger::bits(9223372036854775807u64));
if ((p_magnitude == 0u64) || (p_bits == 9218868437227405312u64)) {
return p_value;
}
if (p_magnitude > 9218868437227405312u64) {
return RvAdd::rv_plus(p_value,p_value);
}
if (p_value < 0.0f64) {
return rustv_modules::math::rv_from_bits64(9221120237041090560u64);
}
let p_tiny = (p_magnitude < 4503599627370496u64);
let p_word = (if p_tiny {
rustv_modules::math::rv_bits64((p_value * 1.8014398509481984e16f64))
}
else {
p_bits
}
);
let p_exponent = RvAdd::rv_plus(RvInteger::rv_shift_right(Clone::clone(&p_word),52u64),(if p_tiny {
969u64
}
else {
1023u64
}
));
let p_normal = (RvInteger::rv_shift_left(RvAdd::rv_plus(1023u64,(Clone::clone(&p_exponent) & RvInteger::bits(1u64))),52u64) | RvInteger::bits((Clone::clone(&p_word) & RvInteger::bits(4503599627370495u64))));
let p_input = rustv_modules::math::rv_from_bits64(p_normal);
let mut p_root = rustv_modules::math::rv_from_bits64(RvAdd::rv_plus(RvInteger::rv_shift_right(p_normal,1u64),2303591209400008704u64));
for _ in RvInteger::rv_range(0u64, 4u64) {
p_root = (0.5f64 * RvAdd::rv_plus(p_root,(p_input / p_root)));
}
let p_square = (p_root * p_root);
let p_error = ((p_input - p_square) - rv__square_tail(p_root,p_square));
let p_limit = (p_root * 2.220446049250313e-16f64);
let p_candidate = rustv_modules::math::rv_bits64(p_root);
let p_rounded = (if (p_error > p_limit) {
RvAdd::rv_plus(p_candidate,1u64)
}
else if (p_error <= (-p_limit)) {
(p_candidate - 1u64)
}
else {
p_candidate
}
);
rustv_modules::math::rv_from_bits64(RvAdd::rv_plus((Clone::clone(&p_rounded) - 4607182418800017408u64),RvInteger::rv_shift_left(RvInteger::rv_shift_right(Clone::clone(&p_exponent),1u64),52u64)))
}
#[inline] pub fn rv__sqrt_single(p_value: f32) -> f32 {
let p_word = rustv_modules::math::rv_bits(p_value);
if ((p_word < 8388608u64) || (p_word >= 2139095040u64)) {
return rustv_modules::math::rv_narrow(rv_sqrt64(rustv_modules::math::rv_widen(p_value)));
}
let mut p_estimate = rustv_modules::math::rv_from_bits(RvAdd::rv_plus(RvInteger::rv_shift_right(p_word,1u64),532676608u64));
for _ in RvInteger::rv_range(0u64, 3u64) {
p_estimate = (0.5f32 * RvAdd::rv_plus(p_estimate,(p_value / p_estimate)));
}
let p_exponent = RvAdd::rv_plus(RvInteger::rv_shift_right(p_word,23u64),127u64);
let p_scaled = RvInteger::rv_shift_left(((p_word & RvInteger::bits(8388607u64)) | RvInteger::bits(8388608u64)),RvAdd::rv_plus(23u64,(p_exponent & RvInteger::bits(1u64))));
let p_candidate = rustv_modules::math::rv_bits(p_estimate);
let p_n = (p_candidate - RvInteger::rv_shift_left((RvInteger::rv_shift_right(p_exponent,1u64) - 1u64),23u64));
let p_square = (p_n * p_n);
if (p_scaled > RvAdd::rv_plus(p_square,p_n)) {
return rustv_modules::math::rv_from_bits(RvAdd::rv_plus(p_candidate,1u64));
}
if (p_scaled <= (p_square - p_n)) {
return rustv_modules::math::rv_from_bits((p_candidate - 1u64));
}
p_estimate
}
#[inline] pub fn rv__norm(p_a: f64,p_b: f64) -> f64 {
let p_x = (p_a * p_a);
let p_y = (p_b * p_b);
let p_sum = RvAdd::rv_plus(p_x,p_y);
let p_root = rustv_modules::math::rv_sqrt64(p_sum);
let p_square = (p_root * p_root);
let p_tail = RvAdd::rv_plus(RvAdd::rv_plus(RvAdd::rv_plus((p_x - p_sum),p_y),rv__square_tail(p_a,p_x)),rv__square_tail(p_b,p_y));
let p_error = RvAdd::rv_plus((p_sum - p_square),(p_tail - rv__square_tail(p_root,p_square)));
RvAdd::rv_plus(p_root,(p_error / RvAdd::rv_plus(p_root,p_root)))
}
#[inline] pub fn rv_hypot64(p_x: f64,p_y: f64) -> f64 {
let p_a = (rustv_modules::math::rv_bits64(p_x) & RvInteger::bits(9223372036854775807u64));
let p_b = (rustv_modules::math::rv_bits64(p_y) & RvInteger::bits(9223372036854775807u64));
let p_infinity = 9218868437227405312u64;
if ((p_a == p_infinity) || (p_b == p_infinity)) {
return rustv_modules::math::rv_from_bits64(p_infinity);
}
let p_large = (if (p_a > p_b) {
p_a
}
else {
p_b
}
);
let p_small = (if (p_a > p_b) {
p_b
}
else {
p_a
}
);
if (p_large > p_infinity) {
return RvAdd::rv_plus(p_x,p_y);
}
let p_hi = rustv_modules::math::rv_from_bits64(Clone::clone(&p_large));
let p_lo = rustv_modules::math::rv_from_bits64(Clone::clone(&p_small));
if ((p_small == 0u64) || ((RvInteger::rv_shift_right(Clone::clone(&p_large),52u64) - RvInteger::rv_shift_right(Clone::clone(&p_small),52u64)) >= 30u64)) {
return p_hi;
}
let p_up = rustv_modules::math::rv_from_bits64(7309342195222315008u64);
let p_down = rustv_modules::math::rv_from_bits64(1905022642377719808u64);
if (Clone::clone(&p_large) > 6633802251116740608u64) {
return (rv__norm((p_hi * p_down),(p_lo * p_down)) * p_up);
}
if (Clone::clone(&p_large) < 2580562586483294208u64) {
return (rv__norm((p_hi * p_up),(p_lo * p_up)) * p_down);
}
rv__norm(p_hi,p_lo)
}
#[inline] pub fn rv_hypot(p_x: f32,p_y: f32) -> f32 {
if (rustv_modules::math::rv_is_infinite(p_x) || rustv_modules::math::rv_is_infinite(p_y)) {
return rustv_modules::math::rv_from_bits(2139095040u64);
}
let p_a = rustv_modules::math::rv_widen(p_x);
let p_b = rustv_modules::math::rv_widen(p_y);
rustv_modules::math::rv_narrow(rustv_modules::math::rv_sqrt64(RvAdd::rv_plus((p_a * p_a),(p_b * p_b))))
}
#[inline] pub fn rv__log_series(p_square: f64) -> f64 {
let mut p_series = (2.0f64 / 23.0f64);
p_series = RvAdd::rv_plus((2.0f64 / 21.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((2.0f64 / 19.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((2.0f64 / 17.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((2.0f64 / 15.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((2.0f64 / 13.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((2.0f64 / 11.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((2.0f64 / 9.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((2.0f64 / 7.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((2.0f64 / 5.0f64),(p_square * p_series));
p_series
}
#[inline] pub fn rv__log_tail(p_fraction: f64) -> f64 {
let p_z = (p_fraction / RvAdd::rv_plus(2.0f64,p_fraction));
let p_square = (p_z * p_z);
let p_series = rv__log_series(p_square);
let p_terms = RvAdd::rv_plus((2.0f64 / 3.0f64),(p_square * p_series));
let p_half = ((0.5f64 * p_fraction) * p_fraction);
((p_z * RvAdd::rv_plus(p_half,(p_square * p_terms))) - p_half)
}
#[inline] pub fn rv__log_parts(p_value: f64) -> (f64,f64,) {
let p_tiny = (p_value < 2.2250738585072014e-308f64);
let p_word = rustv_modules::math::rv_bits64((if p_tiny {
(p_value * 1.8014398509481984e16f64)
}
else {
p_value
}
));
let p_k = (rustv_modules::math::rv_real(RvInteger::rv_shift_right(p_word,52u64)) - (if p_tiny {
1077.0f64
}
else {
1023.0f64
}
));
let p_part = rustv_modules::math::rv_from_bits64((4607182418800017408u64 | RvInteger::bits((p_word & RvInteger::bits(4503599627370495u64)))));
if (p_part > rustv_modules::math::rv_from_bits64(4609047870845172685u64)) {
return (RvAdd::rv_plus(p_k,1.0f64),((0.5f64 * p_part) - 1.0f64),);
}
(p_k,(p_part - 1.0f64),)
}
#[inline] pub fn rv__natural_log(p_k: f64,p_fraction: f64,p_correction: f64) -> f64 {
let p_tail = RvAdd::rv_plus(rv__log_tail(p_fraction),RvAdd::rv_plus((p_k * 1.9082149292705877e-10f64),p_correction));
RvAdd::rv_plus((p_k * 0.6931471803691238f64),RvAdd::rv_plus(p_fraction,p_tail))
}
#[inline] pub fn rv__log_base(p_integer: f64,p_correction: f64,p_fraction: f64,p_high: f64,p_low: f64) -> f64 {
let p_tail = rv__log_tail(p_fraction);
let p_part = RvAdd::rv_plus(p_fraction,p_tail);
let p_lost = RvAdd::rv_plus((p_fraction - p_part),p_tail);
let p_expanded = (p_part * 134217729.0f64);
let p_head = (p_expanded - (p_expanded - p_part));
let p_error = RvAdd::rv_plus((RvAdd::rv_plus((p_part - p_head),p_lost) * p_high),(p_part * p_low));
if (p_integer == 0.0f64) {
return RvAdd::rv_plus((p_head * p_high),p_error);
}
let p_leading = (p_head * p_high);
let p_sum = RvAdd::rv_plus(p_integer,p_leading);
let p_residual = RvAdd::rv_plus((p_integer - p_sum),p_leading);
RvAdd::rv_plus(p_sum,RvAdd::rv_plus(p_residual,RvAdd::rv_plus(p_correction,p_error)))
}
#[inline] pub fn rv__log(p_value: f64,p_base: u64) -> f64 {
if (p_value == 0.0f64) {
return rustv_modules::math::rv_from_bits64(18442240474082181120u64);
}
if (p_value < 0.0f64) {
return rustv_modules::math::rv_from_bits64(9221120237041090560u64);
}
if (!{ let operand: bool = rustv_modules::math::rv_finite64(p_value); operand }) {
return RvAdd::rv_plus(p_value,p_value);
}
let (p_k,p_fraction,) = (rv__log_parts(p_value));
if (p_base == 2u64) {
return rv__log_base(Clone::clone(&p_k),0.0f64,Clone::clone(&p_fraction),1.4426950514316559f64,(-1.0542692476429138e-8f64));
}
if (p_base == 10u64) {
return rv__log_base((Clone::clone(&p_k) * 0.30102999566361177f64),(Clone::clone(&p_k) * 3.694239077158931e-13f64),Clone::clone(&p_fraction),0.4342944845557213f64,(-2.6524694553078553e-9f64));
}
rv__natural_log(p_k,p_fraction,0.0f64)
}
#[inline] pub fn rv_ln64(p_value: f64) -> f64 {
rv__log(p_value,0u64)
}
#[inline] pub fn rv_log2_64(p_value: f64) -> f64 {
rv__log(p_value,2u64)
}
#[inline] pub fn rv_log10_64(p_value: f64) -> f64 {
rv__log(p_value,10u64)
}
#[inline] pub fn rv_ln_1p64(p_value: f64) -> f64 {
if (rustv_modules::math::rv_abs64(p_value) < 5.551115123125783e-17f64) {
return p_value;
}
if ((p_value > (-0.25f64)) && (p_value < 0.25f64)) {
return RvAdd::rv_plus(p_value,rv__log_tail(p_value));
}
let p_sum = RvAdd::rv_plus(1.0f64,p_value);
if ((p_sum <= 0.0f64) || (!{ let operand: bool = rustv_modules::math::rv_finite64(p_sum); operand })) {
return rv_ln64(p_sum);
}
let p_error = (if (p_sum >= 2.0f64) {
(1.0f64 - (p_sum - p_value))
}
else {
(p_value - (p_sum - 1.0f64))
}
);
let (p_k,p_fraction,) = (rv__log_parts(p_sum));
rv__natural_log(Clone::clone(&p_k),Clone::clone(&p_fraction),(Clone::clone(&p_error) / p_sum))
}
#[inline] pub fn rv_ln(p_value: f32) -> f32 {
rustv_modules::math::rv_narrow(rv_ln64(rustv_modules::math::rv_widen(p_value)))
}
#[inline] pub fn rv_ln_1p(p_value: f32) -> f32 {
rustv_modules::math::rv_narrow(rv_ln_1p64(rustv_modules::math::rv_widen(p_value)))
}
#[inline] pub fn rv_log2(p_value: f32) -> f32 {
rustv_modules::math::rv_narrow(rv_log2_64(rustv_modules::math::rv_widen(p_value)))
}
#[inline] pub fn rv_log10(p_value: f32) -> f32 {
rustv_modules::math::rv_narrow(rv_log10_64(rustv_modules::math::rv_widen(p_value)))
}
#[inline] pub fn rv__exp_tail(p_r: f64) -> f64 {
let mut p_series = (1.0f64 / 1307674368000.0f64);
p_series = RvAdd::rv_plus((1.0f64 / 87178291200.0f64),(p_r * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 6227020800.0f64),(p_r * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 479001600.0f64),(p_r * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 39916800.0f64),(p_r * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 3628800.0f64),(p_r * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 362880.0f64),(p_r * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 40320.0f64),(p_r * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 5040.0f64),(p_r * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 720.0f64),(p_r * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 120.0f64),(p_r * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 24.0f64),(p_r * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 6.0f64),(p_r * p_series));
((p_r * p_r) * RvAdd::rv_plus(0.5f64,(p_r * p_series)))
}
#[inline] pub fn rv__exp_scale(p_k: f64,p_mantissa: f64) -> f64 {
if (p_k < (-1022.0f64)) {
let p_factor = rustv_modules::math::rv_from_bits64(RvInteger::rv_shift_left(rustv_modules::math::rv_saturating_int64(RvAdd::rv_plus(p_k,2045.0f64)),52u64));
return ((p_mantissa * p_factor) * rustv_modules::math::rv_from_bits64(4503599627370496u64));
}
if (p_k > 1024.0f64) {
return rustv_modules::math::rv_from_bits64(9218868437227405312u64);
}
if (p_k > 1023.0f64) {
return ((p_mantissa * 2.0f64) * rustv_modules::math::rv_from_bits64(9214364837600034816u64));
}
(p_mantissa * rustv_modules::math::rv_from_bits64(RvInteger::rv_shift_left(rustv_modules::math::rv_saturating_int64(RvAdd::rv_plus(p_k,1023.0f64)),52u64)))
}
#[inline] pub fn rv__exp(p_value: f64,p_correction: f64,p_subtract: bool,p_halve: bool) -> f64 {
if rustv_modules::math::rv_is_nan64(p_value) {
return RvAdd::rv_plus(p_value,p_value);
}
if (p_value > 711.0f64) {
return rustv_modules::math::rv_from_bits64(9218868437227405312u64);
}
if (p_value < (-746.0f64)) {
return (if p_subtract {
(-1.0f64)
}
else {
0.0f64
}
);
}
if (p_subtract && (rustv_modules::math::rv_abs64(p_value) < 1.1102230246251565e-16f64)) {
return p_value;
}
let p_log2_e = rustv_modules::math::rv_from_bits64(4609176140021203710u64);
let p_k = rustv_modules::math::rv_round64((p_value * p_log2_e));
let p_high = (p_value - (p_k * 0.6931471803691238f64));
let p_low = ((p_k * 1.9082149292705877e-10f64) - p_correction);
let p_r = (p_high - p_low);
let p_tail = (rv__exp_tail(p_r) - p_low);
let p_fraction = RvAdd::rv_plus(p_high,p_tail);
if p_subtract {
if (p_k == 0.0f64) {
return p_fraction;
}
if (p_k == (-1.0f64)) {
return (0.5f64 * (p_fraction - 1.0f64));
}
if (p_k == 1.0f64) {
return (2.0f64 * RvAdd::rv_plus(RvAdd::rv_plus(p_high,0.5f64),p_tail));
}
if ((p_k > 1.0f64) && (p_k <= 53.0f64)) {
let p_one = rustv_modules::math::rv_from_bits64(RvInteger::rv_shift_left(rustv_modules::math::rv_saturating_int64((1023.0f64 - p_k)),52u64));
return rv__exp_scale(p_k,RvAdd::rv_plus((1.0f64 - p_one),p_fraction));
}
}
let p_power = (if p_halve {
(p_k - 1.0f64)
}
else {
p_k
}
);
let p_result = rv__exp_scale(Clone::clone(&p_power),RvAdd::rv_plus(1.0f64,p_fraction));
if p_subtract {
(p_result - 1.0f64)
}
else {
p_result
}
}
#[inline] pub fn rv_exp64(p_value: f64) -> f64 {
rv__exp(p_value,0.0f64,false,false)
}
#[inline] pub fn rv_exp_m1_64(p_value: f64) -> f64 {
rv__exp(p_value,0.0f64,true,false)
}
#[inline] pub fn rv__fraction32(p_index: u64) -> u64 {
match p_index {
0u64 => {
0u64
}
1u64 => {
98615990519156u64
}
2u64 => {
199391390042383u64
}
3u64 => {
302373483469649u64
}
4u64 => {
407610591105403u64
}
5u64 => {
515152091330986u64
}
6u64 => {
625048443773496u64
}
7u64 => {
737351212981985u64
}
8u64 => {
852113092622101u64
}
9u64 => {
969387930200523u64
}
10u64 => {
1089230752330786u64
}
11u64 => {
1211697790552365u64
}
12u64 => {
1336846507715111u64
}
13u64 => {
1464735624941442u64
}
14u64 => {
1595425149178921u64
}
15u64 => {
1728976401356165u64
}
16u64 => {
1865452045155277u64
}
17u64 => {
2004916116414324u64
}
18u64 => {
2147434053173639u64
}
19u64 => {
2293072726380051u64
}
20u64 => {
2441900471263451u64
}
21u64 => {
2593987119400421u64
}
22u64 => {
2749404031479952u64
}
23u64 => {
2908224130786653u64
}
24u64 => {
3070521937417133u64
}
25u64 => {
3236373603245639u64
}
26u64 => {
3405856947655324u64
}
27u64 => {
3579051494051945u64
}
28u64 => {
3756038507177095u64
}
29u64 => {
3936901031238495u64
}
30u64 => {
4121723928875226u64
}
_ => {
4310593920976192u64
}
}
}
#[inline] pub fn rv__exp32(p_value: f64) -> f32 {
let p_scaled = (p_value * 46.16624130844683f64);
let p_lifted = RvAdd::rv_plus(p_scaled,6755399441055744.0f64);
let p_index = (rustv_modules::math::rv_bits64(p_lifted) - 4843621399236935712u64);
let p_power = rustv_modules::math::rv_from_bits64((RvInteger::rv_shift_left(RvInteger::rv_shift_right(p_index,5u64),52u64) | RvInteger::bits(rv__fraction32((p_index & RvInteger::bits(31u64))))));
let p_r = (p_scaled - (p_lifted - 6755399441055744.0f64));
let p_high = RvAdd::rv_plus((1.6938359250920212e-6f64 * p_r),0.00023459809789509004f64);
let p_low = RvAdd::rv_plus((0.021660849396613134f64 * p_r),1.0f64);
rustv_modules::math::rv_narrow((p_power * RvAdd::rv_plus(p_low,((p_r * p_r) * p_high))))
}
#[inline] pub fn rv_exp(p_value: f32) -> f32 {
if rustv_modules::math::rv_is_nan(p_value) {
return RvAdd::rv_plus(p_value,p_value);
}
if (p_value > 89.0f32) {
return rustv_modules::math::rv_from_bits(2139095040u64);
}
if (p_value < (-104.0f32)) {
return 0.0f32;
}
rv__exp32(rustv_modules::math::rv_widen(p_value))
}
#[inline] pub fn rv_exp_m1(p_value: f32) -> f32 {
rustv_modules::math::rv_narrow(rv_exp_m1_64(rustv_modules::math::rv_widen(p_value)))
}
#[inline] pub fn rv__sinh_small(p_x: f64) -> f64 {
let p_square = (p_x * p_x);
let mut p_series = (1.0f64 / 1.21645100408832e17f64);
p_series = RvAdd::rv_plus((1.0f64 / 355687428096000.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 1307674368000.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 6227020800.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 39916800.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 362880.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 5040.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 120.0f64),(p_square * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 6.0f64),(p_square * p_series));
RvAdd::rv_plus(p_x,((p_x * p_square) * p_series))
}
#[inline] pub fn rv_sinh64(p_value: f64) -> f64 {
let p_x = rustv_modules::math::rv_abs64(p_value);
if (p_x < 1.0f64) {
return rv__sinh_small(p_value);
}
let p_magnitude = (if (p_x >= 20.0f64) {
rv__exp(p_x,0.0f64,false,true)
}
else {
let p_growth = rv_exp64(p_x);
(0.5f64 * (p_growth - (1.0f64 / p_growth)))
}
);
if (p_value < 0.0f64) {
(-Clone::clone(&p_magnitude))
}
else {
Clone::clone(&p_magnitude)
}
}
#[inline] pub fn rv__product_tail(p_x: f64,p_y: f64,p_product: f64) -> f64 {
let p_a = (134217729.0f64 * p_x);
let p_b = (134217729.0f64 * p_y);
let p_xh = (p_a - (p_a - p_x));
let p_yh = (p_b - (p_b - p_y));
let p_xl = (p_x - p_xh);
let p_yl = (p_y - p_yh);
RvAdd::rv_plus(RvAdd::rv_plus(RvAdd::rv_plus(((p_xh * p_yh) - p_product),(p_xh * p_yl)),(p_xl * p_yh)),(p_xl * p_yl))
}
#[inline] pub fn rv__power_log(p_k: f64,p_f: f64) -> (f64,f64,) {
let p_denominator = RvAdd::rv_plus(2.0f64,p_f);
let p_lost = RvAdd::rv_plus((2.0f64 - p_denominator),p_f);
let p_z = (p_f / p_denominator);
let p_used = (p_z * p_denominator);
let p_dz = (((p_f - p_used) - RvAdd::rv_plus(rv__product_tail(p_z,p_denominator,p_used),(p_z * p_lost))) / p_denominator);
let p_square = (p_z * p_z);
let p_cube = (p_z * p_square);
let p_low = RvAdd::rv_plus(rv__product_tail(p_z,p_square,p_cube),(p_z * rv__product_tail(p_z,p_z,p_square)));
let p_third = (p_cube / 3.0f64);
let p_triple = (p_third * 3.0f64);
let p_correction = (RvAdd::rv_plus(((p_cube - p_triple) - rv__product_tail(p_third,3.0f64,p_triple)),p_low) / 3.0f64);
let p_part = RvAdd::rv_plus(p_z,p_third);
let p_small = RvAdd::rv_plus(RvAdd::rv_plus((p_z - p_part),p_third),RvAdd::rv_plus(p_correction,(p_dz / (1.0f64 - p_square))));
let p_tail = RvAdd::rv_plus((2.0f64 * p_small),((p_cube * p_square) * rv__log_series(p_square)));
let p_high = (p_k * 0.6931471803691238f64);
let p_result = RvAdd::rv_plus(p_high,(2.0f64 * p_part));
let p_error = RvAdd::rv_plus(RvAdd::rv_plus((p_high - p_result),(2.0f64 * p_part)),RvAdd::rv_plus(p_tail,(p_k * 1.9082149292705877e-10f64)));
(p_result,p_error,)
}
#[inline] pub fn rv__positive_power(p_base: f64,p_exponent: f64) -> f64 {
if (p_exponent == 0.5f64) {
return rv_sqrt64(p_base);
}
if (p_exponent == 2.0f64) {
return (p_base * p_base);
}
if (p_exponent == (-1.0f64)) {
return (1.0f64 / p_base);
}
let (p_k,p_fraction,) = (rv__log_parts(p_base));
if (p_fraction == 0.0f64) {
let p_power = (Clone::clone(&p_k) * p_exponent);
if (rv__product_tail(Clone::clone(&p_k),p_exponent,Clone::clone(&p_power)) == 0.0f64) {
let p_whole = rustv_modules::math::rv_floor64(Clone::clone(&p_power));
if (p_whole == p_power) {
return rv__exp_scale(p_whole,1.0f64);
}
if (Clone::clone(&p_power) == RvAdd::rv_plus(p_whole,0.5f64)) {
return rv__exp_scale(p_whole,rustv_modules::math::rv_from_bits64(4609047870845172685u64));
}
}
}
let (p_logarithm,p_tail,) = (rv__power_log(Clone::clone(&p_k),Clone::clone(&p_fraction)));
let p_product = (Clone::clone(&p_logarithm) * p_exponent);
let p_error = RvAdd::rv_plus(rv__product_tail(Clone::clone(&p_logarithm),p_exponent,Clone::clone(&p_product)),(Clone::clone(&p_tail) * p_exponent));
rv__exp(p_product,p_error,false,false)
}
#[inline] pub fn rv__signals(p_magnitude: u64,p_infinity: u64,p_quiet: u64) -> bool {
((p_magnitude > p_infinity) && (p_magnitude < p_quiet))
}
#[inline] pub fn rv_pow64(p_value: f64,p_exponent: f64) -> f64 {
if ((p_exponent == 0.0f64) || (p_value == 1.0f64)) {
let p_word = rustv_modules::math::rv_bits64((if (p_exponent == 0.0f64) {
p_value
}
else {
p_exponent
}
));
if rv__signals((p_word & RvInteger::bits(9223372036854775807u64)),9218868437227405312u64,9221120237041090560u64) {
return RvAdd::rv_plus(p_value,p_exponent);
}
return 1.0f64;
}
if (rustv_modules::math::rv_is_nan64(p_value) || rustv_modules::math::rv_is_nan64(p_exponent)) {
return RvAdd::rv_plus(p_value,p_exponent);
}
if (p_exponent == 1.0f64) {
return p_value;
}
let p_base = rustv_modules::math::rv_abs64(p_value);
let p_size = rustv_modules::math::rv_abs64(p_exponent);
let p_infinity = rustv_modules::math::rv_from_bits64(9218868437227405312u64);
if (p_size >= 9.223372036854776e18f64) {
if (p_base == 1.0f64) {
return 1.0f64;
}
return (if ((p_base > 1.0f64) == (p_exponent > 0.0f64)) {
p_infinity
}
else {
0.0f64
}
);
}
let p_negative = (RvInteger::rv_shift_right(rustv_modules::math::rv_bits64(p_value),63u64) != 0u64);
let p_odd = (((p_negative && (p_size < 9007199254740992.0f64)) && (rustv_modules::math::rv_floor64(p_size) == p_size)) && ((rustv_modules::math::rv_saturating_int64(p_size) & RvInteger::bits(1u64)) != 0u64));
if ((p_base == 0.0f64) || (p_base == p_infinity)) {
let p_result = (if ((p_base == p_infinity) == (p_exponent > 0.0f64)) {
p_infinity
}
else {
0.0f64
}
);
return (if p_odd {
(-Clone::clone(&p_result))
}
else {
Clone::clone(&p_result)
}
);
}
if (p_negative && (rustv_modules::math::rv_floor64(p_size) != p_size)) {
return rustv_modules::math::rv_from_bits64(9221120237041090560u64);
}
let p_result = rv__positive_power(p_base,p_exponent);
if p_odd {
(-p_result)
}
else {
p_result
}
}
#[inline] pub fn rv_pow(p_value: f32,p_exponent: f32) -> f32 {
if ((p_exponent == 0.0f32) || (p_value == 1.0f32)) {
let p_word = rustv_modules::math::rv_bits((if (p_exponent == 0.0f32) {
p_value
}
else {
p_exponent
}
));
if rv__signals((p_word & RvInteger::bits(2147483647u64)),2139095040u64,2143289344u64) {
return RvAdd::rv_plus(p_value,p_exponent);
}
return 1.0f32;
}
rustv_modules::math::rv_narrow(rv_pow64(rustv_modules::math::rv_widen(p_value),rustv_modules::math::rv_widen(p_exponent)))
}
pub(crate) fn rv_invalid_bounds(p_lower: f64,p_upper: f64) -> f64 { host::rv_invalid_bounds(p_lower,p_upper) }
#[inline] pub fn rv_clamp64(p_value: f64,p_lower: f64,p_upper: f64) -> f64 {
if (p_lower <= p_upper) {
if (p_value < p_lower) {
return p_lower;
}
if (p_value > p_upper) {
return p_upper;
}
return p_value;
}
rv_invalid_bounds(p_lower,p_upper)
}

}
pub use self::source_1::{rv__square_tail, rv_sqrt64, rv__sqrt_single, rv__norm, rv_hypot64, rv_hypot, rv__log_series, rv__log_tail, rv__log_parts, rv__natural_log, rv__log_base, rv__log, rv_ln64, rv_log2_64, rv_log10_64, rv_ln_1p64, rv_ln, rv_ln_1p, rv_log2, rv_log10, rv__exp_tail, rv__exp_scale, rv__exp, rv_exp64, rv_exp_m1_64, rv__fraction32, rv__exp32, rv_exp, rv_exp_m1, rv__sinh_small, rv_sinh64, rv__product_tail, rv__power_log, rv__positive_power, rv__signals, rv_pow64, rv_pow, rv_clamp64};
pub(crate) use self::source_1::{rv_invalid_bounds};
mod source_2 { use super::*;
#[inline] pub fn rv__octant(p_index: u64,p_offset: f64) -> f64 {
match p_index {
0u64 => {
p_offset
}
1u64 => {
RvAdd::rv_plus((rustv_modules::math::rv_pi64() * 0.25f64),RvAdd::rv_plus(p_offset,3.061616997868383e-17f64))
}
2u64 => {
RvAdd::rv_plus((rustv_modules::math::rv_pi64() * 0.5f64),RvAdd::rv_plus(p_offset,6.123233995736766e-17f64))
}
3u64 => {
RvAdd::rv_plus(2.356194490192345f64,RvAdd::rv_plus(p_offset,9.184850993605148e-17f64))
}
_ => {
RvAdd::rv_plus(rustv_modules::math::rv_pi64(),RvAdd::rv_plus(p_offset,1.2246467991473532e-16f64))
}
}
}
#[inline] pub fn rv__atan_small(p_x: f64) -> f64 {
let p_square = (p_x * p_x);
let p_fourth = (p_square * p_square);
let mut p_odd = (1.0f64 / 47.0f64);
let mut p_even = (1.0f64 / 49.0f64);
p_odd = RvAdd::rv_plus((1.0f64 / 43.0f64),(p_fourth * p_odd));
p_even = RvAdd::rv_plus((1.0f64 / 45.0f64),(p_fourth * p_even));
p_odd = RvAdd::rv_plus((1.0f64 / 39.0f64),(p_fourth * p_odd));
p_even = RvAdd::rv_plus((1.0f64 / 41.0f64),(p_fourth * p_even));
p_odd = RvAdd::rv_plus((1.0f64 / 35.0f64),(p_fourth * p_odd));
p_even = RvAdd::rv_plus((1.0f64 / 37.0f64),(p_fourth * p_even));
p_odd = RvAdd::rv_plus((1.0f64 / 31.0f64),(p_fourth * p_odd));
p_even = RvAdd::rv_plus((1.0f64 / 33.0f64),(p_fourth * p_even));
p_odd = RvAdd::rv_plus((1.0f64 / 27.0f64),(p_fourth * p_odd));
p_even = RvAdd::rv_plus((1.0f64 / 29.0f64),(p_fourth * p_even));
p_odd = RvAdd::rv_plus((1.0f64 / 23.0f64),(p_fourth * p_odd));
p_even = RvAdd::rv_plus((1.0f64 / 25.0f64),(p_fourth * p_even));
p_odd = RvAdd::rv_plus((1.0f64 / 19.0f64),(p_fourth * p_odd));
p_even = RvAdd::rv_plus((1.0f64 / 21.0f64),(p_fourth * p_even));
p_odd = RvAdd::rv_plus((1.0f64 / 15.0f64),(p_fourth * p_odd));
p_even = RvAdd::rv_plus((1.0f64 / 17.0f64),(p_fourth * p_even));
p_odd = RvAdd::rv_plus((1.0f64 / 11.0f64),(p_fourth * p_odd));
p_even = RvAdd::rv_plus((1.0f64 / 13.0f64),(p_fourth * p_even));
p_odd = RvAdd::rv_plus((1.0f64 / 7.0f64),(p_fourth * p_odd));
p_even = RvAdd::rv_plus((1.0f64 / 9.0f64),(p_fourth * p_even));
p_odd = RvAdd::rv_plus((1.0f64 / 3.0f64),(p_fourth * p_odd));
p_even = RvAdd::rv_plus((1.0f64 / 5.0f64),(p_fourth * p_even));
RvAdd::rv_plus(p_x,((p_x * p_square) * ((p_square * p_even) - p_odd)))
}
#[inline] pub fn rv_atan2_64(p_y: f64,p_x: f64) -> f64 {
if (rustv_modules::math::rv_is_nan64(p_x) || rustv_modules::math::rv_is_nan64(p_y)) {
return RvAdd::rv_plus(p_x,p_y);
}
let p_below = (RvInteger::rv_shift_right(rustv_modules::math::rv_bits64(p_y),63u64) != 0u64);
let p_left = (RvInteger::rv_shift_right(rustv_modules::math::rv_bits64(p_x),63u64) != 0u64);
if (p_y == 0.0f64) {
if (!{ let operand: bool = p_left; operand }) {
return p_y;
}
return (if p_below {
(-rustv_modules::math::rv_pi64())
}
else {
rustv_modules::math::rv_pi64()
}
);
}
let p_a = rustv_modules::math::rv_abs64(p_x);
let p_b = rustv_modules::math::rv_abs64(p_y);
let p_vertical = (p_b > p_a);
let p_ratio = (if (p_a == p_b) {
1.0f64
}
else if p_vertical {
(p_a / p_b)
}
else {
(p_b / p_a)
}
);
let p_diagonal = (p_ratio > 0.41421356237309503f64);
let p_base = (if p_diagonal {
1u64
}
else if p_vertical {
2u64
}
else {
0u64
}
);
let p_small = (if p_diagonal {
((Clone::clone(&p_ratio) - 1.0f64) / RvAdd::rv_plus(Clone::clone(&p_ratio),1.0f64))
}
else {
Clone::clone(&p_ratio)
}
);
let p_angle = rv__atan_small(Clone::clone(&p_small));
let p_index = (if p_left {
(4u64 - Clone::clone(&p_base))
}
else {
Clone::clone(&p_base)
}
);
let p_positive = rv__octant(Clone::clone(&p_index),(if (p_vertical != p_left) {
(-p_angle)
}
else {
p_angle
}
));
if p_below {
(-p_positive)
}
else {
p_positive
}
}
#[inline] pub fn rv__complement(p_value: f64) -> f64 {
if (rustv_modules::math::rv_abs64(p_value) < 0.5f64) {
return rustv_modules::math::rv_sqrt64((1.0f64 - (p_value * p_value)));
}
rustv_modules::math::rv_sqrt64(((1.0f64 - p_value) * RvAdd::rv_plus(1.0f64,p_value)))
}
#[inline] pub fn rv_asin64(p_value: f64) -> f64 {
rv_atan2_64(p_value,rv__complement(p_value))
}
#[inline] pub fn rv_acos64(p_value: f64) -> f64 {
rv_atan2_64(rv__complement(p_value),p_value)
}
#[inline] pub fn rv_asin(p_value: f32) -> f32 {
rustv_modules::math::rv_narrow(rv_asin64(rustv_modules::math::rv_widen(p_value)))
}
#[inline] pub fn rv_acos(p_value: f32) -> f32 {
rustv_modules::math::rv_narrow(rv_acos64(rustv_modules::math::rv_widen(p_value)))
}
#[inline] pub fn rv_atan2(p_y: f32,p_x: f32) -> f32 {
rustv_modules::math::rv_narrow(rv_atan2_64(rustv_modules::math::rv_widen(p_y),rustv_modules::math::rv_widen(p_x)))
}
#[inline] pub fn rv__turn_digit(p_index: u64) -> u64 {
match p_index {
4u64 => {
42722829u64
}
5u64 => {
48555073u64
}
6u64 => {
21659401u64
}
7u64 => {
56087029u64
}
8u64 => {
13858563u64
}
9u64 => {
28715353u64
}
10u64 => {
38736100u64
}
11u64 => {
4324945u64
}
12u64 => {
26128250u64
}
13u64 => {
62674459u64
}
14u64 => {
29957006u64
}
15u64 => {
37899730u64
}
16u64 => {
58726692u64
}
17u64 => {
49193117u64
}
18u64 => {
6588223u64
}
19u64 => {
35515164u64
}
20u64 => {
46442140u64
}
21u64 => {
65964067u64
}
22u64 => {
24988590u64
}
23u64 => {
54822121u64
}
24u64 => {
41009306u64
}
25u64 => {
54917092u64
}
26u64 => {
5137525u64
}
27u64 => {
37323603u64
}
28u64 => {
15192690u64
}
29u64 => {
4585659u64
}
30u64 => {
58608142u64
}
31u64 => {
52426903u64
}
32u64 => {
67074070u64
}
33u64 => {
25231090u64
}
34u64 => {
63202006u64
}
35u64 => {
34237727u64
}
36u64 => {
28629499u64
}
37u64 => {
15891632u64
}
38u64 => {
40752081u64
}
39u64 => {
37709470u64
}
40u64 => {
25143477u64
}
41u64 => {
55737260u64
}
42u64 => {
33225084u64
}
43u64 => {
24853767u64
}
44u64 => {
15195689u64
}
45u64 => {
19476134u64
}
46u64 => {
50255852u64
}
47u64 => {
18845021u64
}
48u64 => {
2185228u64
}
49u64 => {
50622407u64
}
_ => {
0u64
}
}
}
#[inline] pub fn rv__turn_product(p_high: u64,p_middle: u64,p_low: u64) -> (f64,f64,) {
let p_a = (rustv_modules::math::rv_real(p_high) * 2.220446049250313e-16f64);
let p_b = (rustv_modules::math::rv_real(p_middle) * 4.930380657631324e-32f64);
let p_c = (rustv_modules::math::rv_real(p_low) * 1.0947644252537633e-47f64);
let p_head = RvAdd::rv_plus(p_a,p_b);
let p_residual = RvAdd::rv_plus(RvAdd::rv_plus((p_a - p_head),p_b),p_c);
let p_split = (p_head * 134217729.0f64);
let p_upper = (p_split - (p_split - p_head));
let p_lead = (p_upper * 1.5707963109016418f64);
let p_error = RvAdd::rv_plus(((p_head - p_upper) * 1.5707963109016418f64),RvAdd::rv_plus((p_head * 1.5893254773528196e-8f64),(p_residual * (rustv_modules::math::rv_pi64() * 0.5f64))));
let p_angle = RvAdd::rv_plus(p_lead,p_error);
(p_angle,RvAdd::rv_plus((p_lead - p_angle),p_error),)
}
#[inline] pub fn rv__wide_angle(p_value: f64) -> (u64,f64,f64,) {
let p_word = rustv_modules::math::rv_bits64(p_value);
let p_mantissa = ((p_word & RvInteger::bits(4503599627370495u64)) | RvInteger::bits(4503599627370496u64));
let p_mask = 67108863u64;
let p_upper = RvInteger::rv_shift_right(p_mantissa,26u64);
let p_lower = (p_mantissa & RvInteger::bits(p_mask));
let p_exponent = (RvInteger::rv_shift_right(p_word,52u64) - 997u64);
let p_start = (p_exponent / 26u64);
let p_shift = (p_exponent % 26u64);
let mut p_carry = 0u64;
let mut p_next = 0u64;
let mut p_following = rv__turn_digit(RvAdd::rv_plus(p_start,9u64));
let mut p_high = 0u64;
let mut p_middle = 0u64;
let mut p_low = 0u64;
let mut p_turn = 0u64;
for p_i in RvInteger::rv_range(0u64, 9u64) {
let p_offset = (8u64 - p_i);
let p_current = rv__turn_digit(RvAdd::rv_plus(p_start,p_offset));
let p_piece = RvAdd::rv_plus(RvAdd::rv_plus((p_following * p_upper),(p_current * p_lower)),p_carry);
let p_limb = (p_piece & RvInteger::bits(p_mask));
let p_digit = ((RvInteger::rv_shift_left(p_limb,p_shift) & RvInteger::bits(p_mask)) | RvInteger::bits(RvInteger::rv_shift_right(p_next,(26u64 - p_shift))));
match p_offset {
0u64 => {
p_turn = (p_digit & RvInteger::bits(3u64));
}
1u64 => {
p_high = (p_high | RvInteger::bits(RvInteger::rv_shift_left(p_digit,26u64)));
}
2u64 => {
p_high = p_digit;
}
3u64 => {
p_middle = (p_middle | RvInteger::bits(RvInteger::rv_shift_left(p_digit,26u64)));
}
4u64 => {
p_middle = p_digit;
}
5u64 => {
p_low = (p_low | RvInteger::bits(RvInteger::rv_shift_left(p_digit,26u64)));
}
6u64 => {
p_low = p_digit;
}
_ => {
}
}
p_carry = RvInteger::rv_shift_right(p_piece,26u64);
p_next = p_limb;
p_following = p_current;
}
if (p_high < 2251799813685248u64) {
let (p_angle,p_tail,) = (rv__turn_product(p_high,p_middle,p_low));
return (p_turn,p_angle,p_tail,);
}
let p_full = 4503599627370495u64;
let (p_angle,p_tail,) = (rv__turn_product((p_full - p_high),(p_full - p_middle),(p_full - p_low)));
((RvAdd::rv_plus(p_turn,1u64) & RvInteger::bits(3u64)),(-Clone::clone(&p_angle)),(-Clone::clone(&p_tail)),)
}
#[inline] pub fn rv__angle(p_value: f64) -> (u64,f64,f64,) {
if (p_value <= (rustv_modules::math::rv_pi64() * 0.25f64)) {
return (0u64,p_value,0.0f64,);
}
if (p_value >= 524288.0f64) {
return rv__wide_angle(p_value);
}
let p_two_over_pi = rustv_modules::math::rv_from_bits64(4603909380684499075u64);
let p_count = rustv_modules::math::rv_round64((p_value * p_two_over_pi));
let p_high = (p_value - (p_count * 1.5707963267341256f64));
let p_low = (p_count * 6.077100506303966e-11f64);
let p_lead = (p_high - p_low);
let p_tail = (((p_high - p_lead) - p_low) - (p_count * 2.0222662487959506e-21f64));
let p_angle = RvAdd::rv_plus(p_lead,p_tail);
((rustv_modules::math::rv_saturating_int64(p_count) & RvInteger::bits(3u64)),p_angle,RvAdd::rv_plus((p_lead - p_angle),p_tail),)
}
#[inline] pub fn rv__sine(p_x: f64,p_tail: f64) -> f64 {
let p_z = (p_x * p_x);
let mut p_series = ((-1.0f64) / 1.21645100408832e17f64);
p_series = RvAdd::rv_plus((1.0f64 / 355687428096000.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus(((-1.0f64) / 1307674368000.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 6227020800.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus(((-1.0f64) / 39916800.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 362880.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus(((-1.0f64) / 5040.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 120.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus(((-1.0f64) / 6.0f64),(p_z * p_series));
RvAdd::rv_plus(p_x,RvAdd::rv_plus(((p_x * p_z) * p_series),((1.0f64 - (0.5f64 * p_z)) * p_tail)))
}
#[inline] pub fn rv__cosine(p_x: f64,p_tail: f64) -> f64 {
let p_z = (p_x * p_x);
let mut p_series = (1.0f64 / 2.43290200817664e18f64);
p_series = RvAdd::rv_plus(((-1.0f64) / 6402373705728000.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 20922789888000.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus(((-1.0f64) / 87178291200.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 479001600.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus(((-1.0f64) / 3628800.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 40320.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus(((-1.0f64) / 720.0f64),(p_z * p_series));
p_series = RvAdd::rv_plus((1.0f64 / 24.0f64),(p_z * p_series));
let p_half = (p_z * 0.5f64);
let p_main = (1.0f64 - p_half);
let p_error = ((1.0f64 - p_main) - p_half);
RvAdd::rv_plus(p_main,RvAdd::rv_plus(p_error,(((p_z * p_z) * p_series) - (p_x * p_tail))))
}
#[inline] pub fn rv__circle(p_value: f64,p_cosine: bool) -> f64 {
if (!{ let operand: bool = rustv_modules::math::rv_finite64(p_value); operand }) {
return rustv_modules::math::rv_from_bits64(9221120237041090560u64);
}
let (p_turn,p_x,p_tail,) = (rv__angle(rustv_modules::math::rv_abs64(p_value)));
let p_quarter = (if p_cosine {
(RvAdd::rv_plus(Clone::clone(&p_turn),1u64) & RvInteger::bits(3u64))
}
else {
Clone::clone(&p_turn)
}
);
let p_result = (if ((Clone::clone(&p_quarter) & RvInteger::bits(1u64)) == 0u64) {
rv__sine(Clone::clone(&p_x),Clone::clone(&p_tail))
}
else {
rv__cosine(Clone::clone(&p_x),Clone::clone(&p_tail))
}
);
let p_invert = ((!{ let operand: bool = p_cosine; operand }) && (RvInteger::rv_shift_right(rustv_modules::math::rv_bits64(p_value),63u64) != 0u64));
if ((p_quarter >= 2u64) != p_invert) {
(-Clone::clone(&p_result))
}
else {
Clone::clone(&p_result)
}
}
#[inline] pub fn rv_sin64(p_angle: f64) -> f64 {
rv__circle(p_angle,false)
}
#[inline] pub fn rv_cos64(p_angle: f64) -> f64 {
rv__circle(p_angle,true)
}
#[inline] pub fn rv__orient(p_turn: u64,p_negative: bool,p_sine: f64,p_cosine: f64) -> (f64,f64,) {
let (p_s,p_c,) = ((match p_turn {
0u64 => {
(p_sine,p_cosine,)
}
1u64 => {
(p_cosine,(-p_sine),)
}
2u64 => {
((-p_sine),(-p_cosine),)
}
_ => {
((-p_cosine),p_sine,)
}
}
));
((if p_negative {
(-Clone::clone(&p_s))
}
else {
Clone::clone(&p_s)
}
),Clone::clone(&p_c),)
}
#[inline] pub fn rv_sin_cos64(p_angle: f64) -> (f64,f64,) {
if (!{ let operand: bool = rustv_modules::math::rv_finite64(p_angle); operand }) {
let p_nan = rustv_modules::math::rv_from_bits64(9221120237041090560u64);
return (p_nan,p_nan,);
}
let (p_turn,p_x,p_tail,) = (rv__angle(rustv_modules::math::rv_abs64(p_angle)));
rv__orient(Clone::clone(&p_turn),(RvInteger::rv_shift_right(rustv_modules::math::rv_bits64(p_angle),63u64) != 0u64),rv__sine(Clone::clone(&p_x),Clone::clone(&p_tail)),rv__cosine(Clone::clone(&p_x),Clone::clone(&p_tail)))
}
#[inline] pub fn rv_tan64(p_angle: f64) -> f64 {
if (!{ let operand: bool = rustv_modules::math::rv_finite64(p_angle); operand }) {
return rustv_modules::math::rv_from_bits64(9221120237041090560u64);
}
let (p_turn,p_x,p_tail,) = (rv__angle(rustv_modules::math::rv_abs64(p_angle)));
let p_sine = rv__sine(Clone::clone(&p_x),Clone::clone(&p_tail));
let p_cosine = rv__cosine(Clone::clone(&p_x),Clone::clone(&p_tail));
let p_result = (if ((Clone::clone(&p_turn) & RvInteger::bits(1u64)) == 0u64) {
(p_sine / p_cosine)
}
else {
((-p_cosine) / p_sine)
}
);
if (RvInteger::rv_shift_right(rustv_modules::math::rv_bits64(p_angle),63u64) != 0u64) {
(-Clone::clone(&p_result))
}
else {
Clone::clone(&p_result)
}
}
#[inline] pub fn rv__wave32(p_x: f64,p_cosine: bool) -> f64 {
let p_square = (p_x * p_x);
if p_cosine {
let p_fourth = (p_square * p_square);
let p_low = RvAdd::rv_plus((1.0f64 - (p_square * 0.49999999725108224f64)),(p_fourth * 0.041666623324344516f64));
let p_high = RvAdd::rv_plus((-0.001388676379437604f64),(p_square * 2.4390450703564542e-5f64));
return RvAdd::rv_plus(p_low,((p_fourth * p_square) * p_high));
}
let p_cube = (p_x * p_square);
let p_low = (p_x - (p_cube * 0.16666654943701084f64));
let p_high = (0.008332178146138854f64 - (p_square * 0.00019517298981385725f64));
RvAdd::rv_plus(p_low,((p_cube * p_square) * p_high))
}
#[inline] pub fn rv__turn32(p_size: u64) -> (u64,f64,) {
let p_magnitude = rustv_modules::math::rv_from_bits64(RvAdd::rv_plus(RvInteger::rv_shift_left(p_size,29u64),4035225266123964416u64));
if (p_magnitude <= (rustv_modules::math::rv_pi64() * 0.25f64)) {
return (0u64,p_magnitude,);
}
if (p_magnitude >= 120.0f64) {
let (p_quadrant,p_reduced,_,) = (rv__angle(p_magnitude));
return (p_quadrant,p_reduced,);
}
let p_turns = (p_magnitude * rustv_modules::math::rv_from_bits64(4603909380684499075u64));
let p_unit = 4503599627370496.0f64;
let p_shifted = RvAdd::rv_plus(p_turns,p_unit);
let p_count = (p_shifted - p_unit);
let p_quadrant = (rustv_modules::math::rv_bits64(p_shifted) & RvInteger::bits(3u64));
let p_high = 1.5707963267341256f64;
let p_low = ((rustv_modules::math::rv_pi64() * 0.5f64) - p_high);
(p_quadrant,((p_magnitude - (p_count * p_high)) - (p_count * p_low)),)
}
#[inline] pub fn rv__circle32(p_angle: f32,p_cosine: bool) -> f32 {
let p_word = rustv_modules::math::rv_bits(p_angle);
let p_size = (p_word & RvInteger::bits(2147483647u64));
if (p_size >= 2139095040u64) {
return rustv_modules::math::rv_from_bits(2143289344u64);
}
if (p_size < 964689920u64) {
return (if p_cosine {
1.0f32
}
else {
p_angle
}
);
}
let (p_quadrant,p_x,) = (rv__turn32(p_size));
let p_turn = (if p_cosine {
(RvAdd::rv_plus(Clone::clone(&p_quadrant),1u64) & RvInteger::bits(3u64))
}
else {
Clone::clone(&p_quadrant)
}
);
let p_wave = rv__wave32(Clone::clone(&p_x),((Clone::clone(&p_turn) & RvInteger::bits(1u64)) != 0u64));
let p_negative = ((p_turn >= 2u64) != ((!{ let operand: bool = p_cosine; operand }) && (RvInteger::rv_shift_right(p_word,31u64) != 0u64)));
rustv_modules::math::rv_narrow((if p_negative {
(-p_wave)
}
else {
p_wave
}
))
}
#[inline] pub fn rv_sin(p_angle: f32) -> f32 {
rv__circle32(p_angle,false)
}
#[inline] pub fn rv_cos(p_angle: f32) -> f32 {
rv__circle32(p_angle,true)
}
#[inline] pub fn rv_sin_cos(p_angle: f32) -> (f32,f32,) {
let p_word = rustv_modules::math::rv_bits(p_angle);
let p_size = (p_word & RvInteger::bits(2147483647u64));
if (p_size >= 2139095040u64) {
let p_nan = rustv_modules::math::rv_from_bits(2143289344u64);
return (p_nan,p_nan,);
}
if (p_size < 964689920u64) {
return (p_angle,1.0f32,);
}
let (p_turn,p_x,) = (rv__turn32(p_size));
let (p_s,p_c,) = (rv__orient(Clone::clone(&p_turn),(RvInteger::rv_shift_right(p_word,31u64) != 0u64),rv__wave32(Clone::clone(&p_x),false),rv__wave32(Clone::clone(&p_x),true)));
(rustv_modules::math::rv_narrow(p_s),rustv_modules::math::rv_narrow(p_c),)
}
#[inline] pub fn rv_tan(p_angle: f32) -> f32 {
rustv_modules::math::rv_narrow(rv_tan64(rustv_modules::math::rv_widen(p_angle)))
}

}
pub use self::source_2::{rv__octant, rv__atan_small, rv_atan2_64, rv__complement, rv_asin64, rv_acos64, rv_asin, rv_acos, rv_atan2, rv__turn_digit, rv__turn_product, rv__wide_angle, rv__angle, rv__sine, rv__cosine, rv__circle, rv_sin64, rv_cos64, rv__orient, rv_sin_cos64, rv_tan64, rv__wave32, rv__turn32, rv__circle32, rv_sin, rv_cos, rv_sin_cos, rv_tan};

/*
RustV's single-precision sine, cosine and exponential use polynomial
coefficients from Arm Optimized Routines, math/scalar/sincosf_data.c and
math/scalar/ha/exp2f_data.c. The reduction and evaluation code is RustV.
https://github.com/ARM-software/optimized-routines/tree/6af9c3ffa027a5095cea10cc920a969bffd93ba2/math/scalar

Copyright (c) 2018-2026, Arm Limited. (sine and cosine coefficients)
Copyright (c) 2017-2026, Arm Limited. (exponential coefficients)

MIT License

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
*/


use std::convert::TryFrom as _;

}
}
mod source_0 { use super::*;
pub type rv__Block = RvArray<u32,16>;
#[derive(Clone)] pub struct rv__Digest<rv_T: Clone> { pub p_words: rv_T,pub p_tail: rv__Block,pub p_size: u64 }
 pub fn rv__Digest<rv_T: Clone>(p_words: rv_T,p_tail: rv__Block,p_size: u64) -> rv__Digest<rv_T> { rv__Digest { p_words,p_tail,p_size } }
#[inline] pub fn rv__digest_word(p_value: u64) -> u32 {
rv_option_unwrap_or(rv_to_u32(p_value),0u32)
}
#[inline] pub fn rv__digest_feed<rv_T: Clone>(p_state: rv__Digest<rv_T>,p_size: u64,p_read: impl Fn(u64) -> u64,p_compress: impl Fn(rv_T,rv__Block) -> rv_T) -> rv__Digest<rv_T> {
let mut p_words = Clone::clone(&p_state.p_words);
let mut p_block = Clone::clone(&p_state.p_tail);
let mut p_used = (p_state.p_size & RvInteger::bits(63u64));
let mut p_i = 0u64;
while (p_i < p_size) {
if ((p_used == 0u64) && ((p_size - p_i) >= 64u64)) {
while ((p_size - p_i) >= 64u64) {
for p_j in RvInteger::rv_range(0u64, 16u64) {
{let index_158: u64 = p_j; let rhs = rv__digest_word((((RvInteger::rv_shift_left(p_read(p_i),24u64) | RvInteger::bits(RvInteger::rv_shift_left(p_read(RvAdd::rv_plus(p_i,1u64)),16u64))) | RvInteger::bits(RvInteger::rv_shift_left(p_read(RvAdd::rv_plus(p_i,2u64)),8u64))) | RvInteger::bits(p_read(RvAdd::rv_plus(p_i,3u64))))); RvWriteIndex::update(&mut p_block,index_158,|item| *item = rhs);}
{let rhs = 4u64; RvAdd::rv_add_assign(&mut p_i, rhs);}
}
p_words = p_compress(p_words,Clone::clone(&p_block));
}
p_block = RvArray::<_,16>::repeat(0u32);
continue;
}
let p_index = RvInteger::rv_shift_right(p_used,2u64);
{let index_242: u64 = p_index; let rhs = ((p_block).element(p_index) | RvInteger::bits(RvInteger::rv_shift_left(rv__digest_word(p_read(p_i)),(24u64 - RvInteger::rv_shift_left((p_used & RvInteger::bits(3u64)),3u64))))); RvWriteIndex::update(&mut p_block,index_242,|item| *item = rhs);}
{let rhs = 1u64; RvAdd::rv_add_assign(&mut p_used, rhs);}
{let rhs = 1u64; RvAdd::rv_add_assign(&mut p_i, rhs);}
if (p_used == 64u64) {
p_words = p_compress(p_words,Clone::clone(&p_block));
p_block = RvArray::<_,16>::repeat(0u32);
p_used = 0u64;
}
}
rv__Digest(p_words,p_block,rustv_modules::math::rv_wrapping_add(p_state.p_size,p_size))
}
#[inline] pub fn rv__digest_finish<rv_T: Clone>(p_state: rv__Digest<rv_T>,p_compress: impl Fn(rv_T,rv__Block) -> rv_T) -> rv_T {
let mut p_words = Clone::clone(&p_state.p_words);
let mut p_block = Clone::clone(&p_state.p_tail);
let p_used = (p_state.p_size & RvInteger::bits(63u64));
let p_index = RvInteger::rv_shift_right(p_used,2u64);
{let index_393: u64 = p_index; let rhs = ((p_block).element(p_index) | RvInteger::bits(RvInteger::rv_shift_left(128u32,(24u64 - RvInteger::rv_shift_left((p_used & RvInteger::bits(3u64)),3u64))))); RvWriteIndex::update(&mut p_block,index_393,|item| *item = rhs);}
if (p_used >= 56u64) {
p_words = p_compress(p_words,Clone::clone(&p_block));
p_block = RvArray::<_,16>::repeat(0u32);
}
{let index_448: u64 = 14u64; let rhs = rv__digest_word((RvInteger::rv_shift_right(p_state.p_size,29u64) & RvInteger::bits(4294967295u64))); RvWriteIndex::update(&mut p_block,index_448,|item| *item = rhs);}
{let index_467: u64 = 15u64; let rhs = rv__digest_word((RvInteger::rv_shift_left(p_state.p_size,3u64) & RvInteger::bits(4294967295u64))); RvWriteIndex::update(&mut p_block,index_467,|item| *item = rhs);}
p_compress(p_words,p_block)
}

}
pub use self::source_0::{rv__Block, rv__Digest, rv__digest_word, rv__digest_feed, rv__digest_finish};
mod source_1 { use super::*;
pub type rv_Sha1Words = RvArray<u32,5>;
pub type rv__Sha1 = rv__Digest<rv_Sha1Words>;
#[inline] pub fn rv__sha1_start() -> rv__Sha1 {
rv__Digest(RvArray::<_,5>([1732584193u32,4023233417u32,2562383102u32,271733878u32,3285377520u32]),RvArray::<_,16>::repeat(0u32),0u64)
}
#[inline] pub fn rv__sha1_step(p_cur: rv_Sha1Words,p_term: u32,p_word: u32) -> rv_Sha1Words {
let p_sum = rustv_modules::math::rv_wrapping_add(rustv_modules::math::rv_rotate_left((p_cur).element(0u64),5u64),p_term);
let p_next = rustv_modules::math::rv_wrapping_add(rustv_modules::math::rv_wrapping_add((p_cur).element(4u64),p_word),Clone::clone(&p_sum));
RvArray::<_,5>([Clone::clone(&p_next),(p_cur).element(0u64),rustv_modules::math::rv_rotate_left((p_cur).element(1u64),30u64),(p_cur).element(2u64),(p_cur).element(3u64)])
}
#[inline] pub fn rv__sha1_block(p_state: rv_Sha1Words,p_block: rv__Block) -> rv_Sha1Words {
let mut p_schedule = RvArray::<_,80>::repeat(0u32);
for p_i in RvInteger::rv_range(0u64, 16u64) {
{let index_180: u64 = p_i; let rhs = (p_block).element(p_i); RvWriteIndex::update(&mut p_schedule,index_180,|item| *item = rhs);}
}
for p_i in RvInteger::rv_range(16u64, 80u64) {
let p_mix = ((((p_schedule).element((p_i - 3u64)) ^ RvInteger::bits((p_schedule).element((p_i - 8u64)))) ^ RvInteger::bits((p_schedule).element((p_i - 14u64)))) ^ RvInteger::bits((p_schedule).element((p_i - 16u64))));
{let index_229: u64 = p_i; let rhs = rustv_modules::math::rv_rotate_left(Clone::clone(&p_mix),1u64); RvWriteIndex::update(&mut p_schedule,index_229,|item| *item = rhs);}
}
let mut p_v = Clone::clone(&p_state);
for p_i in RvInteger::rv_range(0u64, 20u64) {
let p_choose = (((p_v).element(1u64) & RvInteger::bits((p_v).element(2u64))) | RvInteger::bits(((!RvInteger::bits((p_v).element(1u64))) & RvInteger::bits((p_v).element(3u64)))));
p_v = rv__sha1_step(Clone::clone(&p_v),rustv_modules::math::rv_wrapping_add(p_choose,1518500249u32),(p_schedule).element(p_i));
}
for p_i in RvInteger::rv_range(20u64, 40u64) {
p_v = rv__sha1_step(Clone::clone(&p_v),rustv_modules::math::rv_wrapping_add((((p_v).element(1u64) ^ RvInteger::bits((p_v).element(2u64))) ^ RvInteger::bits((p_v).element(3u64))),1859775393u32),(p_schedule).element(p_i));
}
for p_i in RvInteger::rv_range(40u64, 60u64) {
let p_majority = ((((p_v).element(1u64) & RvInteger::bits((p_v).element(2u64))) | RvInteger::bits(((p_v).element(1u64) & RvInteger::bits((p_v).element(3u64))))) | RvInteger::bits(((p_v).element(2u64) & RvInteger::bits((p_v).element(3u64)))));
p_v = rv__sha1_step(Clone::clone(&p_v),rustv_modules::math::rv_wrapping_add(p_majority,2400959708u32),(p_schedule).element(p_i));
}
for p_i in RvInteger::rv_range(60u64, 80u64) {
p_v = rv__sha1_step(Clone::clone(&p_v),rustv_modules::math::rv_wrapping_add((((p_v).element(1u64) ^ RvInteger::bits((p_v).element(2u64))) ^ RvInteger::bits((p_v).element(3u64))),3395469782u32),(p_schedule).element(p_i));
}
for p_i in RvInteger::rv_range(0u64, 5u64) {
{let index_468: u64 = p_i; let rhs = rustv_modules::math::rv_wrapping_add((p_state).element(p_i),(p_v).element(p_i)); RvWriteIndex::update(&mut p_v,index_468,|item| *item = rhs);}
}
p_v
}
#[inline] pub fn rv__sha1_feed(p_state: rv__Sha1,p_size: u64,p_read: impl Fn(u64) -> u64) -> rv__Sha1 {
rv__digest_feed(p_state,p_size,&p_read as &dyn Fn(_) -> _,rv__sha1_block)
}
#[inline] pub fn rv__sha1_finish(p_state: rv__Sha1) -> rv_Sha1Words {
rv__digest_finish(p_state,rv__sha1_block)
}
#[inline] pub fn rv__sha1_render(p_digest: rv_Sha1Words) -> String {
let mut p_out = String::from("");
for p_i in RvInteger::rv_range(0u64, 5u64) {
{let rhs = { let mut output = String::new();{ use ::std::fmt::Write as _; let part = RvIntegerPart::integer((p_digest).element(p_i)); write!(output, "{:08x}", part).unwrap(); }output }; RvAdd::rv_add_assign(&mut p_out, rhs);}
}
p_out
}
#[inline] pub fn rv__sha1_hex(p_state: rv__Sha1) -> String {
rv__sha1_render(rv__sha1_finish(p_state))
}
#[inline] pub fn rv__sha1_stamp(p_state: rv__Sha1) -> (String,u64,) {
let p_words = rv__sha1_finish(Clone::clone(&p_state));
let p_prefix = (RvInteger::rv_shift_left(rv_option_unwrap_or(::core::option::Option::Some(<u64>::from((p_words).element(0u64))),0u64),32u64) | RvInteger::bits(rv_option_unwrap_or(::core::option::Option::Some(<u64>::from((p_words).element(1u64))),0u64)));
(rv__sha1_render(p_words),rustv_modules::math::rv_swap_bytes64(p_prefix),)
}

}
pub use self::source_1::{rv_Sha1Words, rv__Sha1, rv__sha1_start, rv__sha1_step, rv__sha1_block, rv__sha1_feed, rv__sha1_finish, rv__sha1_render, rv__sha1_hex, rv__sha1_stamp};
mod source_2 { use super::*;
pub type rv__Words256 = RvArray<u32,8>;
pub type rv__Sha256 = rv__Digest<rv__Words256>;
#[inline] pub fn rv__sha256_start() -> rv__Sha256 {
let p_initial = RvArray::<_,8>([1779033703u32,3144134277u32,1013904242u32,2773480762u32,1359893119u32,2600822924u32,528734635u32,1541459225u32]);
rv__Digest(Clone::clone(&p_initial),RvArray::<_,16>::repeat(0u32),0u64)
}
#[inline] pub fn rv__sha256_block(p_state: rv__Words256,p_block: rv__Block) -> rv__Words256 {
let p_constants = RvArray::<_,64>([1116352408u32,1899447441u32,3049323471u32,3921009573u32,961987163u32,1508970993u32,2453635748u32,2870763221u32,3624381080u32,310598401u32,607225278u32,1426881987u32,1925078388u32,2162078206u32,2614888103u32,3248222580u32,3835390401u32,4022224774u32,264347078u32,604807628u32,770255983u32,1249150122u32,1555081692u32,1996064986u32,2554220882u32,2821834349u32,2952996808u32,3210313671u32,3336571891u32,3584528711u32,113926993u32,338241895u32,666307205u32,773529912u32,1294757372u32,1396182291u32,1695183700u32,1986661051u32,2177026350u32,2456956037u32,2730485921u32,2820302411u32,3259730800u32,3345764771u32,3516065817u32,3600352804u32,4094571909u32,275423344u32,430227734u32,506948616u32,659060556u32,883997877u32,958139571u32,1322822218u32,1537002063u32,1747873779u32,1955562222u32,2024104815u32,2227730452u32,2361852424u32,2428436474u32,2756734187u32,3204031479u32,3329325298u32]);
let mut p_w = RvArray::<_,64>::repeat(0u32);
for p_i in RvInteger::rv_range(0u64, 16u64) {
{let index_233: u64 = p_i; let rhs = (p_block).element(p_i); RvWriteIndex::update(&mut p_w,index_233,|item| *item = rhs);}
}
for p_i in RvInteger::rv_range(16u64, 64u64) {
let p_x = (p_w).element((p_i - 15u64));
let p_y = (p_w).element((p_i - 2u64));
let p_s0 = ((rustv_modules::math::rv_rotate_right(Clone::clone(&p_x),7u64) ^ RvInteger::bits(rustv_modules::math::rv_rotate_right(Clone::clone(&p_x),18u64))) ^ RvInteger::bits(RvInteger::rv_shift_right(Clone::clone(&p_x),3u64)));
let p_s1 = ((rustv_modules::math::rv_rotate_right(Clone::clone(&p_y),17u64) ^ RvInteger::bits(rustv_modules::math::rv_rotate_right(Clone::clone(&p_y),19u64))) ^ RvInteger::bits(RvInteger::rv_shift_right(Clone::clone(&p_y),10u64)));
{let index_327: u64 = p_i; let rhs = rustv_modules::math::rv_wrapping_add(rustv_modules::math::rv_wrapping_add((p_w).element((p_i - 16u64)),Clone::clone(&p_s0)),rustv_modules::math::rv_wrapping_add((p_w).element((p_i - 7u64)),Clone::clone(&p_s1))); RvWriteIndex::update(&mut p_w,index_327,|item| *item = rhs);}
}
let mut p_v = Clone::clone(&p_state);
for p_i in RvInteger::rv_range(0u64, 64u64) {
let p_a = (p_v).element(0u64);
let p_e = (p_v).element(4u64);
let p_s1 = ((rustv_modules::math::rv_rotate_right(p_e,6u64) ^ RvInteger::bits(rustv_modules::math::rv_rotate_right(p_e,11u64))) ^ RvInteger::bits(rustv_modules::math::rv_rotate_right(p_e,25u64)));
let p_choose = ((p_e & RvInteger::bits((p_v).element(5u64))) ^ RvInteger::bits(((!RvInteger::bits(p_e)) & RvInteger::bits((p_v).element(6u64)))));
let p_term = rustv_modules::math::rv_wrapping_add(rustv_modules::math::rv_wrapping_add((p_v).element(7u64),Clone::clone(&p_s1)),p_choose);
let p_t1 = rustv_modules::math::rv_wrapping_add(Clone::clone(&p_term),rustv_modules::math::rv_wrapping_add((p_constants).element(p_i),(p_w).element(p_i)));
let p_s0 = ((rustv_modules::math::rv_rotate_right(p_a,2u64) ^ RvInteger::bits(rustv_modules::math::rv_rotate_right(p_a,13u64))) ^ RvInteger::bits(rustv_modules::math::rv_rotate_right(p_a,22u64)));
let p_majority = (((p_a & RvInteger::bits((p_v).element(1u64))) ^ RvInteger::bits((p_a & RvInteger::bits((p_v).element(2u64))))) ^ RvInteger::bits(((p_v).element(1u64) & RvInteger::bits((p_v).element(2u64)))));
let p_t2 = rustv_modules::math::rv_wrapping_add(Clone::clone(&p_s0),p_majority);
p_v = RvArray::<_,8>([rustv_modules::math::rv_wrapping_add(Clone::clone(&p_t1),Clone::clone(&p_t2)),p_a,(p_v).element(1u64),(p_v).element(2u64),rustv_modules::math::rv_wrapping_add((p_v).element(3u64),Clone::clone(&p_t1)),p_e,(p_v).element(5u64),(p_v).element(6u64)]);
}
for p_i in RvInteger::rv_range(0u64, 8u64) {
{let index_629: u64 = p_i; let rhs = rustv_modules::math::rv_wrapping_add((p_state).element(p_i),(p_v).element(p_i)); RvWriteIndex::update(&mut p_v,index_629,|item| *item = rhs);}
}
p_v
}
#[inline] pub fn rv__sha256_feed(p_state: rv__Sha256,p_size: u64,p_read: impl Fn(u64) -> u64) -> rv__Sha256 {
rv__digest_feed(p_state,p_size,&p_read as &dyn Fn(_) -> _,rv__sha256_block)
}
#[inline] pub fn rv__sha256_finish(p_state: rv__Sha256) -> rv__Words256 {
rv__digest_finish(p_state,rv__sha256_block)
}
#[inline] pub fn rv__sha256_hex(p_state: rv__Sha256) -> String {
let p_words = rv__sha256_finish(Clone::clone(&p_state));
let mut p_out = String::from("");
for p_i in RvInteger::rv_range(0u64, 8u64) {
{let rhs = { let mut output = String::new();{ use ::std::fmt::Write as _; let part = RvIntegerPart::integer((p_words).element(p_i)); write!(output, "{:08x}", part).unwrap(); }output }; RvAdd::rv_add_assign(&mut p_out, rhs);}
}
p_out
}
#[inline] pub fn rv__sha256_bytes(p_state: rv__Sha256) -> RvArray<u8,32> {
let p_words = rv__sha256_finish(Clone::clone(&p_state));
let mut p_out = RvArray::<_,32>::repeat(0u8);
for p_i in RvInteger::rv_range(0u64, 32u64) {
let p_shift = (24u64 - ((p_i & RvInteger::bits(3u64)) * 8u64));
{let index_802: u64 = p_i; let rhs = rv_option_unwrap_or(rv_to_u8((RvInteger::rv_shift_right((p_words).element(RvInteger::rv_shift_right(p_i,2u64)),p_shift) & RvInteger::bits(255u32))),0u8); RvWriteIndex::update(&mut p_out,index_802,|item| *item = rhs);}
}
p_out
}

}
pub use self::source_2::{rv__Words256, rv__Sha256, rv__sha256_start, rv__sha256_block, rv__sha256_feed, rv__sha256_finish, rv__sha256_hex, rv__sha256_bytes};

}
