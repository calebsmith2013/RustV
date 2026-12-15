// SPDX-License-Identifier: GPL-3.0-only

use rustv::*;
use std::sync::atomic::{AtomicUsize, Ordering};
static COPIES: AtomicUsize = AtomicUsize::new(0);

// Count copies of application data independently of timings and allocator details.
struct Item(u64);
impl Clone for Item {
    fn clone(&self) -> Self {
        COPIES.fetch_add(1, Ordering::Relaxed);
        Item(self.0)
    }
}

fn copies(operation: &str, count: usize) {
    let copies = COPIES.swap(0, Ordering::Relaxed);
    assert_eq!(copies, 0, "{operation} made copies for {count} items");
    println!("{operation} ({count}): {copies} copies");
}

fn main() {
    shapes();
    let n = 2048;
    for back in [true, false] {
        let mut q = rv_deque(RvList::from_vec(vec![]));
        for i in 0..n {
            q = if back {
                rv_push_back(q, Item(i))
            } else {
                rv_push_front(q, Item(i))
            };
        }
        copies(if back { "push_back" } else { "push_front" }, n as usize);
        for i in 0..n {
            let item = if back {
                rv_pop_front(q)
            } else {
                rv_pop_back(q)
            }
            .unwrap();
            assert_eq!(item.p_value.0, i);
            q = item.p_rest;
        }
        assert_eq!(rv_size(q), 0);
        copies(if back { "pop_front" } else { "pop_back" }, n as usize);
    }
    let mut jobs = rv_priority_queue();
    for i in 0..n {
        jobs = rv_enqueue(jobs, 9, Item(i));
    }
    copies("enqueue", n as usize);
    for i in 0..n {
        let item = rv_dequeue(jobs).unwrap();
        assert_eq!(item.p_value.0, i);
        jobs = item.p_rest;
    }
    assert_eq!(rv_queued(jobs), 0);
    copies("dequeue", n as usize);
    let mut saved = rv_deque(RvList::from_vec(vec![]));
    for i in 0..n {
        saved = rv_remember(saved, Item(i), n / 2);
    }
    copies("remember", n as usize);
    let saved = rv_rotate(saved, n / 4);
    copies("rotate", (n / 2) as usize);
    assert_eq!(rv_front(saved).unwrap().0, n * 3 / 4);
}

// Use a reference vector for every split of a deque, including both empty ends.
fn shapes() {
    let mut cases = 0;
    for n in 0usize..=24 {
        let all: Vec<_> = (0..n as u64).collect();
        for split in 0..=n {
            let q = rv_Deque(
                RvList::from_vec(all[..split].iter().rev().copied().collect()),
                RvList::from_vec(all[split..].to_vec()),
            );
            assert_eq!(rv_front(q.clone()), all.first().copied());
            assert_eq!(rv_back(q.clone()), all.last().copied());
            for k in (0..=2 * n as u64 + 2).chain([u64::MAX]) {
                let mut rotated = all.clone();
                if n > 0 {
                    rotated.rotate_left((k % n as u64) as usize);
                }
                assert_eq!(rv_values(rv_rotate(q.clone(), k)).as_slice(), rotated);

                let mut kept = all.clone();
                kept.push(99);
                let start = (kept.len() as u64).saturating_sub(k) as usize;
                assert_eq!(
                    rv_values(rv_remember(q.clone(), 99, k)).as_slice(),
                    &kept[start..]
                );
                cases += 1;
            }
            assert_eq!(rv_values(q).as_slice(), all);
        }
    }
    println!("Checked {cases} rotation and history pairs with snapshots");
}
