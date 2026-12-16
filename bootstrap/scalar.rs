// SPDX-License-Identifier: GPL-3.0-only
// Shared by tasks, synchronous callbacks and freestanding native libraries.
pub async fn rv_clamp(value: f32, lower: f32, upper: f32) -> f32 {
    value.clamp(lower, upper)
}

pub async fn rv_bool_then_some<T>(condition: bool, value: T) -> Option<T> {
    condition.then_some(value)
}
pub async fn rv_is_some<T>(value: Option<T>) -> bool {
    value.is_some()
}
pub async fn rv_is_none<T>(value: Option<T>) -> bool {
    value.is_none()
}
pub async fn rv_is_ok<T, E>(value: Result<T, E>) -> bool {
    value.is_ok()
}
pub async fn rv_is_err<T, E>(value: Result<T, E>) -> bool {
    value.is_err()
}
pub async fn rv_option_unwrap_or<T>(value: Option<T>, default: T) -> T {
    value.unwrap_or(default)
}
pub async fn rv_option_ok_or<T, E>(value: Option<T>, error: E) -> Result<T, E> {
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

// Delegate to the primitives so overflow checks use the operand width.
macro_rules! impl_integer_arithmetic {
    ($int:ty, $($op:ident -> $result:ty),+) => {
        impl RvIntegerArithmetic for $int {
            $(#[inline] fn $op(self, other: Self) -> $result { <$int>::$op(self, other) })+
            #[inline] fn abs_diff(self, other: Self) -> u64 { <$int>::abs_diff(self, other) as u64 }
        }
    };
}
macro_rules! integer_arithmetic {
    ($($op:ident -> $result:ty),+ $(,)?) => {
        pub trait RvIntegerArithmetic: Sized {
            $(fn $op(self, other: Self) -> $result;)+
            fn abs_diff(self, other: Self) -> u64;
        }
        impl_integer_arithmetic!(u64, $($op -> $result),+);
        impl_integer_arithmetic!(i64, $($op -> $result),+);
        impl_integer_arithmetic!(u8, $($op -> $result),+);
        impl_integer_arithmetic!(i8, $($op -> $result),+);
        impl_integer_arithmetic!(u16, $($op -> $result),+);
        impl_integer_arithmetic!(i16, $($op -> $result),+);
        impl_integer_arithmetic!(u32, $($op -> $result),+);
        impl_integer_arithmetic!(i32, $($op -> $result),+);
    };
}
integer_arithmetic! {
    checked_add -> Option<Self>,
    checked_sub -> Option<Self>,
    checked_mul -> Option<Self>,
    checked_div -> Option<Self>,
    checked_rem -> Option<Self>,
    checked_div_euclid -> Option<Self>,
    checked_rem_euclid -> Option<Self>,
    saturating_add -> Self,
    saturating_sub -> Self,
    saturating_mul -> Self,
    wrapping_add -> Self,
    wrapping_sub -> Self,
    wrapping_mul -> Self,
    overflowing_add -> (Self, bool),
    overflowing_sub -> (Self, bool),
    overflowing_mul -> (Self, bool),
}

// The concrete endpoints select a standard range iterator. This keeps
// generic loops portable without requiring the unstable Step trait.
// The bound implies equivalence, but does not imply an ordering.
pub trait RvHash: Eq + core::hash::Hash {}
impl<T: Eq + core::hash::Hash> RvHash for T {}

pub trait RvInteger:
    RvNumber + RvHash + Ord + RvIntegerPart + RvIntegerArithmetic + core::ops::Not<Output = Self>
    + core::ops::BitAnd<Output = Self> + core::ops::BitAndAssign
    + core::ops::BitOr<Output = Self> + core::ops::BitOrAssign
    + core::ops::BitXor<Output = Self> + core::ops::BitXorAssign
    + core::ops::Shl<u64, Output = Self> + core::ops::ShlAssign<u64>
    + core::ops::Shr<u64, Output = Self> + core::ops::ShrAssign<u64>
{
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

pub async fn rv_to_int<T: RvInteger>(value: T) -> Option<u64> {
    value.rv_wide().try_into().ok()
}
pub async fn rv_to_i64<T: RvInteger>(value: T) -> Option<i64> {
    value.rv_wide().try_into().ok()
}
pub async fn rv_to_u8<T: RvInteger>(value: T) -> Option<u8> {
    value.rv_wide().try_into().ok()
}
pub async fn rv_to_i8<T: RvInteger>(value: T) -> Option<i8> {
    value.rv_wide().try_into().ok()
}
pub async fn rv_to_u16<T: RvInteger>(value: T) -> Option<u16> {
    value.rv_wide().try_into().ok()
}
pub async fn rv_to_i16<T: RvInteger>(value: T) -> Option<i16> {
    value.rv_wide().try_into().ok()
}
pub async fn rv_to_u32<T: RvInteger>(value: T) -> Option<u32> {
    value.rv_wide().try_into().ok()
}
pub async fn rv_to_i32<T: RvInteger>(value: T) -> Option<i32> {
    value.rv_wide().try_into().ok()
}

// Floating-point operations provided by std or libm.
pub async fn rv_sqrt(value: f32) -> f32 {
    value.sqrt()
}
