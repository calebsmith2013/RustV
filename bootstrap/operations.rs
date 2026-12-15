// SPDX-License-Identifier: GPL-3.0-only
//! Signatures of the standard operations that take inline callbacks. The
//! parser needs the callback slots before it can parse their expressions.
//! Each entry gives the operation names, argument count, and pairs of
//! (zero-based callback argument index, number of callback parameters).

use super::super::{spelling, Result};

// These SDK operations only inspect or construct values. No callback,
// spawned work or I/O can introduce a recursive future through a leaf.
// Keep async signatures for named callbacks and previously built libraries.
pub(super) fn value_call(target: &str) -> bool {
    if let Some(standard) = target.strip_prefix("rustv_modules::") {
        if standard.starts_with("text::rv_") || standard.starts_with("math::rv_") {
            return true;
        }
        if standard.starts_with("task::rv_") {
            return false;
        }
        // These libraries are pure. Preserve the indirection whenever a
        // callback could lead back into the current function.
        if let Ok(Some(operation)) = lookup(target) {
            return operation.callbacks.is_empty();
        }
        // The JSON module also contains snapshot I/O. Only inline its
        // in-memory operations. Encoding has worker-backed operations too.
        if let Some(name) = standard.strip_prefix("json::rv_") {
            return matches!(name,
                "decode" | "from_value" | "encode_record" | "encode_record_pretty" |
                "encode_pretty" | "value" | "real" | "fixed" | "number_between" |
                "raw_array" | "raw_field" | "parse_bytes" | "parse" | "encode" |
                "get" | "pointer" | "keys" | "with_field" | "at" | "text" |
                "array" | "bool" | "is_null" | "is_i64" | "int");
        }
        return matches!(standard,
            "encoding::rv_bytes" | "encoding::rv_text" | "encoding::rv_hex" |
            "encoding::rv_unhex" | "encoding::rv_sha256" | "encoding::rv_sha256_parts");
    }
    matches!(target,
        "rv_f32_text" | "rv_byte_at" | "rv_whitespace_width" | "rv_int_text" | "rv_i64_text" | "rv_parse_i64" |
        "rv_csv_row" | "rv_json_string" | "rv_text_join" | "rv_text_split" | "rv_parse_int" | "rv_text_words" |
        "rv_text_contains" | "rv_text_replace" | "rv_clamp" | "rv_bool_then_some" |
        "rv_is_some" | "rv_is_none" | "rv_is_ok" | "rv_is_err" | "rv_option_unwrap_or" |
        "rv_option_ok_or" | "rv_to_i64" | "rv_to_int" | "rv_sqrt" |
        "rv_list_len" | "rv_list_first" | "rv_list_last" | "rv_list_contains" |
        "rv_list_get" | "rv_list_get_range" | "rv_map_len" | "rv_map_contains" |
        "rv_map_get" | "rv_map_get_before" | "rv_map_first_key" | "rv_map_last_key" |
        "rv_map_keys" | "rv_map_values" | "rv_map_iter_keys" | "rv_map_iter_values" |
        "rv_set_from" | "rv_set_values" | "rv_set_len" | "rv_set_contains" |
        "rv_set_is_subset" | "rv_set_is_disjoint" | "rv_set_union" | "rv_set_intersection" |
        "rv_set_difference" | "rv_set_symmetric_difference" | "rv_path" | "rv_path_text")
}

type Group = (&'static [&'static str], usize, &'static [(usize, usize)]);

const COLLECTIONS: &[Group] = &[
    (&["Stack", "stack_size", "stack_peek", "stack_pop", "stack_swap"], 1, &[]),
    (&["stack_push", "stack_extend", "stack_pop_many", "stack_replace"], 2, &[]),
    (&["MultiMap", "multimap", "multi_entries", "multi_count", "multi_keys", "multi_invert"], 1, &[]),
    (&["multi_get", "multi_merge", "multi_take"], 2, &[]),
    (&["multi_add", "multi_contains", "multi_extend", "multi_remove"], 3, &[]),
    (&["priority_queue"], 0, &[]),
    (&["deque", "size", "values", "front", "back", "pop_front", "pop_back"], 1, &[]),
    (&["PriorityQueue", "queued", "highest", "peek", "dequeue"], 1, &[]),
    (&["entries", "from_entries", "try_from_entries", "keys_by_value"], 1, &[]),
    (&["Deque", "Popped", "push_front", "push_back", "rotate", "changes"], 2, &[]),
    (&["Job", "enqueue", "remember"], 3, &[]),
    (&["map_values", "filter_map_values", "try_map_values"], 2, &[(1, 2)]),
    (&["update"], 3, &[(2, 1)]),
    (&["merge_with", "try_merge_with"], 3, &[(2, 3)]),
];

const GRAPH: &[Group] = &[
    (&["Graph", "directed", "undirected", "nodes", "edges", "transpose", "topological",
       "components", "strong_components"], 1, &[]),
    (&["neighbors", "has_node", "add_node", "remove_node", "routes", "distance",
       "path", "depth_first"], 2, &[]),
    (&["has_edge", "connect", "disconnect", "shortest_path"], 3, &[]),
    (&["Routes"], 4, &[]),
];

