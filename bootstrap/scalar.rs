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

// Constrain range endpoints and bit operations to the two integer types.
pub trait RvInteger:
    Sized + core::ops::BitAndAssign + core::ops::BitOrAssign + core::ops::BitXorAssign
    + core::ops::ShlAssign<u64> + core::ops::ShrAssign<u64>
{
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
impl RvInteger for u64 {}
impl RvInteger for i64 {}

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
