// SPDX-License-Identifier: GPL-3.0-only
//! Source locations for explicit error frames and assertion failures.
#[cfg(not(rv_scanner))]
use std::fmt::Write;
use std::path::Path;

// Nested calls finish in evaluation order. Scan the file once in source
// order and restore the index assigned to each site during parsing.
#[cfg(not(rv_scanner))]
pub(super) fn positions(source: &str, starts: &[usize], sites: Vec<usize>) -> Vec<(usize, usize)> {
    let mut locations = vec![(0, 0); sites.len()];
    let mut offsets: Vec<_> = sites
        .into_iter()
        .map(|pos| starts[pos])
        .enumerate()
        .collect();
    offsets.sort_unstable_by_key(|&(_, offset)| offset);
    let (mut cursor, mut line, mut column) = (0, 1usize, 1usize);
    for (index, offset) in offsets {
        for ch in source[cursor..offset].chars() {
            if ch == '\n' {
                line += 1;
                column = 1;
            } else {
                column += 1;
            }
        }
        cursor = offset;
        locations[index] = (line, column);
    }
    locations
}

#[cfg(not(rv_scanner))]
pub(super) fn with_error_sites(
    mut items: String,
    input: &Path,
    source: &str,
    starts: &[usize],
    sites: Vec<usize>,
) -> String {
    if sites.is_empty() {
        return items;
    }
    // Do not embed a build machine's directory in a distributable binary.
    let file = input.file_name().unwrap_or_default().to_string_lossy();
    items.push_str("\nconst __RUSTV_ERROR_SITES: &[(&str,u64,u64)] = &[\n");
    for (line, column) in positions(source, starts, sites) {
        writeln!(items, "({file:?},{line},{column}),").unwrap();
    }
    items.push_str("];\n");
    items
}

#[cfg(not(rv_scanner))]
pub(super) fn with_runtime_sites(
    mut items: String,
    input: &Path,
    source: &str,
    starts: &[usize],
    sites: Vec<(usize, String)>,
) -> String {
    if sites.is_empty() {
        return items;
    }
    let file = input.file_name().unwrap_or_default().to_string_lossy();
    let (tokens, functions): (Vec<_>, Vec<_>) = sites.into_iter().unzip();
    items.push_str("\nconst __RUSTV_SITES: &[rustv_std::trace::Site] = &[\n");
    for ((line, column), function) in positions(source, starts, tokens).into_iter().zip(functions) {
        writeln!(items, "rustv_std::trace::Site {{file:{file:?},line:{line},column:{column},function:{function:?}}},").unwrap();
    }
    items.push_str("];\n");
    items
}

#[cfg(rv_scanner)]
use super::scanner::{self, rv_SiteTable as Table};

// The compiler retains the token and source buffers. RustV visits the
// original bytes and assigns positions in registration order.
#[cfg(rv_scanner)]
fn positions(
    source: &str,
    starts: &[usize],
    count: usize,
    token: impl Fn(usize) -> usize,
) -> scanner::RvList<(u64, u64)> {
    scanner::rv_source_positions(
        count as u64,
        |i| starts[token(i as usize)] as u64,
        |i| source.as_bytes()[i as usize] as u64,
    )
}

#[cfg(rv_scanner)]
pub(super) fn with_error_sites(
    items: String,
    input: &Path,
    source: &str,
    starts: &[usize],
    sites: Vec<usize>,
) -> String {
    let positions = positions(source, starts, sites.len(), |i| sites[i]);
    let file = input.file_name().unwrap_or_default().to_string_lossy();
    scanner::rv_source_table(
        items, Table::v_Errors, file.into_owned(), positions,
        |_| unreachable!(), |value| format!("{value:?}"),
    )
}

#[cfg(rv_scanner)]
pub(super) fn with_runtime_sites(
    items: String,
    input: &Path,
    source: &str,
    starts: &[usize],
    sites: Vec<(usize, String)>,
) -> String {
    let positions = positions(source, starts, sites.len(), |i| sites[i].0);
    let file = input.file_name().unwrap_or_default().to_string_lossy();
    scanner::rv_source_table(
        items, Table::v_Frames, file.into_owned(), positions,
        |i| sites[i as usize].1.clone(), |value| format!("{value:?}"),
    )
}

#[cfg(rv_scanner)]
pub(super) fn with_assertion_sites(
    items: String,
    input: &Path,
    source: &str,
    starts: &[usize],
    sites: Vec<usize>,
) -> String {
    let positions = positions(source, starts, sites.len(), |i| sites[i]);
    scanner::rv_source_table(
        items, Table::v_Assertions, input.display().to_string(), positions,
        |_| unreachable!(), |value| format!("{value:?}"),
    )
}
