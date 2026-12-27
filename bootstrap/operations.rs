// SPDX-License-Identifier: GPL-3.0-only
//! Classify standard calls. The compiler and editor share the signature
//! table for arity, callback positions and generic parameters.

use super::super::{semantic_types, spelling, Result};
#[cfg(rv_scanner)]
use super::super::scanner::{rv_core_operation, rv_CoreUse as CoreUse};

// Stored core functions need a real runtime entry point taking values.
// Mutating operations and compiler syntax have no such entry point.
#[cfg(rv_scanner)]
pub(super) fn core_function(target: &str) -> bool {
    rv_core_operation(target.into(), CoreUse::v_Stored)
}

#[cfg(not(rv_scanner))]
pub(super) fn core_function(target: &str) -> bool {
    prelude_value(target) || matches!(target,
        "rv_print" | "rv_stderr" | "rv_sleep" | "rv_stdout_terminal" | "rv_args" |
        "rv_mounts" | "rv_space" | "rv_space_with_timeout" | "rv_write_bytes" |
        "rv_load_glb" | "rv_load_ppm" | "rv_load_png" | "rv_decode_png" | "rv_encode_png" |
        "rv_image_bytes" | "rv_image_from_pixels" | "rv_image_height" | "rv_image_pixel" |
        "rv_image_rgba" | "rv_image_width" | "rv_base_image" | "rv_base_uv_set" |
        "rv_has_base_image" | "rv_index_count" | "rv_position_axis" | "rv_position_count" |
        "rv_uv_axis" | "rv_vertex_channel" | "rv_vertex_index")
}

// These three prelude functions take an element type and a constant length.
#[cfg(rv_scanner)]
pub(super) fn fixed_array(target: &str) -> bool {
    rv_core_operation(target.into(), CoreUse::v_Array)
}

#[cfg(not(rv_scanner))]
pub(super) fn fixed_array(target: &str) -> bool {
    matches!(target, "rv_array_len" | "rv_array_get" | "rv_array_to_list")
}

// These entry points can also use direct calls for value arguments.
#[cfg(rv_scanner)]
pub(super) fn prelude_value(target: &str) -> bool {
    rv_core_operation(target.into(), CoreUse::v_Direct)
}

#[cfg(not(rv_scanner))]
pub(super) fn prelude_value(target: &str) -> bool {
    fixed_array(target) || matches!(target,
        "rv_f32_text" | "rv_byte_at" | "rv_text_byte_at" | "rv_whitespace_width" | "rv_int_text" | "rv_i64_text" | "rv_parse_i64" |
        "rv_csv_row" | "rv_json_string" | "rv_text_join" | "rv_text_split" | "rv_parse_int" | "rv_text_words" |
        "rv_text_contains" | "rv_text_replace" | "rv_clamp" | "rv_bool_then_some" |
        "rv_box" | "rv_unbox" | "rv_hash_code" |
        "rv_is_some" | "rv_is_none" | "rv_is_ok" | "rv_is_err" | "rv_option_unwrap_or" |
        "rv_option_ok_or" | "rv_to_i64" | "rv_to_int" | "rv_to_i8" | "rv_to_u8" |
        "rv_to_i16" | "rv_to_u16" | "rv_to_i32" | "rv_to_u32" | "rv_sqrt" |
        "rv_list_is_sorted" | "rv_list_len" | "rv_list_first" | "rv_list_last" | "rv_list_contains" |
        "rv_list_get" | "rv_list_get_range" | "rv_map_len" | "rv_map_contains" |
        "rv_map_get" | "rv_map_get_before" | "rv_map_first_key" | "rv_map_last_key" |
        "rv_map_keys" | "rv_map_values" | "rv_map_iter_keys" | "rv_map_iter_values" |
        "rv_set_from" | "rv_set_values" | "rv_set_len" | "rv_set_contains" |
        "rv_set_is_subset" | "rv_set_is_disjoint" | "rv_set_union" | "rv_set_intersection" |
        "rv_set_difference" | "rv_set_symmetric_difference" | "rv_path" | "rv_path_text")
}

// Look up the signature while choosing the call form. The parser keeps
// that decision until it has finished reading nested arguments.
#[cfg(rv_scanner)]
fn library_name(target: &str) -> Option<(&str, &str)> {
    semantic_types::catalog_target(target, true)
}

