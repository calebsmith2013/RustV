// SPDX-License-Identifier: GPL-3.0-only
//! Lazy binary search in a sorted, tab-separated string. A lookup visits
//! only the lines on its search path. The editor can still read every row
//! in order without populating the compiler's lookup cache.
use std::cmp::Ordering;
use std::sync::OnceLock;

type Columns = (&'static str, &'static str, &'static str);

pub(super) struct Index<T> {
    source: &'static str,
    root: OnceLock<Option<Box<Entry<T>>>>,
}

struct Entry<T> {
    columns: Columns,
    value: OnceLock<T>,
    before: Index<T>,
    after: Index<T>,
}

fn columns(line: &'static str) -> Columns {
    let (module, rest) = line.split_once('\t').expect("invalid API row");
    let (name, values) = rest.split_once('\t').unwrap_or((rest, ""));
    (module, name, values)
}

impl<T> Index<T> {
    pub(super) const fn new(source: &'static str) -> Self {
        Self {
            source,
            root: OnceLock::new(),
        }
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = Columns> {
        self.source
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .map(columns)
    }

    fn split(&self) -> Option<Box<Entry<T>>> {
        let mut source = self.source;
        while !source.is_empty() {
            // The middle byte can be inside a multibyte character. Slice
            // only at newlines, even for a Windows checkout.
            let middle = source.len() / 2;
            let start = source.as_bytes()[..middle]
                .iter()
                .rposition(|&b| b == b'\n')
                .map_or(0, |i| i + 1);
            let (before, mut rest) = source.split_at(start);
            while !rest.is_empty() {
                let (line, after) = rest.split_once('\n').unwrap_or((rest, ""));
                let line = line.strip_suffix('\r').unwrap_or(line);
                if !line.is_empty() && !line.starts_with('#') {
                    return Some(Box::new(Entry {
                        columns: columns(line),
                        value: OnceLock::new(),
                        before: Self::new(before),
                        after: Self::new(after),
                    }));
                }
                rest = after;
            }
            // The right half was entirely comments or blank lines.
            source = before;
        }
        None
    }

    pub(super) fn find(
        &self,
        module: &str,
        name: &str,
        parse: impl FnOnce(Columns) -> T,
    ) -> Option<&T> {
        let entry = self.search(module, Some(name))?;
        Some(entry.value.get_or_init(|| parse(entry.columns)))
    }

    pub(super) fn contains_module(&self, module: &str) -> bool {
        self.search(module, None).is_some()
    }

    fn search(&self, module: &str, name: Option<&str>) -> Option<&Entry<T>> {
        let mut section = self;
        loop {
            let entry = section.root.get_or_init(|| section.split()).as_ref()?;
            let (owner, item, _) = entry.columns;
            match module.cmp(owner).then_with(|| name.map_or(Ordering::Equal, |s| s.cmp(item))) {
                Ordering::Less => section = &entry.before,
                Ordering::Greater => section = &entry.after,
                Ordering::Equal => return Some(entry),
            }
        }
    }
}
