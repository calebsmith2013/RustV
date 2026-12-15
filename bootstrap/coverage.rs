// SPDX-License-Identifier: GPL-3.0-only
//! Each axis has one half-open interval for every unguarded pattern.
pub(super) struct Axis {
    pub size: u64,
    pub low: Vec<u64>,
    pub high: Vec<u64>,
}

pub(super) enum Decision {
    Covered,
    Missing(Vec<u64>),
    Unknown,
}

#[cfg(rv_scanner)]
pub(super) use super::scanner::pattern_gap;

// Independent seed implementation of compiler/coverage.rv. Walk the
// boundaries of the active intervals, never every value in an integer range.
#[cfg(not(rv_scanner))]
pub(super) fn pattern_gap(axes: Vec<Axis>, count: usize, mut budget: usize) -> Decision {
    fn visit(
        axes: &[Axis],
        rows: &[usize],
        budget: &mut usize,
        path: &mut Vec<u64>,
    ) -> Option<bool> {
        if rows.is_empty() {
            return Some(true);
        }
        if rows
            .iter()
            .any(|&r| axes.iter().all(|a| a.low[r] == 0 && a.high[r] == a.size))
        {
            return Some(false);
        }
        let (axis, tail) = axes.split_first()?;
        let mut pos = 0;
        while pos < axis.size {
            *budget = budget.checked_sub(rows.len())?;
            let mut next = axis.size;
            let mut selected = Vec::new();
            for &row in rows {
                if axis.low[row] > pos {
                    next = next.min(axis.low[row]);
                } else if axis.high[row] > pos {
                    next = next.min(axis.high[row]);
                    selected.push(row);
                }
            }
            path.push(pos);
            if visit(tail, &selected, budget, path)? {
                return Some(true);
            }
            path.pop();
            pos = next;
        }
        Some(false)
    }
    let mut path = Vec::new();
    let rows: Vec<_> = (0..count).collect();
    match visit(&axes, &rows, &mut budget, &mut path) {
        Some(true) => Decision::Missing(path),
        Some(false) => Decision::Covered,
        None => Decision::Unknown,
    }
}