#[cfg(not(rv_scanner))]
fn library_name(target: &str) -> Option<(&str, &str)> {
    target.strip_prefix("rustv_modules::")?.split_once("::rv_")
}

#[cfg(rv_scanner)]
pub(super) fn native_statistics(item: &str) -> bool {
    super::super::scanner::rv_native_statistics(item.to_owned())
}

#[cfg(not(rv_scanner))]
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

pub(super) struct Resolution<'a> {
    pub operation: Option<Operation<'a>>,
    pub direct: Option<bool>,
}

#[cfg(rv_scanner)]
pub(super) fn lookup(target: &str) -> Result<Resolution<'_>> {
    use super::super::scanner::{rv_library_operation, rv_operation_diagnostic};
    let Some((module, name)) = library_name(target) else {
        return Ok(Resolution { operation: None, direct: None });
    };
    let mut entry = None;
    let plan = rv_library_operation(module.into(), || name.into(), || {
        let (arguments, callbacks) = semantic_types::operation_layout(target)?;
        entry = Some(Operation { module, name, arguments, callbacks });
        Some(!callbacks.is_empty())
    }).map_err(|group| {
        let best = spelling::closest(name, semantic_types::operation_names(module));
        rv_operation_diagnostic(group, module.into(), name.into(), best.map(str::to_owned))
    })?;
    Ok(Resolution {
        operation: if plan.p_checked { entry } else { None },
        direct: Some(plan.p_direct),
    })
}

#[cfg(not(rv_scanner))]
pub(super) fn lookup(target: &str) -> Result<Resolution<'_>> {
    let Some((module, name)) = library_name(target) else {
        return Ok(Resolution { operation: None, direct: None });
    };
    let operation = checked_operation(target, module, name)?;
    let direct = match module {
        "text" | "math" => true,
        "task" => false,
        "stats" if native_statistics(name) => false,
        "json" => matches!(name,
            "decode" | "from_value" | "encode_record" | "encode_record_pretty" |
            "encode_pretty" | "value" | "real" | "fixed" | "number_between" |
            "raw_array" | "raw_field" | "parse_bytes" | "parse" | "encode" |
            "get" | "pointer" | "keys" | "with_field" | "at" | "text" |
            "array" | "bool" | "is_null" | "is_i64" | "int"),
        "encoding" => matches!(name,
            "bytes" | "text" | "hex" | "unhex" | "sha256" | "sha256_parts"),
        _ => operation.as_ref().is_some_and(|entry| entry.callbacks.is_empty()),
    };
    Ok(Resolution { operation, direct: Some(direct) })
}

#[cfg(not(rv_scanner))]
fn checked_operation<'a>(
    target: &str,
    module: &'a str,
    name: &'a str,
) -> Result<Option<Operation<'a>>> {
    let kind = match module {
        "collections" => "collection",
        "seq" => "sequence",
        "algorithms" | "binary" | "error" | "graph" | "grid" | "history" | "iter" | "matrix" | "initrd" | "physics" | "autodiff" | "safetensors" | "multipart" | "sse" | "sensors" | "packed" | "datagrid" | "compression" | "decimal" | "tokenizer" | "transformer" | "http_stream" | "dsp" | "plot" | "strokes" | "vision" | "atlas" | "fat" | "disk" | "buffer" | "elf" | "pe" | "uefi" | "arduino" | "firmware" | "source" | "modbus" | "mqtt" | "wire" | "devices" | "html" | "webapp" | "ui" | "layout" | "forms" | "navigation" | "neural" | "tensor" | "music" | "numeric" |
        "option" | "parallel" | "ranges" | "result" | "stats" | "task" | "test" | "unicode" => module,
        "fs" | "io" => "file",
        "terminal" => "terminal",
        _ => return Ok(None),
    };
    if let Some((arguments, callbacks)) = semantic_types::operation_layout(target) {
        // File and terminal callbacks borrow the caller until they return.
        // Other operations keep the normal asynchronous I/O path.
        if matches!(module, "fs" | "io" | "terminal") && callbacks.is_empty() { return Ok(None); }
        return Ok(Some(Operation { module, name, arguments, callbacks }));
    }
    if matches!(module, "fs" | "io" | "terminal") { return Ok(None); }
    let mut message = format!("unknown {kind} operation {module}.{name}");
    if let Some(best) = spelling::closest(name, semantic_types::operation_names(module)) {
        message.push_str(&format!("\n  = did you mean `{best}`?"));
    }
    Err(message)
}
