// SPDX-License-Identifier: GPL-3.0-only
//! Preserve the error type unless the caller explicitly changes it.

use rustv_std::RvList;

pub async fn rv_zip<T, U, E>(left: Result<T, E>, right: Result<U, E>) -> Result<(T, U), E> {
    Ok((left?, right?))
}

pub async fn rv_zip_with<T, U, V, E>(
    left: Result<T, E>,
    right: Result<U, E>,
    combine: impl AsyncFn(T, U) -> V,
) -> Result<V, E> {
    Ok(combine(left?, right?).await)
}

pub async fn rv_collect<T: Clone, E: Clone>(items: RvList<Result<T, E>>) -> Result<RvList<T>, E> {
    items.elements().collect::<Result<Vec<_>, _>>().map(RvList::from_vec)
}

pub async fn rv_partition<T: Clone, E: Clone>(items: RvList<Result<T, E>>) -> (RvList<T>, RvList<E>) {
    let mut values = Vec::new();
    let mut errors = Vec::new();
    for item in items.elements() {
        match item {
            Ok(value) => values.push(value),
            Err(error) => errors.push(error),
        }
    }
    (RvList::from_vec(values), RvList::from_vec(errors))
}

pub async fn rv_map<T, U, E>(value: Result<T, E>, transform: impl AsyncFn(T) -> U) -> Result<U, E> {
    Ok(transform(value?).await)
}

pub async fn rv_map_err<T, E, F>(
    value: Result<T, E>,
    transform: impl AsyncFn(E) -> F,
) -> Result<T, F> {
    match value {
        Ok(item) => Ok(item),
        Err(error) => Err(transform(error).await),
    }
}

pub async fn rv_and_then<T, U, E>(
    value: Result<T, E>,
    next: impl AsyncFn(T) -> Result<U, E>,
) -> Result<U, E> {
    next(value?).await
}

pub async fn rv_or_else<T, E, F>(
    value: Result<T, E>,
    recover: impl AsyncFn(E) -> Result<T, F>,
) -> Result<T, F> {
    match value {
        Ok(item) => Ok(item),
        Err(error) => recover(error).await,
    }
}

pub async fn rv_unwrap_or_else<T, E>(value: Result<T, E>, recover: impl AsyncFn(E) -> T) -> T {
    match value {
        Ok(item) => item,
        Err(error) => recover(error).await,
    }
}

pub async fn rv_is_ok_and<T, E>(value: Result<T, E>, test: impl AsyncFn(T) -> bool) -> bool {
    match value {
        Ok(item) => test(item).await,
        Err(_) => false,
    }
}

pub async fn rv_is_err_and<T, E>(value: Result<T, E>, test: impl AsyncFn(E) -> bool) -> bool {
    match value {
        Ok(_) => false,
        Err(error) => test(error).await,
    }
}

pub async fn rv_ok<T, E>(value: Result<T, E>) -> Option<T> {
    value.ok()
}

pub async fn rv_err<T, E>(value: Result<T, E>) -> Option<E> {
    value.err()
}

pub async fn rv_flatten<T, E>(value: Result<Result<T, E>, E>) -> Result<T, E> {
    value?
}

pub async fn rv_transpose<T, E>(value: Result<Option<T>, E>) -> Option<Result<T, E>> {
    value.transpose()
}
