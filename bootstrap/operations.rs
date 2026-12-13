// SPDX-License-Identifier: GPL-3.0-only
//! Signatures of the standard operations that take inline callbacks. The
//! parser needs the callback slots before it can parse their expressions.
//! Each entry gives the operation names, argument count, and pairs of
//! (zero-based callback argument index, number of callback parameters).

use super::super::{spelling, Result};

type Group = (&'static [&'static str], usize, &'static [(usize, usize)]);

const GRID: &[Group] = &[
    (&["valid", "from_rows", "rows", "columns", "transpose", "regions"], 1, &[]),
    (&["Cell", "from_cells", "cell", "row", "column", "rotated", "neighbor_counts"], 2, &[]),
    (&["Routes", "routes_to", "distance", "next_step", "path"], 2, &[]),
    (&["Grid", "filled", "index", "get", "neighbors4", "neighbors8", "region"], 3, &[]),
    (&["with_cells", "line", "flipped"], 3, &[]),
    (&["with_cell", "flood_fill", "paste"], 4, &[]),
    (&["crop"], 5, &[]),
    (&["find", "positions", "trim"], 2, &[(1, 1)]),
    (&["overlay"], 5, &[(4, 1)]),
    (&["routes_for"], 3, &[(2, 1)]),
    (&["generate", "zip_with"], 3, &[(2, 2)]),
    (&["map_indexed"], 2, &[(1, 3)]),
];

const HISTORY: &[Group] = &[
    (&["Timeline"], 4, &[]),
    (&["can_undo", "can_redo", "clear", "undo", "redo"], 1, &[]),
    (&["start", "record", "record_if_changed"], 2, &[]),
    (&["edit", "try_edit"], 2, &[(1, 1)]),
];

const MUSIC: &[Group] = &[
    (&["key", "name", "frequency", "chord", "parse", "format", "beats"], 1, &[]),
    (&["Step", "keys_at", "transpose"], 2, &[]),
];

const SEQ: &[Group] = &[
    (&["flatten", "unique"], 1, &[]),
    (
        &[
            "chunks",
            "windows",
            "cycle_at",
            "lower_bound",
            "upper_bound",
            "binary_search",
            "merge",
            "rotated",
            "step_by",
            "interleave",
            "intersperse",
        ],
        2,
        &[],
    ),
    (&["fold", "try_fold", "zip_with", "scan"], 3, &[(2, 2)]),
    (&["merge_by"], 3, &[(2, 1)]),
    (
        &[
            "map_indexed",
            "try_map_indexed",
            "filter_map_indexed",
            "try_filter_map_indexed",
            "pairwise",
            "reduce",
        ],
        2,
        &[(1, 2)],
    ),
    (
        &[
            "map",
            "try_map",
            "try_for_each",
            "filter",
            "try_filter",
            "filter_map",
            "try_filter_map",
            "flat_map",
            "find",
            "try_find",
            "position",
            "partition_point",
            "any",
            "all",
            "unique_by",
            "group_by",
            "count_by",
            "find_map",
            "try_find_map",
            "take_while",
            "drop_while",
            "chunk_by",
            "generate",
            "min_by",
            "max_by",
        ],
        2,
        &[(1, 1)],
    ),
];

const OPTION: &[Group] = &[
    (&["flatten", "transpose"], 1, &[]),
    (&["or_else", "unwrap_or_else", "ok_or_else"], 2, &[(1, 0)]),
    (
        &["map", "and_then", "filter", "is_some_and", "is_none_or"],
        2,
        &[(1, 1)],
    ),
    (&["zip_with"], 3, &[(2, 2)]),
];

const RESULT: &[Group] = &[
    (&["ok", "err", "flatten", "transpose"], 1, &[]),
    (
        &[
            "map",
            "map_err",
            "and_then",
            "or_else",
            "unwrap_or_else",
            "is_ok_and",
            "is_err_and",
        ],
        2,
        &[(1, 1)],
    ),
];

pub(super) struct Operation<'a> {
    pub module: &'a str,
    pub name: &'a str,
    pub arguments: usize,
    pub callbacks: &'static [(usize, usize)],
}

pub(super) fn lookup(target: &str) -> Result<Option<Operation<'_>>> {
    let Some((module, name)) = target
        .strip_prefix("rustv_modules::")
        .and_then(|rest| rest.split_once("::rv_"))
    else {
        return Ok(None);
    };
    let (kind, groups) = match module {
        "grid" => ("grid", GRID),
        "music" => ("music", MUSIC),
        "history" => ("history", HISTORY),
        "seq" => ("sequence", SEQ),
        "option" => ("option", OPTION),
        "result" => ("result", RESULT),
        _ => return Ok(None),
    };
    for &(names, arguments, callbacks) in groups {
        if names.contains(&name) {
            return Ok(Some(Operation {
                module,
                name,
                arguments,
                callbacks,
            }));
        }
    }
    let mut message = format!("unknown {kind} operation {module}.{name}");
    let names = groups
        .iter()
        .flat_map(|(names, _, _)| names.iter().copied());
    if let Some(best) = spelling::closest(name, names) {
        message.push_str(&format!("\n  = did you mean `{best}`?"));
    }
    Err(message)
}
