// SPDX-License-Identifier: GPL-3.0-only
//! Classify standard calls. The compiler and editor share the signature
//! table for arity, callback positions and generic parameters.

use super::super::{semantic_types, spelling, Result};

// These SDK operations only inspect or construct values. No callback,
// spawned work or I/O can introduce a recursive future through a leaf.
// Keep async signatures for named callbacks and previously built libraries.
pub(super) fn value_call(target: &str) -> bool {
    if let Some(standard) = target.strip_prefix("rustv_modules::") {
        if standard.starts_with("text::rv_") || standard.starts_with("math::rv_") {
            return true;
        }
        if standard.starts_with("task::rv_")
            || standard.strip_prefix("stats::rv_").is_some_and(native_statistics)
        {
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
        "rv_f32_text" | "rv_byte_at" | "rv_text_byte_at" | "rv_whitespace_width" | "rv_int_text" | "rv_i64_text" | "rv_parse_i64" |
        "rv_csv_row" | "rv_json_string" | "rv_text_join" | "rv_text_split" | "rv_parse_int" | "rv_text_words" |
        "rv_text_contains" | "rv_text_replace" | "rv_clamp" | "rv_bool_then_some" |
        "rv_box" | "rv_unbox" |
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

pub(super) fn native_statistics(item: &str) -> bool {
    matches!(item, "table" | "accumulate" | "merge" | "describe" | "histograms" | "ranked"
        | "Table" | "Column" | "Frequency")
}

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
    let kind = match module {
        "collections" => "collection",
        "seq" => "sequence",
        "binary" | "error" | "graph" | "grid" | "history" | "iter" | "matrix" | "music" |
        "option" | "ranges" | "result" | "stats" | "task" | "test" => module,
        "fs" | "io" => "file",
        _ => return Ok(None),
    };
    if let Some((arguments, callbacks)) = semantic_types::operation_layout(target) {
        // Only callback-based file operations need special parsing. Other
        // file operations keep the normal asynchronous I/O path.
        if matches!(module, "fs" | "io") && callbacks.is_empty() { return Ok(None); }
        return Ok(Some(Operation { module, name, arguments, callbacks }));
    }
    if matches!(module, "fs" | "io") { return Ok(None); }
    let mut message = format!("unknown {kind} operation {module}.{name}");
    if let Some(best) = spelling::closest(name, semantic_types::operation_names(module)) {
        message.push_str(&format!("\n  = did you mean `{best}`?"));
    }
    Err(message)
}
