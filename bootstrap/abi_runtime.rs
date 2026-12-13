// SPDX-License-Identifier: GPL-3.0-only
// Runtime for a RustV static library embedded in a C or C++ program.
// Keep OS services, allocation and the Rust standard runtime out of the link.
#![no_std]
#![deny(improper_ctypes_definitions, unsafe_op_in_unsafe_fn)]

// The C ABI must never unwind through a caller. Keep ordinary RustV arithmetic
// checks enabled and fail closed on a violated precondition.
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
    unsafe extern "C" {
        safe fn abort() -> !;
    }
    abort()
}

// libm supplies the operations outside core. A caller that uses these
// operations links with -lm on platforms with a separate math library.
macro_rules! real_math {
    ($($op:ident $single:ident $double:ident $(, $extra:ident)?);+ $(;)?) => {
        trait FloatMath: Sized {
            $(fn $op(self $(, $extra: Self)?) -> Self;)+
            fn rem_euclid(self, rhs: Self) -> Self;
        }

        impl FloatMath for f32 {
            $(fn $op(self $(, $extra: Self)?) -> Self {
                unsafe extern "C" {
                    safe fn $single(value: f32 $(, $extra: f32)?) -> f32;
                }
                $single(self $(, $extra)?)
            })+
            fn rem_euclid(self, rhs: Self) -> Self {
                let r = self % rhs;
                if r < 0.0 { r + rhs.abs() } else { r }
            }
        }
        impl FloatMath for f64 {
            $(fn $op(self $(, $extra: Self)?) -> Self {
                unsafe extern "C" {
                    safe fn $double(value: f64 $(, $extra: f64)?) -> f64;
                }
                $double(self $(, $extra)?)
            })+
            fn rem_euclid(self, rhs: Self) -> Self {
                let r = self % rhs;
                if r < 0.0 { r + rhs.abs() } else { r }
            }
        }
    };
}

real_math! {
    floor floorf floor;
    ceil ceilf ceil;
    round roundf round;
    sqrt sqrtf sqrt;
    sin sinf sin;
    sinh sinhf sinh;
    cos cosf cos;
    tan tanf tan;
    asin asinf asin;
    acos acosf acos;
    atan2 atan2f atan2, x;
    hypot hypotf hypot, y;
    exp expf exp;
    exp_m1 expm1f expm1;
    log2 log2f log2;
    log10 log10f log10;
    ln logf log;
    ln_1p log1pf log1p;
    powf powf pow, exponent;
}
