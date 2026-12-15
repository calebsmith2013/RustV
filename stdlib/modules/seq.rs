// SPDX-License-Identifier: GPL-3.0-only
//! Sequential operations on a list snapshot. Each call finishes before
//! the next one starts, including callbacks that suspend or fail.
use rustv_std::{RvList, RvMap};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// Make one value per index. Reserve before calling the user's function so
/// an impossible length cannot leave a partially observed sequence.
pub async fn rv_generate<T>(
    count: u64,
    make: impl AsyncFn(u64) -> T,
) -> Result<RvList<T>, String> {
    let size_error = || "seq.generate cannot allocate the requested list".to_owned();
    let n = usize::try_from(count).map_err(|_| size_error())?;
    if n > isize::MAX as usize {
        return Err(size_error());
    }
    let mut items = Vec::new();
    items.try_reserve_exact(n).map_err(|_| size_error())?;
    for i in 0..count {
        items.push(make(i).await);
    }
    Ok(RvList::from_vec(items))
}

/// Read a repeating pattern without expanding it. Reduce large counters
/// before converting to a platform index, including on 32-bit WebAssembly.
pub async fn rv_cycle_at<T: Clone>(items: RvList<T>, index: u64) -> Option<T> {
    let len = items.len() as u64;
    index.checked_rem(len).map(|i| items.element(i))
}

/// First position at which value can be inserted into an ascending list.
pub async fn rv_lower_bound<T: Ord>(items: RvList<T>, value: T) -> u64 {
    items.as_slice().partition_point(|item| item < &value) as u64
}

/// Position just beyond all existing occurrences in an ascending list.
pub async fn rv_upper_bound<T: Ord>(items: RvList<T>, value: T) -> u64 {
    items.as_slice().partition_point(|item| item <= &value) as u64
}

/// Consistently choose the first occurrence, including in a run of ties.
pub async fn rv_binary_search<T: Ord>(items: RvList<T>, value: T) -> Option<u64> {
    let items = items.as_slice();
    let index = items.partition_point(|item| item < &value);
    (items.get(index) == Some(&value)).then_some(index as u64)
}

