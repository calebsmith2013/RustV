// SPDX-License-Identifier: GPL-3.0-only
use std::collections::{BTreeMap, BTreeSet};

fn empty() -> BTreeSet<String> {
    BTreeSet::new()
}

fn names(mut set: BTreeSet<String>) {
    println!("{}", set.is_empty());
    println!("{}", set.insert("雪".to_owned()));
    set.insert("a".to_owned());
    println!("{}", set.insert("雪".to_owned()));
    println!("{}", set.len());
    println!("{}", set.contains("雪"));
    for (i, name) in set.iter().cloned().enumerate() {
        println!("{}", i);
        println!("{}", name);
    }
    let key = "a".to_owned();
    println!("{}", set.remove(&key));
    println!("{}", set.remove("a"));
    for name in set.into_iter() {
        println!("{}", name);
    }
}

fn main() {
    names(empty());
    let mut a: std::collections::BTreeSet<u8> = BTreeSet::new();
    let mut b = std::collections::BTreeSet::<u8>::new();
    a.insert(5);
    a.insert(1);
    b.insert(5);
    b.insert(3);
    println!("{}", a.is_disjoint(&b));
    println!("{}", b.is_subset(&a));
    for &n in &a {
        println!("{}", n);
    }
    for &n in a.union(&b) {
        println!("{}", n);
    }
    for n in a.intersection(&b).copied() {
        println!("{}", n);
    }
    for n in a.difference(&b) {
        println!("{}", a.contains(n));
    }
    for (i, n) in b.symmetric_difference(&a).copied().enumerate() {
        println!("{}", i);
        println!("{}", n);
    }
    let mut table = BTreeMap::<char, BTreeSet<u8>>::new();
    table.insert('雪', b);
    for group in table.into_values() {
        for n in group {
            println!("{}", n);
        }
    }
    a.clear();
    println!("{}", a.is_empty());

    let xs = vec![3u64, 5u64, 8u64];
    println!("{}", xs.first().copied().unwrap_or(0));
    println!("{}", xs.last().cloned().unwrap_or(0));
    println!("{}", xs.get(1).copied().unwrap_or(0));
    println!("{}", xs.get(3).cloned().is_none());
    let mut ys: Vec<String> = Vec::new();
    println!("{}", ys.first().cloned().is_none());
    ys.push("a".to_owned());
    println!("{}", ys.get(0).cloned().unwrap_or("bad".to_owned()));
}
