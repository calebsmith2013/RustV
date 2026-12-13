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

pub async fn rv_list_is_sorted<T: Ord>(values: RvList<T>) -> bool {
    values.0.is_sorted()
}

pub async fn rv_sort_keys<T: Clone, K: Ord, F: Future<Output = K>>(
    list: RvList<T>,
    key: impl Fn(T) -> F,
) -> RvList<T> {
    let mut keyed = Vec::with_capacity(list.0.len());
    for item in list.elements() {
        let k = key(item.clone()).await;
        keyed.push((k, item));
    }
    keyed.sort_by(|a, b| a.0.cmp(&b.0));
    RvList::new(keyed.into_iter().map(|(_, v)| v).collect())
}

pub async fn rv_sort_keys_limit<T: Clone, K: Ord, F: Future<Output = K>>(
    list: RvList<T>,
    key: impl Fn(T) -> F,
    limit: u64,
) -> RvList<T> {
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    if limit >= list.len() {
        return rv_sort_keys(list, key).await;
    }

    // The largest (key, index) is the first candidate to evict. The index
    // keeps earlier input elements ahead of later ones when keys tie.
    let mut best = std::collections::BinaryHeap::with_capacity(limit);
    for (index, item) in list.elements().enumerate() {
        let entry = (key(item).await, index);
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
pub async fn rv_sort_with<T: Clone, F: Future<Output = bool>>(
    values: RvList<T>,
    before: impl Fn(T, T) -> F,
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
                if before(values.0[b].clone(), values.0[a].clone()).await {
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