/// Find the boundary between a true prefix and a false suffix. Each probe
/// visits a different midpoint. This also works with a descending order.
pub async fn rv_partition_point<T: Clone>(
    items: RvList<T>,
    test: impl AsyncFn(T) -> bool,
) -> u64 {
    let (mut lo, mut hi) = (0, items.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if test(items.element(mid as u64)).await {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo as u64
}

fn merge_sorted<T: Clone, K: Ord>(
    left: &RvList<T>,
    right: &RvList<T>,
    left_keys: &[K],
    right_keys: &[K],
) -> RvList<T> {
    if left.len() == 0 {
        return right.clone();
    }
    if right.len() == 0 {
        return left.clone();
    }
    let (a, b) = (left.as_slice(), right.as_slice());
    let mut merged = Vec::with_capacity(a.len() + b.len());
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if left_keys[i] <= right_keys[j] {
            merged.push(a[i].clone());
            i += 1;
        } else {
            merged.push(b[j].clone());
            j += 1;
        }
    }
    merged.extend_from_slice(&a[i..]);
    merged.extend_from_slice(&b[j..]);
    RvList::from_vec(merged)
}

/// Merge ascending lists in linear time, retaining all duplicates.
pub async fn rv_merge<T: Clone + Ord>(left: RvList<T>, right: RvList<T>) -> RvList<T> {
    merge_sorted(&left, &right, left.as_slice(), right.as_slice())
}

/// Compute keys once, left list first. On ties take the left item first.
pub async fn rv_merge_by<T: Clone, K: Ord>(
    left: RvList<T>,
    right: RvList<T>,
    key: impl AsyncFn(T) -> K,
) -> RvList<T> {
    // Keep one key buffer and one callback. A nested call borrowing key
    // across suspension would prevent storing merge_by in a Send future.
    let split = left.as_slice().len();
    let mut keys = Vec::with_capacity(split + right.as_slice().len());
    for item in left.elements().chain(right.elements()) {
        keys.push(key(item).await);
    }
    let (first, second) = keys.split_at(split);
    merge_sorted(&left, &right, first, second)
}

/// Move the start of a pattern forward or backward. Negative distances
/// include i64::MIN, so avoid negating or taking the absolute value.
pub async fn rv_rotated<T: Clone>(items: RvList<T>, distance: i64) -> RvList<T> {
    if items.len() < 2 {
        return items;
    }
    let shift = i128::from(distance).rem_euclid(items.len() as i128) as usize;
    if shift == 0 {
        return items;
    }
    let mut values = items.into_vec();
    values.rotate_left(shift);
    RvList::from_vec(values)
}

/// Keep the first item and every step-th item after it.
pub async fn rv_step_by<T: Clone>(items: RvList<T>, step: u64) -> Result<RvList<T>, String> {
    if step == 0 {
        return Err("seq.step_by needs a positive step".into());
    }
    if step == 1 || items.len() < 2 {
        return Ok(items);
    }
    let stride = usize::try_from(step).unwrap_or(usize::MAX);
    Ok(RvList::from_vec(items.elements().step_by(stride).collect()))
}

/// Alternate two lists starting on the left and keep the longer list's tail.
pub async fn rv_interleave<T: Clone>(left: RvList<T>, right: RvList<T>) -> RvList<T> {
    if left.len() == 0 {
        return right;
    }
    if right.len() == 0 {
        return left;
    }
    let mut values = Vec::with_capacity(left.len() + right.len());
    let mut other = right.elements();
    for item in left.elements() {
        values.push(item);
        if let Some(next) = other.next() {
            values.push(next);
        }
    }
    values.extend(other);
    RvList::from_vec(values)
}

/// Put one separator between neighbors, including repeated values.
pub async fn rv_intersperse<T: Clone>(items: RvList<T>, separator: T) -> RvList<T> {
    if items.len() < 2 {
        return items;
    }
    let mut values = Vec::with_capacity(items.len() * 2 - 1);
    for item in items.elements() {
        if !values.is_empty() {
            values.push(separator.clone());
        }
        values.push(item);
    }
    RvList::from_vec(values)
}

/// Transform each item in input order.
pub async fn rv_map<T: Clone, U>(items: RvList<T>, transform: impl AsyncFn(T) -> U) -> RvList<U> {
    let mut output = Vec::with_capacity(items.len());
    for item in items.elements() {
        output.push(transform(item).await);
    }
    RvList::from_vec(output)
}

/// Pass the zero-based index first, as in a two-name RustV for loop.
pub async fn rv_map_indexed<T: Clone, U>(
    items: RvList<T>,
    transform: impl AsyncFn(u64, T) -> U,
) -> RvList<U> {
    let mut output = Vec::with_capacity(items.len());
    for (index, item) in items.elements().enumerate() {
        output.push(transform(index as u64, item).await);
    }
    RvList::from_vec(output)
}

/// Filter while retaining each item's original position in the callback.
pub async fn rv_filter_map_indexed<T: Clone, U>(
    items: RvList<T>,
    choose: impl AsyncFn(u64, T) -> Option<U>,
) -> RvList<U> {
    let mut output = Vec::new();
    for (index, item) in items.elements().enumerate() {
        if let Some(value) = choose(index as u64, item).await {
            output.push(value);
        }
    }
    RvList::from_vec(output)
}

/// Transform until the first error. Preserve the callback's error type.
pub async fn rv_try_map<T: Clone, U, E>(
    items: RvList<T>,
    transform: impl AsyncFn(T) -> Result<U, E>,
) -> Result<RvList<U>, E> {
    let mut output = Vec::with_capacity(items.len());
    for item in items.elements() {
        output.push(transform(item).await?);
    }
    Ok(RvList::from_vec(output))
}

/// Attach a row number or other context to an error in the callback.
pub async fn rv_try_map_indexed<T: Clone, U, E>(
    items: RvList<T>,
    transform: impl AsyncFn(u64, T) -> Result<U, E>,
) -> Result<RvList<U>, E> {
    let mut output = Vec::with_capacity(items.len());
    for (index, item) in items.elements().enumerate() {
        output.push(transform(index as u64, item).await?);
    }
    Ok(RvList::from_vec(output))
}

/// Run effects in order without allocating a list of unit values.
pub async fn rv_try_for_each<T: Clone, E>(
    items: RvList<T>,
    visit: impl AsyncFn(T) -> Result<(), E>,
) -> Result<(), E> {
    for item in items.elements() {
        visit(item).await?;
    }
    Ok(())
}

/// Keep the original items until a predicate fails with an error.
pub async fn rv_try_filter<T: Clone, E>(
    items: RvList<T>,
    keep: impl AsyncFn(T) -> Result<bool, E>,
) -> Result<RvList<T>, E> {
    let mut output = Vec::new();
    for item in items.elements() {
        if keep(item.clone()).await? {
            output.push(item);
        }
    }
    Ok(RvList::from_vec(output))
}

/// A missing value skips one item. An error stops the entire operation.
pub async fn rv_try_filter_map<T: Clone, U, E>(
    items: RvList<T>,
    choose: impl AsyncFn(T) -> Result<Option<U>, E>,
) -> Result<RvList<U>, E> {
    let mut output = Vec::new();
    for item in items.elements() {
        if let Some(value) = choose(item).await? {
            output.push(value);
        }
    }
    Ok(RvList::from_vec(output))
}

/// Skipping an item never renumbers the remaining input.
pub async fn rv_try_filter_map_indexed<T: Clone, U, E>(
    items: RvList<T>,
    choose: impl AsyncFn(u64, T) -> Result<Option<U>, E>,
) -> Result<RvList<U>, E> {
    let mut output = Vec::new();
    for (index, item) in items.elements().enumerate() {
        if let Some(value) = choose(index as u64, item).await? {
            output.push(value);
        }
    }
    Ok(RvList::from_vec(output))
}

/// Retain items for which the predicate returns true.
pub async fn rv_filter<T: Clone>(items: RvList<T>, keep: impl AsyncFn(T) -> bool) -> RvList<T> {
    let mut output = Vec::new();
    for item in items.elements() {
        if keep(item.clone()).await {
            output.push(item);
        }
    }
    RvList::from_vec(output)
}

/// Collect present results and skip missing ones.
pub async fn rv_filter_map<T: Clone, U>(
    items: RvList<T>,
    choose: impl AsyncFn(T) -> Option<U>,
) -> RvList<U> {
    let mut output = Vec::new();
    for item in items.elements() {
        if let Some(value) = choose(item).await {
            output.push(value);
        }
    }
    RvList::from_vec(output)
}

/// Concatenate a list of lists, preserving both levels of order.
pub async fn rv_flatten<T: Clone>(groups: RvList<RvList<T>>) -> RvList<T> {
    let mut output = RvList::new(Vec::new());
    for group in groups.elements() {
        output.extend_list(group);
    }
    output
}

/// Divide a snapshot into consecutive rows. A final row may be shorter.
pub async fn rv_chunks<T: Clone>(
    items: RvList<T>,
    width: u64,
) -> Result<RvList<RvList<T>>, String> {
    if width == 0 {
        return Err("seq.chunks needs a positive width".into());
    }
    let length = items.len();
    if length == 0 {
        return Ok(RvList::from_vec(Vec::new()));
    }
    if width >= length as u64 {
        return Ok(RvList::from_vec(vec![items]));
    }
    // The length comparison also makes the conversion safe on 32-bit targets.
    let width = width as usize;
    let mut rows = Vec::with_capacity(length.div_ceil(width));
    let mut values = items.elements();
    for _ in (0..length).step_by(width) {
        rows.push(RvList::from_vec(values.by_ref().take(width).collect()));
    }
    Ok(RvList::from_vec(rows))
}

/// Full overlapping windows in source order. Each returned list is a
/// separate snapshot. A width larger than the input yields no windows.
pub async fn rv_windows<T: Clone>(
    items: RvList<T>,
    width: u64,
) -> Result<RvList<RvList<T>>, String> {
    if width == 0 {
        return Err("seq.windows needs a positive width".into());
    }
    let len = items.len() as u64;
    if width > len {
        return Ok(RvList::from_vec(Vec::new()));
    }
    let mut windows = Vec::with_capacity((len - width + 1) as usize);
    for i in 0..=len - width {
        let slice = items.clone().get_range(i, Some(i + width), false);
        windows.push(slice.expect("window ends within the input"));
    }
    Ok(RvList::from_vec(windows))
}

/// Group adjacent equal keys without sorting or merging separated runs.
pub async fn rv_chunk_by<T: Clone, K: PartialEq>(
    items: RvList<T>,
    key: impl AsyncFn(T) -> K,
) -> RvList<RvList<T>> {
    let mut output = Vec::new();
    let mut run = Vec::new();
    let mut previous = None;
    for item in items.elements() {
        let next = key(item.clone()).await;
        if !run.is_empty() && previous.as_ref() != Some(&next) {
            output.push(RvList::from_vec(std::mem::take(&mut run)));
        }
        previous = Some(next);
        run.push(item);
    }
    if !run.is_empty() {
        output.push(RvList::from_vec(run));
    }
    RvList::from_vec(output)
}

/// Concatenate the lists produced by a callback in input order.
pub async fn rv_flat_map<T: Clone, U: Clone>(
    items: RvList<T>,
    expand: impl AsyncFn(T) -> RvList<U>,
) -> RvList<U> {
    let mut output = RvList::new(Vec::new());
    for item in items.elements() {
        output.extend_list(expand(item).await);
    }
    output
}

/// Combine neighboring values without constructing shifted copies of the list.
pub async fn rv_pairwise<T: Clone, U>(
    items: RvList<T>,
    combine: impl AsyncFn(T, T) -> U,
) -> RvList<U> {
    let mut output = Vec::with_capacity(items.len().saturating_sub(1));
    let mut values = items.elements();
    if let Some(mut previous) = values.next() {
        for item in values {
            output.push(combine(previous, item.clone()).await);
            previous = item;
        }
    }
    RvList::from_vec(output)
}

/// Keep the original zero-based positions with the values in a snapshot.
pub async fn rv_enumerate<T: Clone>(items: RvList<T>) -> RvList<(u64, T)> {
    RvList::from_vec((0u64..).zip(items.elements()).collect())
}

/// Pair corresponding items until either list ends.
pub async fn rv_zip<T: Clone, U: Clone>(left: RvList<T>, right: RvList<U>) -> RvList<(T, U)> {
    RvList::from_vec(left.elements().zip(right.elements()).collect())
}

/// Check both lengths before copying any values.
pub async fn rv_zip_exact<T: Clone, U: Clone>(
    left: RvList<T>,
    right: RvList<U>,
) -> Result<RvList<(T, U)>, String> {
    if left.len() != right.len() {
        return Err(format!("seq.zip_exact needs equal lengths, got {} and {}", left.len(), right.len()));
    }
    Ok(rv_zip(left, right).await)
}

/// Split pairs without changing their relative order.
pub async fn rv_unzip<T: Clone, U: Clone>(pairs: RvList<(T, U)>) -> (RvList<T>, RvList<U>) {
    let (left, right) = pairs.elements().unzip();
    (RvList::from_vec(left), RvList::from_vec(right))
}

/// Combine corresponding items until either list ends.
pub async fn rv_zip_with<T: Clone, U: Clone, V>(
    left: RvList<T>,
    right: RvList<U>,
    combine: impl AsyncFn(T, U) -> V,
) -> RvList<V> {
    let mut output = Vec::with_capacity(left.len().min(right.len()));
    for (a, b) in left.elements().zip(right.elements()) {
        output.push(combine(a, b).await);
    }
    RvList::from_vec(output)
}

/// Accumulate from left to right. An empty input returns the initial value.
pub async fn rv_fold<T: Clone, A>(
    items: RvList<T>,
    initial: A,
    step: impl AsyncFn(A, T) -> A,
) -> A {
    let mut state = initial;
    for item in items.elements() {
        state = step(state, item).await;
    }
    state
}

/// Left fold using the first item as the initial value.
pub async fn rv_reduce<T: Clone>(
    items: RvList<T>,
    step: impl AsyncFn(T, T) -> T,
) -> Option<T> {
    let mut values = items.elements();
    let mut state = values.next()?;
    for item in values {
        state = step(state, item).await;
    }
    Some(state)
}

async fn extreme<T: Clone, K: Ord>(
    items: RvList<T>,
    key: impl AsyncFn(T) -> K,
    order: Ordering,
) -> Option<T> {
    let mut values = items.elements();
    let mut best = values.next()?;
    let mut best_key = key(best.clone()).await;
    for item in values {
        let candidate = key(item.clone()).await;
        if candidate.cmp(&best_key) == order {
            best = item;
            best_key = candidate;
        }
    }
    Some(best)
}

/// Select the first item with the smallest key. Evaluate each key once.
pub async fn rv_min_by<T: Clone, K: Ord>(items: RvList<T>, key: impl AsyncFn(T) -> K) -> Option<T> {
    extreme(items, key, Ordering::Less).await
}

/// Select the first item with the largest key. Evaluate each key once.
pub async fn rv_max_by<T: Clone, K: Ord>(items: RvList<T>, key: impl AsyncFn(T) -> K) -> Option<T> {
    extreme(items, key, Ordering::Greater).await
}

/// Save the accumulator after each item. The initial value is not an output.
pub async fn rv_scan<T: Clone, A: Clone>(
    items: RvList<T>,
    initial: A,
    step: impl AsyncFn(A, T) -> A,
) -> RvList<A> {
    let mut output = Vec::with_capacity(items.len());
    let mut state = initial;
    for item in items.elements() {
        state = step(state, item).await;
        output.push(state.clone());
    }
    RvList::from_vec(output)
}

/// Accumulate until the first error, then return it without visiting later items.
pub async fn rv_try_fold<T: Clone, A, E>(
    items: RvList<T>,
    initial: A,
    step: impl AsyncFn(A, T) -> Result<A, E>,
) -> Result<A, E> {
    let mut state = initial;
    for item in items.elements() {
        state = step(state, item).await?;
    }
    Ok(state)
}

/// Return the first matching item, or none for no match.
pub async fn rv_find<T: Clone>(items: RvList<T>, test: impl AsyncFn(T) -> bool) -> Option<T> {
    for item in items.elements() {
        if test(item.clone()).await {
            return Some(item);
        }
    }
    None
}

/// Return the first match or error, whichever occurs first.
pub async fn rv_try_find<T: Clone, E>(
    items: RvList<T>,
    test: impl AsyncFn(T) -> Result<bool, E>,
) -> Result<Option<T>, E> {
    for item in items.elements() {
        if test(item.clone()).await? {
            return Ok(Some(item));
        }
    }
    Ok(None)
}

/// Search and transform without looking past the first value or error.
pub async fn rv_try_find_map<T: Clone, U, E>(
    items: RvList<T>,
    choose: impl AsyncFn(T) -> Result<Option<U>, E>,
) -> Result<Option<U>, E> {
    for item in items.elements() {
        if let Some(value) = choose(item).await? {
            return Ok(Some(value));
        }
    }
    Ok(None)
}

/// Stop at the first successful transformation.
pub async fn rv_find_map<T: Clone, U>(
    items: RvList<T>,
    choose: impl AsyncFn(T) -> Option<U>,
) -> Option<U> {
    for item in items.elements() {
        if let Some(value) = choose(item).await {
            return Some(value);
        }
    }
    None
}

async fn prefix_length<T: Clone>(items: &RvList<T>, test: impl AsyncFn(T) -> bool) -> u64 {
    for (index, item) in items.elements().enumerate() {
        if !test(item).await {
            return index as u64;
        }
    }
    items.len() as u64
}

/// Copy the longest matching prefix. Stop testing at the first failure.
pub async fn rv_take_while<T: Clone>(items: RvList<T>, test: impl AsyncFn(T) -> bool) -> RvList<T> {
    let end = prefix_length(&items, test).await;
    items.get_range(0, Some(end), false).unwrap()
}

/// Include the first failed item and every later item without further tests.
pub async fn rv_drop_while<T: Clone>(items: RvList<T>, test: impl AsyncFn(T) -> bool) -> RvList<T> {
    let start = prefix_length(&items, test).await;
    items.get_range(start, None, false).unwrap()
}

/// Return the zero-based index of the first match.
pub async fn rv_position<T: Clone>(items: RvList<T>, test: impl AsyncFn(T) -> bool) -> Option<u64> {
    for (index, item) in items.elements().enumerate() {
        if test(item).await {
            return Some(index as u64);
        }
    }
    None
}

/// Stop at the first match. An empty list returns false.
pub async fn rv_any<T: Clone>(items: RvList<T>, test: impl AsyncFn(T) -> bool) -> bool {
    rv_position(items, test).await.is_some()
}

/// Stop at the first failed test. An empty list returns true.
pub async fn rv_all<T: Clone>(items: RvList<T>, test: impl AsyncFn(T) -> bool) -> bool {
    for item in items.elements() {
        if !test(item).await {
            return false;
        }
    }
    true
}

/// Keep the first occurrence of each distinct item in the original order.
pub async fn rv_unique<T: Clone + Ord>(items: RvList<T>) -> RvList<T> {
    let mut seen = BTreeSet::new();
    RvList::from_vec(
        items
            .elements()
            .filter(|item| seen.insert(item.clone()))
            .collect(),
    )
}

/// Keep the first item for each distinct key in the original order.
pub async fn rv_unique_by<T: Clone, K: Ord>(
    items: RvList<T>,
    key: impl AsyncFn(T) -> K,
) -> RvList<T> {
    let mut seen = BTreeSet::new();
    let mut output = Vec::new();
    for item in items.elements() {
        if seen.insert(key(item.clone()).await) {
            output.push(item);
        }
    }
    RvList::from_vec(output)
}

/// Group items by key. Each group preserves the order of its input items.
pub async fn rv_group_by<T: Clone, K: Ord>(
    items: RvList<T>,
    key: impl AsyncFn(T) -> K,
) -> RvMap<K, RvList<T>> {
    let mut groups = BTreeMap::new();
    for item in items.elements() {
        groups
            .entry(key(item.clone()).await)
            .or_insert_with(|| RvList::new(Vec::new()))
            .append(item);
    }
    groups.into()
}

/// Count items for each distinct key without retaining the groups.
pub async fn rv_count_by<T: Clone, K: Ord>(
    items: RvList<T>,
    key: impl AsyncFn(T) -> K,
) -> RvMap<K, u64> {
    let mut counts = BTreeMap::new();
    for item in items.elements() {
        *counts.entry(key(item).await).or_insert(0) += 1;
    }
    counts.into()
}

#[derive(Clone)]
pub struct Partition<T> {
    pub p_matched: RvList<T>,
    pub p_rest: RvList<T>,
}

/// Visit each item once. Keep both groups in their original order.
pub async fn rv_partition<T: Clone>(
    items: RvList<T>,
    test: impl AsyncFn(T) -> bool,
) -> Partition<T> {
    let mut matched = Vec::new();
    let mut rest = Vec::new();
    for value in items.into_vec() {
        if test(value.clone()).await {
            matched.push(value);
        } else {
            rest.push(value);
        }
    }
    Partition {
        p_matched: RvList::from_vec(matched),
        p_rest: RvList::from_vec(rest),
    }
}

pub async fn rv_zip_longest<T: Clone, U: Clone, V>(
    left: RvList<T>,
    right: RvList<U>,
    combine: impl AsyncFn(Option<T>, Option<U>) -> V,
) -> RvList<V> {
    let count = left.len().max(right.len());
    let mut a = left.elements();
    let mut b = right.elements();
    let mut output = Vec::with_capacity(count);
    for _ in 0..count {
        output.push(combine(a.next(), b.next()).await);
    }
    RvList::from_vec(output)
}

pub async fn rv_rposition<T: Clone>(
    items: RvList<T>,
    test: impl AsyncFn(T) -> bool,
) -> Option<u64> {
    for (i, item) in items.as_slice().iter().enumerate().rev() {
        if test(item.clone()).await {
            return Some(i as u64);
        }
    }
    None
}
