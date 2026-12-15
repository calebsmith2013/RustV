// SPDX-License-Identifier: GPL-3.0-only
#[path = "../bootstrap/catalog_index.rs"]
mod catalog_index;
use catalog_index::Index;

fn compare(source: &'static str) {
    let table = Index::new(source);
    let rows = source
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let mut columns = line.splitn(3, '\t');
            (
                columns.next().unwrap(),
                columns.next().unwrap(),
                columns.next().unwrap_or(""),
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(rows, table.iter().collect::<Vec<_>>());
    for (i, &(module, name, _)) in rows.iter().enumerate() {
        assert!(table.contains_module(module));
        assert_eq!(table.find(module, name, |row| row), Some(&rows[i]));
        assert_eq!(
            table.find(module, name, |_| panic!("duplicate parse")),
            Some(&rows[i])
        );
        if i > 0 {
            let previous = rows[i - 1];
            assert!((previous.0, previous.1) < (module, name));
        }
    }
    for (module, name) in [("", ""), ("zzz", "zzz")] {
        assert!(!table.contains_module(module));
        assert_eq!(table.find(module, name, |_| panic!("missing key")), None);
    }
}

#[test]
fn shipped_tables() {
    compare(include_str!("../bootstrap/standard.api"));
    compare(include_str!("../bootstrap/lsp/catalog.api"));
    compare(include_str!("../bootstrap/records.api"));
    compare(include_str!("../bootstrap/library_types.api"));
}

#[test]
fn line_boundaries() {
    compare("# none\n");
    compare("# header\r\n\r\nargs\tread\r\nargs\tread_more\ttext\t雪\n\ncall\tlast\t");
    compare("alpha\tfirst\t🌙🌙🌙🌙🌙🌙🌙🌙🌙🌙\nbeta\tlast\t");
    compare("a\tb\tc\n# trailing\n# comments\n\n");
}

#[test]
fn concurrent_lookup() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let table = Index::new("example\tfirst\nexample\tsecond\n");
    let calls = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                assert_eq!(
                    table.find("example", "first", |_| calls.fetch_add(1, Ordering::SeqCst)),
                    Some(&0)
                );
            });
        }
    });
    assert_eq!(calls.load(Ordering::SeqCst), 1);
}
