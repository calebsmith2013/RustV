// SPDX-License-Identifier: GPL-3.0-only
//! Small assertions shared by application tests and standalone examples.
#[allow(unused_parens, unused_braces, non_camel_case_types, non_snake_case)]
mod cases {
    use crate as rustv_modules;
    use rustv_std::prelude::*;
    include!(concat!(env!("RUSTV_CORE_DIR"), "/test.rs"));
}
pub use cases::*;
pub type Counterexample<T> = rv_Counterexample<T>;

use std::any::Any;
use std::path::{Component, Path};
use std::sync::Arc;

pub async fn rv_expect(condition: bool, message: String) {
    assert!(condition, "{message}");
}

// RustV collections and equality-enabled records need not implement Debug.
// Include actual scalar values where possible without imposing that bound.
fn display(value: &dyn Any) -> Option<String> {
    macro_rules! scalar {
        ($($t:ty),*) => {
            $(if let Some(v) = value.downcast_ref::<$t>() { return Some(format!("{v:?}")); })*
        }
    }
    scalar!(bool, u64, i64, f32, f64, String);
    None
}

pub async fn rv_equal<T: PartialEq + 'static>(actual: T, expected: T) {
    if actual != expected {
        if let (Some(a), Some(b)) = (display(&actual), display(&expected)) {
            panic!("expected {b}, received {a}");
        }
        panic!("expected equal values");
    }
}

pub async fn rv_not_equal<T: PartialEq>(actual: T, other: T) {
    assert!(actual != other, "expected different values");
}

pub async fn rv_close(actual: f32, expected: f32, tolerance: f32) {
    assert!(
        tolerance.is_finite() && (actual - expected).abs() <= tolerance,
        "expected {expected} within {tolerance}, received {actual}"
    );
}

pub async fn rv_close64(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        tolerance.is_finite() && (actual - expected).abs() <= tolerance,
        "expected {expected} within {tolerance}, received {actual}"
    );
}

pub async fn rv_fixture_bytes(name: String) -> Result<Arc<[u8]>, String> {
    rustv_std::worker(move || {
        let path = Path::new(&name);
        if name.is_empty() || !path.components().all(|p| matches!(p, Component::Normal(_))) {
            return Err("expected a relative path inside tests/fixtures".into());
        }
        let io = |error| format!("tests/fixtures/{name}: {error}");
        let root = Path::new("tests/fixtures").canonicalize().map_err(io)?;
        let file = root.join(path).canonicalize().map_err(io)?;
        if !file.starts_with(&root) || !file.is_file() {
            return Err(format!("{name} is not a file inside tests/fixtures"));
        }
        std::fs::read(file).map(Arc::from).map_err(io)
    })
    .await
}

pub async fn rv_fixture(name: String) -> Result<String, String> {
    let bytes = rv_fixture_bytes(name).await?;
    std::str::from_utf8(&bytes)
        .map(str::to_owned)
        .map_err(|e| format!("expected a UTF-8 fixture: {e}"))
}
