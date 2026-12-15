// SPDX-License-Identifier: GPL-3.0-only
//! Source locations for explicit error frames and assertion failures.
use std::fmt::Write;
use std::path::Path;

// Nested calls finish in evaluation order. Scan the file once in source
// order and restore the index assigned to each site during parsing.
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