// Mapper and Reducer are owned function values. Terminal functions can
// also borrow inline callbacks that run before the operation returns.
const ITER: &[Group] = &[
    (&["empty"], 0, &[]),
    (&["Iter", "next", "once", "from_list", "repeat", "flatten", "first", "count", "collect",
       "cycle", "enumerate", "pairwise", "dedup", "try_collect", "last", "unzip"], 1, &[]),
    (&["range", "from_index", "unfold", "map", "filter", "filter_map", "take", "skip",
       "take_while", "skip_while", "chain", "zip", "flat_map", "chunks", "nth", "find", "any", "all",
       "repeat_n", "successors", "iterate", "step_by", "intersperse", "take_until", "map_while",
       "inspect", "windows", "dedup_by", "interleave", "zip_longest", "try_map", "try_filter_map",
       "try_filter", "contains", "split_at"], 2, &[]),
    (&["scan", "zip_with"], 3, &[]),
    (&["fold", "try_fold"], 3, &[(2, 2)]),
    (&["reduce", "try_reduce"], 2, &[(1, 2)]),
    (&["try_for_each", "for_each", "find_map", "position", "count_if", "partition", "unique_by",
       "minmax_by"], 2, &[(1, 1)]),
];

const MATRIX: &[Group] = &[
    (&["valid", "from_rows", "identity", "diagonal", "rows", "transpose", "norm", "normalize",
       "lu", "inverse", "determinant"], 1, &[]),
    (&["zeros", "row", "column", "dot", "outer", "add", "scale", "subtract", "transform",
       "multiply", "power", "solve_lu", "solve", "least_squares"], 2, &[]),
    (&["Matrix", "LU", "get"], 3, &[]),
];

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

const FILE_CALLBACKS: &[Group] = &[
    (&["build_dir"], 2, &[(1, 1)]),
    (&["update_text"], 3, &[(2, 1)]),
];

const TEST: &[Group] = &[
    (&["fixture", "fixture_bytes", "shrink_int"], 1, &[]),
    (&["equal", "not_equal", "expect"], 2, &[]),
    (&["close", "close64"], 3, &[]),
    (&["each", "table"], 2, &[(1, 1)]),
    (&["property"], 3, &[(2, 1)]),
    (&["integers"], 4, &[(3, 1)]),
    (&["check"], 5, &[(2, 1), (3, 1), (4, 1)]),
    (&["Counterexample"], 7, &[]),
];

const TASK: &[Group] = &[
    (&["cancellation", "cpu_count", "group", "signals", "slot"], 0, &[]),
    (&["cache", "cache_clear", "cache_keys", "cancel", "cancel_group", "channel", "channel_of",
       "child", "close", "gather", "is_cancelled", "next", "pending", "receive", "select",
       "slot_read", "try_gather", "try_receive", "wait_cancelled"], 1, &[]),
    (&["cache_get", "cache_peek", "cache_remove", "mark", "marked", "next_timeout", "receive_timeout",
       "receive_until", "select_timeout", "select_until", "send", "take_mark", "try_send",
       "wait_cancelled_timeout"], 2, &[]),
    (&["cache_put", "send_timeout", "send_until", "slot_publish"], 3, &[]),
    (&["parallel_map"], 2, &[(1, 1)]),
    (&["map_limit", "run_until", "submit", "timeout", "try_map"], 3, &[(2, 1)]),
    (&["retry"], 4, &[(3, 1)]),
    (&["retry_until"], 5, &[(4, 1)]),
];

const SEQ: &[Group] = &[
    (&["flatten", "unique", "enumerate", "unzip"], 1, &[]),
    (
        &[
            "chunks",
            "windows",
            "zip",
            "zip_exact",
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
    (&["fold", "try_fold", "zip_with", "zip_longest", "scan"], 3, &[(2, 2)]),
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
            "rposition",
            "partition",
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

const ERROR: &[Group] = &[
    (&["here"], 0, &[]),
    (&["new", "cause", "message", "report", "render", "code", "location", "root", "depth",
       "chain", "capture", "into_text"], 1, &[]),
    (&["context", "with_code", "find_code", "at", "explain", "trace"], 2, &[]),
    (&["with_context"], 2, &[(1, 0)]),
    (&["position"], 3, &[]),
];

const OPTION: &[Group] = &[
    (&["flatten", "transpose", "unzip", "collect"], 1, &[]),
    (&["zip"], 2, &[]),
    (&["or_else", "unwrap_or_else", "ok_or_else"], 2, &[(1, 0)]),
    (
        &["map", "and_then", "filter", "is_some_and", "is_none_or"],
        2,
        &[(1, 1)],
    ),
    (&["zip_with"], 3, &[(2, 2)]),
];

const RESULT: &[Group] = &[
    (&["ok", "err", "flatten", "transpose", "collect", "partition"], 1, &[]),
    (&["zip"], 2, &[]),
    (&["zip_with"], 3, &[(2, 2)]),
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
        "collections" => ("collection", COLLECTIONS),
        "fs" if FILE_CALLBACKS.iter().any(|&(names, _, _)| names.contains(&name)) => ("file", FILE_CALLBACKS),
        "graph" => ("graph", GRAPH),
        "grid" => ("grid", GRID),
        "music" => ("music", MUSIC),
        "history" => ("history", HISTORY),
        "iter" => ("iter", ITER),
        "matrix" => ("matrix", MATRIX),
        "seq" => ("sequence", SEQ),
        "task" => ("task", TASK),
        "test" => ("test", TEST),
        "error" => ("error", ERROR),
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
