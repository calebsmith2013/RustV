// SPDX-License-Identifier: GPL-3.0-only
//! Combinators for optional values. An unselected callback never runs.

pub async fn rv_map<T, U>(value: Option<T>, transform: impl AsyncFn(T) -> U) -> Option<U> {
    Some(transform(value?).await)
}

pub async fn rv_and_then<T, U>(value: Option<T>, next: impl AsyncFn(T) -> Option<U>) -> Option<U> {
    next(value?).await
}

pub async fn rv_filter<T: Clone>(value: Option<T>, keep: impl AsyncFn(T) -> bool) -> Option<T> {
    let item = value?;
    keep(item.clone()).await.then_some(item)
}

pub async fn rv_zip_with<T, U, V>(
    left: Option<T>,
    right: Option<U>,
    combine: impl AsyncFn(T, U) -> V,
) -> Option<V> {
    Some(combine(left?, right?).await)
}

pub async fn rv_is_some_and<T>(value: Option<T>, test: impl AsyncFn(T) -> bool) -> bool {
    match value {
        Some(item) => test(item).await,
        None => false,
    }
}

pub async fn rv_is_none_or<T>(value: Option<T>, test: impl AsyncFn(T) -> bool) -> bool {
    match value {
        Some(item) => test(item).await,
        None => true,
    }
}

pub async fn rv_or_else<T>(value: Option<T>, fallback: impl AsyncFn() -> Option<T>) -> Option<T> {
    match value {
        Some(_) => value,
        None => fallback().await,
    }
}

pub async fn rv_unwrap_or_else<T>(value: Option<T>, fallback: impl AsyncFn() -> T) -> T {
    match value {
        Some(item) => item,
        None => fallback().await,
    }
}

pub async fn rv_ok_or_else<T, E>(value: Option<T>, failure: impl AsyncFn() -> E) -> Result<T, E> {
    match value {
        Some(item) => Ok(item),
        None => Err(failure().await),
    }
}

pub async fn rv_flatten<T>(value: Option<Option<T>>) -> Option<T> {
    value.flatten()
}

pub async fn rv_transpose<T, E>(value: Option<Result<T, E>>) -> Result<Option<T>, E> {
    value.transpose()
}
