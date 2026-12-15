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
number_add!(u64, i64, f32, f64);

// The number bound permits arithmetic across the four scalar number types.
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
    message = "binary, octal and hexadecimal formats need int or i64",
    label = "use an integer or omit the base"
)]
pub trait RvIntegerPart {
    fn integer(self) -> u64;
}
impl RvIntegerPart for u64 {
    fn integer(self) -> u64 { self }
}
impl RvIntegerPart for i64 {
    fn integer(self) -> u64 { self as u64 }
}

pub trait RvSigned: RvNumber + core::ops::Neg<Output = Self> {}
impl RvSigned for i64 {}
impl RvSigned for f32 {}
impl RvSigned for f64 {}

pub trait RvFloat: RvSigned + RvFloatPart {}
impl RvFloat for f32 {}
impl RvFloat for f64 {}

// The two integer types use the same primitive operations and return
// shapes. Keep their overflow rules in the underlying integer intrinsics.
macro_rules! integer_arithmetic {
    ($($op:ident -> $result:ty),+ $(,)?) => {
        pub trait RvIntegerArithmetic: Sized {
            $(fn $op(self, other: Self) -> $result;)+
        }
        impl RvIntegerArithmetic for u64 {
            $(#[inline] fn $op(self, other: Self) -> $result { u64::$op(self, other) })+
        }
        impl RvIntegerArithmetic for i64 {
            $(#[inline] fn $op(self, other: Self) -> $result { i64::$op(self, other) })+
        }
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
    abs_diff -> u64,
}

// The concrete endpoints select a standard range iterator. This keeps
// generic loops portable without requiring the unstable Step trait.
pub trait RvInteger:
    RvNumber + Ord + RvIntegerPart + RvIntegerArithmetic + core::ops::Not<Output = Self>
    + core::ops::BitAnd<Output = Self> + core::ops::BitAndAssign
    + core::ops::BitOr<Output = Self> + core::ops::BitOrAssign
    + core::ops::BitXor<Output = Self> + core::ops::BitXorAssign
    + core::ops::Shl<u64, Output = Self> + core::ops::ShlAssign<u64>
    + core::ops::Shr<u64, Output = Self> + core::ops::ShrAssign<u64>
{
    type Open: Iterator<Item = Self> + Send;
    type Closed: Iterator<Item = Self> + Send;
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
    fn rv_shl_assign(&mut self, count: u64) { *self <<= count & 63; }
    #[inline]
    fn rv_shr_assign(&mut self, count: u64) { *self >>= count & 63; }
}
macro_rules! integer_ranges {
    ($($int:ty),+) => {$(
        impl RvInteger for $int {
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
integer_ranges!(u64, i64);

pub async fn rv_to_i64(value: u64) -> Option<i64> {
    value.try_into().ok()
}
pub async fn rv_to_int(value: i64) -> Option<u64> {
    value.try_into().ok()
}

// Floating-point operations provided by std or libm.
pub async fn rv_sqrt(value: f32) -> f32 {
    value.sqrt()
}
