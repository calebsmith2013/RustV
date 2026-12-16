// SPDX-License-Identifier: GPL-3.0-only
//! The asynchronous function and callback types used by generated RustV modules.

// A mutable callback lends its captures to each invocation. Use one
// tuple of inputs so the same interface supports any number of arguments.
#[doc(hidden)]
pub trait RvAction<A, R> {
    fn rv_invoke(&mut self, args: A) -> impl std::future::Future<Output = R>;
}

impl<A, R, F: RvAction<A, R>> RvAction<A, R> for &mut F {
    fn rv_invoke(&mut self, args: A) -> impl std::future::Future<Output = R> {
        (**self).rv_invoke(args)
    }
}

#[doc(hidden)]
pub struct RvDirect<F>(pub F);

impl<A, R, F: AsyncFnMut(A) -> R> RvAction<A, R> for RvDirect<F> {
    fn rv_invoke(&mut self, args: A) -> impl std::future::Future<Output = R> {
        (self.0)(args)
    }
}

// Keep each borrow explicit. One async closure taking several mutable
// references can be called repeatedly and can still run inside a Send
// future. A closure which implicitly captures those same references
// can leave the backend unable to prove that the future is Send.
// A local type keeps the number and types of captures unconstrained.
#[doc(hidden)]
#[macro_export]
macro_rules! rv_borrow {
    ($($name:ident [$($kind:ident)?] = $value:expr,)+ => $callback:expr) => {{
        #[allow(non_camel_case_types)]
        struct Loan<'a, C, $($name),+> {
            callback: C,
            $($name: &'a $($kind)? $name),+
        }
        #[allow(non_camel_case_types)]
        impl<A, R, C, $($name),+> $crate::RvAction<A, R> for Loan<'_, C, $($name),+>
        where C: AsyncFnMut($(&$($kind)? $name,)+ A) -> R {
            fn rv_invoke(&mut self, args: A) -> impl std::future::Future<Output = R> {
                (self.callback)($(self.$name,)+ args)
            }
        }
        #[allow(non_camel_case_types)]
        fn bind<'a, A, R, C, $($name),+>($($name: &'a $($kind)? $name,)+ callback: C) -> Loan<'a, C, $($name),+>
        where C: AsyncFnMut($(&$($kind)? $name,)+ A) -> R {
            Loan { callback, $($name),+ }
        }
        bind($($value,)+ $callback)
    }}
}

// Hide both erased lifetimes behind one nominal type. Exposing dyn Fn and
// dyn Future directly in a captured value makes the backend quantify their
// lifetimes again when a stored function calls another stored function.
type StoredFuture<R> = std::pin::Pin<Box<dyn std::future::Future<Output = R> + Send>>;

pub struct RvFunction<A, R>(pub std::sync::Arc<dyn Fn(A) -> StoredFuture<R> + Send + Sync>);

impl<A, R> Clone for RvFunction<A, R> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<A, R> RvFunction<A, R> {
    pub fn rv_call(&self, args: A) -> StoredFuture<R> {
        (self.0)(args)
    }
}

impl<A, R> RvAction<A, R> for RvFunction<A, R> {
    fn rv_invoke(&mut self, args: A) -> impl std::future::Future<Output = R> {
        self.rv_call(args)
    }
}
