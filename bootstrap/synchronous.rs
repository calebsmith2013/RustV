// SPDX-License-Identifier: GPL-3.0-only
//! Synchronous modules for fixed-step engines and other callback hosts. The
//! generated module needs only Rust's standard library on its target.
use super::{compile_sources, Libraries, Result};
use std::collections::{HashMap, HashSet};
use std::{fs, path::Path, process::Command};

#[cfg(not(target_arch = "wasm32"))]
pub(super) const USAGE: &str = "rustv1 emit-sync [--source-map] [--inline|--slices|--export-runtime|--use-root-runtime|--use-runtime PATH] SOURCE... -o MODULE.rs";

#[derive(Default, PartialEq)]
pub(super) enum Runtime {
    #[default]
    Local,
    Export,
    Import(String),
}

// Specialize only the compiler's own value helpers. Application expressions
// and calls use the normal parser, which emits direct calls in this mode.
#[cfg(rv_scanner)]
fn support(export: bool) -> &'static str {
    use std::sync::OnceLock;
    static LOCAL: OnceLock<String> = OnceLock::new();
    static SHARED: OnceLock<String> = OnceLock::new();
    let entry = if export { &SHARED } else { &LOCAL };
    entry.get_or_init(|| {
        let modules = [
            include_str!("scalar.rs"),
            include_str!("pure.rs"),
            include_str!("collections.rs"),
            include_str!("sets.rs"),
            include_str!("maps.rs"),
            include_str!("slices.rs"),
        ];
        super::scanner::rv_runtime_prelude(
            export, include_str!("value_types.rs").into(),
            super::scanner::RvList::new(modules.into_iter().map(str::to_owned).collect()),
            include_str!("sorting.rs").into(),
        )
    })
}

#[cfg(not(rv_scanner))]
fn support(export: bool) -> String {
    let sort = include_str!("sorting.rs")
        .replace("impl AsyncFn(", "impl Fn(")
        .replace(".await", "");
    [
        "use std::sync::Arc;\n",
        // The host may use Rust 2018, where checked conversions are not
        // part of the prelude. Import traits without binding their names.
        "use std::convert::{TryFrom as _, TryInto as _};\n",
        include_str!("value_types.rs"),
        // Match the native prelude. Import helpers by glob so a user
        // function or record can take precedence in the enclosing module.
        if export {
            "#[doc(hidden)]\npub(crate) mod __rustv_prelude {\nuse super::Arc;\n"
        } else {
            "mod __rustv_prelude {\nuse super::Arc;\n"
        },
        "pub use super::{RvBox, RvList, RvMap, RvSet};\n",
        "use std::convert::{TryFrom as _, TryInto as _};\n",
        include_str!("scalar.rs"),
        include_str!("pure.rs"),
        include_str!("collections.rs"),
        include_str!("sets.rs"),
        include_str!("maps.rs"),
        include_str!("slices.rs"),
        &sort,
        "pub fn rv_print(text: String) { println!(\"{text}\"); }\n",
        "pub fn rv_stderr(text: String) { eprintln!(\"{text}\"); }\n",
        "}\npub use self::__rustv_prelude::*;\n",
    ]
    .join("\n")
    .replace("pub async fn ", "pub fn ")
}

// Inline the same UTF-8, iterator and decimal implementations as the native
// library. Generated modules also build outside an SDK tree, where relative
// #[path] imports and the runtime crate would be unavailable.
#[cfg(rv_scanner)]
fn text_module() -> &'static str {
    static HOST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HOST.get_or_init(|| super::scanner::rv_runtime_text(
        include_str!("values/text_segments.rs").into(),
        include_str!("values/text_storage.rs").into(),
    ))
}

#[cfg(not(rv_scanner))]
fn text_module() -> String {
    let segments = include_str!("values/text_segments.rs")
        .replace("super::values::", "super::")
        .replace("use rustv_std::", "use super::super::super::");
    let storage = include_str!("values/text_storage.rs");
    format!("mod segments {{\n{segments}\n}}\nmod host {{\n{storage}\n}}\n")
}

// Share the SDK byte operations, including lazy iterators. Standalone
// callers have no package dependencies or relative source files.
#[cfg(rv_scanner)]
fn bytes_module() -> &'static str {
    static HOST: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    HOST.get_or_init(|| super::scanner::rv_runtime_bytes(
        include_str!("values/byte_storage.rs").into(),
        include_str!("values/byte_segments.rs").into(),
        include_str!("values/byte_pairs.rs").into(),
    ))
}

#[cfg(not(rv_scanner))]
fn bytes_module() -> String {
    let storage = include_str!("values/byte_storage.rs");
    let segments = include_str!("values/byte_segments.rs")
        .replace("rustv_std::", "super::super::super::")
        .replace("super::search::rustv::", "super::");
    let pairs = include_str!("values/byte_pairs.rs");
    format!(
        "mod host {{\n{storage}\n}}\nmod segments {{\n{segments}\n}}\n\
         pub use segments::{{Chunks, Lines, Windows}};\n\
         pub type SplitPair = rv_SplitPair;\n\
         pub type AsciiRun = rv_AsciiRun;\n\
         pub type AsciiRuns = rv_AsciiRuns;\n{pairs}"
    )
}

// Shared by standalone, C and borrowed-slice backends. These algorithms
// use only the scalar prelude unless a hosted caller requests fixed64.
#[cfg(not(rv_prebuilt))]
pub(super) use translate_math as math_algorithms;

#[cfg(rv_prebuilt)]
pub(super) fn math_algorithms(with_text: bool) -> Result<&'static str> {
    compiled(if with_text { "@math-text" } else { "@math" })
        .map(|(_, body)| body).ok_or_else(|| "missing embedded math".into())
}

pub(super) fn translate_math(with_text: bool) -> Result<String> {
    let mut libraries = Libraries {
        synchronous: true,
        host_declarations: true,
        ..Default::default()
    };
    let mut inputs = vec![(Path::new("core/math/math.rv"), include_str!("../core/math/math.rv"))];
    inputs.push((Path::new("core/math/elementary.rv"), include_str!("../core/math/elementary.rv")));
    inputs.push((Path::new("core/math/angles.rv"), include_str!("../core/math/angles.rv")));
    if with_text {
        inputs.push((Path::new("core/text/math_text.rv"), include_str!("../core/text/math_text.rv")));
    }
    let mut items = compile_sources(&inputs, &mut libraries)?;
    items.push_str(concat!("\n/*\n", include_str!("../core/math/LICENSE.math.txt"), "*/\n"));
    Ok(format!("\nuse super::super::{{rustv_modules, rv_option_unwrap_or, rv_to_i64, rv_to_int, rv_to_u32, RvAdd, RvInteger}};\n{items}\n"))
}

// Only lowered identifiers enter the planner. Collect distinct names so
// the generated compiler need not own another copy of a large module.
fn native_kernel_plan(program: &str, contract: bool) -> (bool, bool, bool) {
    let intrinsics = include_str!("native_intrinsics.api");
    let references = program.split("native::").skip(1).map(|tail| {
        let end = tail.find(|c: char| c != '_' && !c.is_alphanumeric()).unwrap_or(tail.len());
        &tail[..end]
    }).collect::<std::collections::BTreeSet<_>>();
    #[cfg(rv_scanner)]
    {
        use super::scanner;
        let names = references.into_iter().map(str::to_owned).collect();
        scanner::rv_native_kernel_plan(intrinsics.to_owned(), scanner::RvList::new(names), contract)
    }
    #[cfg(not(rv_scanner))]
    {
        // The seed generates the RustV planner before it can call it.
        let spans = intrinsics.lines().collect::<std::collections::BTreeSet<_>>();
        let mut plan = (contract, contract, contract);
        for name in references.difference(&spans) {
            plan.0 = true;
            plan.1 |= name.starts_with("rv_png_") || name.starts_with("Png") || name.starts_with("rv_Png");
            plan.2 |= name.starts_with("rv_photo_") || name.starts_with("Photo") || name.starts_with("rv_Photo");
        }
        plan
    }
}

// Register the same allocation-free RustV helpers for both native ABIs.
pub(super) fn native_algorithms(slices: bool, program: &str) -> Result<String> {
    let contract = slices && std::env::var_os("RUSTV_CONTRACT_KERNEL").is_some();
    let (kernels, png, photo) = native_kernel_plan(program, contract);
    if !kernels {
        return Ok(String::new());
    }
    let mut libraries = Libraries {
        synchronous: true,
        host_declarations: true,
        abi: Some(super::abi::Interface::new(slices)),
        ..Default::default()
    };
    let mut sources = vec![
        (Path::new("core/native/native_fields.rv"), include_str!("../core/native/native_fields.rv")),
        (Path::new("core/native/native_json.rv"), include_str!("../core/native/native_json.rv")),
        (Path::new("core/native/native_checksum.rv"), include_str!("../core/native/native_checksum.rv")),
        (Path::new("core/native/native_boot.rv"), include_str!("../core/native/native_boot.rv")),
        (Path::new("core/native/native_acpi.rv"), include_str!("../core/native/native_acpi.rv")),
        (Path::new("core/native/native_apic.rv"), include_str!("../core/native/native_apic.rv")),
        (Path::new("core/native/native_tables.rv"), include_str!("../core/native/native_tables.rv")),
        (Path::new("core/native/native_pci.rv"), include_str!("../core/native/native_pci.rv")),
        (Path::new("core/native/native_frames.rv"), include_str!("../core/native/native_frames.rv")),
        (Path::new("core/native/native_heap.rv"), include_str!("../core/native/native_heap.rv")),
        (Path::new("core/native/native_ramfs.rv"), include_str!("../core/native/native_ramfs.rv")),
        (Path::new("core/native/native_vfs.rv"), include_str!("../core/native/native_vfs.rv")),
        (Path::new("core/initrd/cpio.rv"), include_str!("../core/initrd/cpio.rv")),
        (Path::new("core/native/native_initrd.rv"), include_str!("../core/native/native_initrd.rv")),
        (Path::new("core/native/native_paging.rv"), include_str!("../core/native/native_paging.rv")),
        (Path::new("core/native/native_fault.rv"), include_str!("../core/native/native_fault.rv")),
        (Path::new("core/native/native_surface.rv"), include_str!("../core/native/native_surface.rv")),
        (Path::new("core/native/native_console.rv"), include_str!("../core/native/native_console.rv")),
        (Path::new("core/native/native_canvas.rv"), include_str!("../core/native/native_canvas.rv")),
        (Path::new("core/native/native_atlas.rv"), include_str!("../core/native/native_atlas.rv")),
        (Path::new("core/native/native_serial.rv"), include_str!("../core/native/native_serial.rv")),
        (Path::new("core/native/native_input.rv"), include_str!("../core/native/native_input.rv")),
        (Path::new("core/native/native_keys.rv"), include_str!("../core/native/native_keys.rv")),
        (Path::new("core/native/native_mouse.rv"), include_str!("../core/native/native_mouse.rv")),
        (Path::new("core/native/native_ata.rv"), include_str!("../core/native/native_ata.rv")),
        (Path::new("core/native/native_virtio.rv"), include_str!("../core/native/native_virtio.rv")),
        (Path::new("core/native/native_dma.rv"), include_str!("../core/native/native_dma.rv")),
        (Path::new("core/native/native_registers.rv"), include_str!("../core/native/native_registers.rv")),
        (Path::new("core/native/native_io.rv"), include_str!("../core/native/native_io.rv")),
        (Path::new("core/native/native_blocks.rv"), include_str!("../core/native/native_blocks.rv")),
        (Path::new("core/uefi/disk_tables.rv"), include_str!("../core/uefi/disk_tables.rv")),
        (Path::new("core/native/native_partitions.rv"), include_str!("../core/native/native_partitions.rv")),
        (Path::new("core/native/native_gpt.rv"), include_str!("../core/native/native_gpt.rv")),
        (Path::new("core/native/native_work.rv"), include_str!("../core/native/native_work.rv")),
        (Path::new("core/native/native_time.rv"), include_str!("../core/native/native_time.rv")),
        (Path::new("core/native/native_mailbox.rv"), include_str!("../core/native/native_mailbox.rv")),
        (Path::new("core/uefi/fat_tables.rv"), include_str!("../core/uefi/fat_tables.rv")),
        (Path::new("core/native/native_fat.rv"), include_str!("../core/native/native_fat.rv")),
        (Path::new("core/native/native_fat_stream.rv"), include_str!("../core/native/native_fat_stream.rv")),
    ];
    if png || photo {
        sources.extend([
            (Path::new("core/compression/deflate.rv"), include_str!("../core/compression/deflate.rv")),
            (Path::new("core/compression/inflate.rv"), include_str!("../core/compression/inflate.rv")),
            (Path::new("core/raster/raster_binary.rv"), include_str!("../core/raster/raster_binary.rv")),
        ]);
    }
    if photo {
        sources.extend([
            (Path::new("core/raster/jpeg/raster_jpeg.rv"), include_str!("../core/raster/jpeg/raster_jpeg.rv")),
            (Path::new("core/raster/jpeg/raster_jpeg_dct.rv"), include_str!("../core/raster/jpeg/raster_jpeg_dct.rv")),
            (Path::new("core/raster/jpeg/raster_jpeg_lossless.rv"), include_str!("../core/raster/jpeg/raster_jpeg_lossless.rv")),
            (Path::new("core/raster/jpeg/raster_jpeg_layout.rv"), include_str!("../core/raster/jpeg/raster_jpeg_layout.rv")),
            (Path::new("core/raster/jpeg/raster_jpeg_pixels.rv"), include_str!("../core/raster/jpeg/raster_jpeg_pixels.rv")),
            (Path::new("core/raster/jpeg/raster_jpeg_scan.rv"), include_str!("../core/raster/jpeg/raster_jpeg_scan.rv")),
            (Path::new("core/raster/jpeg/raster_jpeg_tables.rv"), include_str!("../core/raster/jpeg/raster_jpeg_tables.rv")),
            (Path::new("core/raster/webp/raster_vp8.rv"), include_str!("../core/raster/webp/raster_vp8.rv")),
            (Path::new("core/raster/webp/raster_vp8_filter.rv"), include_str!("../core/raster/webp/raster_vp8_filter.rv")),
            (Path::new("core/raster/webp/raster_vp8_frame.rv"), include_str!("../core/raster/webp/raster_vp8_frame.rv")),
            (Path::new("core/raster/webp/raster_vp8_modes.rv"), include_str!("../core/raster/webp/raster_vp8_modes.rv")),
            (Path::new("core/raster/webp/raster_vp8_pixels.rv"), include_str!("../core/raster/webp/raster_vp8_pixels.rv")),
            (Path::new("core/raster/webp/raster_vp8_predict.rv"), include_str!("../core/raster/webp/raster_vp8_predict.rv")),
            (Path::new("core/raster/webp/raster_vp8_tables.rv"), include_str!("../core/raster/webp/raster_vp8_tables.rv")),
            (Path::new("core/raster/webp/raster_vp8_transform.rv"), include_str!("../core/raster/webp/raster_vp8_transform.rv")),
            (Path::new("core/raster/webp/raster_webp.rv"), include_str!("../core/raster/webp/raster_webp.rv")),
            (Path::new("core/raster/webp/raster_webp_lossless.rv"), include_str!("../core/raster/webp/raster_webp_lossless.rv")),
            (Path::new("core/raster/webp/raster_webp_prefix.rv"), include_str!("../core/raster/webp/raster_webp_prefix.rv")),
            (Path::new("core/raster/webp/raster_webp_transform.rv"), include_str!("../core/raster/webp/raster_webp_transform.rv")),
            (Path::new("core/raster/raster_photo_blocks.rv"), include_str!("../core/raster/raster_photo_blocks.rv")),
            (Path::new("core/native/native_photo.rv"), include_str!("../core/native/native_photo.rv")),
        ]);
    }
    if png {
        sources.extend([
            (Path::new("core/raster/raster_png_blocks.rv"), include_str!("../core/raster/raster_png_blocks.rv")),
            (Path::new("core/native/native_png.rv"), include_str!("../core/native/native_png.rv")),
        ]);
    }
    // The slice contract harness compiles from a frozen tree. Do not
    // attribute code embedded by an older compiler to an edited file.
    if contract {
        for (path, source) in &sources {
            if fs::read(path).ok().as_deref() != Some(source.as_bytes()) {
                return Err(format!(
                    "embedded kernel differs from {} in the test snapshot. Rebuild the selected compiler",
                    path.display()
                ));
            }
        }
    }
    let items = compile_sources(&sources, &mut libraries)?;
    #[cfg(rv_scanner)]
    {
        let (header, aliases) = super::scanner::rv_native_kernel_frame(
            include_str!("records.api").into(), png, photo, contract,
        );
        Ok(format!("{header}{items}{aliases}"))
    }
    #[cfg(not(rv_scanner))]
    {
        let verified = if contract { "// RustV kernel sources verified\n" } else { "" };
        let mut items = items;
        // Constructors already have generated names. Parameter and return
        // types need aliases too. Derive them from the same public records as
        // the type checker, leaving the eight borrowed spans to the ABI.
        for name in include_str!("records.api").lines()
            .filter_map(|line| line.strip_prefix("record\tnative."))
            .filter_map(|record| record.split('\t').next())
        {
            if !png && matches!(name, "Png" | "PngSpace") || !photo && name == "Photo" {
                continue;
            }
            items.push_str(&format!("\npub type {name} = rv_{name};"));
        }
        // A predicate on a simple place lowers to a borrow. A predicate on
        // a computed value calls the same scalar prelude as the kernel.
        Ok(format!("\n{verified}use super::super::{{rustv_modules, RvPropagate, RvAdd, RvInteger, RvNumber, RvArray, RvSequence, RvWriteIndex,
        rv_is_some, rv_is_none, rv_is_ok, rv_is_err, rv_option_unwrap_or, rv_option_ok_or, rv_bool_then_some}};\n{items}\n"))
    }
}

#[cfg(rv_scanner)]
fn synchronous_values(source: &str) -> String {
    super::scanner::rv_adapter_values(source.to_owned())
}

#[cfg(not(rv_scanner))]
fn synchronous_values(source: &str) -> String {
    source.replace("use rustv_std::", "use super::super::")
        .replace("async fn ", "fn ")
        .replace("impl AsyncFn(", "impl Fn(")
        .replace(".await", "")
}

// A bare name shares the public catalog between the native and synchronous
// SDKs. An explicit adapter supplies extra code or no host names at all.
macro_rules! embedded_modules {
    (@adapter) => { None };
    (@adapter $types:expr) => { Some($types) };
    ($($name:literal $(=> $types:expr)?),* $(,)?) => {
        pub(super) fn supports(name: &str) -> bool {
            matches!(name, "math" $(| $name)*)
        }

        const EMBEDDED: &[(&str, &str, Option<&str>)] = &[
            $(($name, include_str!(concat!("../core/", $name, "/", $name, ".rv")),
                embedded_modules!(@adapter $($types)?))),*
        ];
    };
}

// Emit aliases for the public types, including records with private fields.
// Keep the seed independent of the RustV frontend it is about to compile.
#[cfg(rv_scanner)]
fn catalog_aliases(module: &str) -> String {
    static ALIASES: std::sync::OnceLock<std::collections::BTreeMap<String, String>> =
        std::sync::OnceLock::new();
    let aliases = ALIASES.get_or_init(|| {
        super::scanner::rv_adapter_aliases(include_str!("library_types.api").to_owned()).into_map()
    });
    aliases.get(module).cloned().unwrap_or_default()
}

#[cfg(not(rv_scanner))]
fn catalog_aliases(module: &str) -> String {
    let mut out = String::new();
    for line in include_str!("library_types.api").lines() {
        let mut fields = line.split('\t');
        if fields.next() != Some(module) { continue; }
        let (Some(name), Some(params)) = (fields.next(), fields.next()) else { continue };
        let mut applied = name.to_owned();
        if params != "-" {
            let names = params.split(',').map(|arg| arg.split([':', '=']).next().unwrap())
                .collect::<Vec<_>>();
            applied.push_str(&format!("<{}>", names.join(", ")));
        }
        out.push_str(&format!("pub type {applied} = rv_{applied};\n"));
    }
    out
}

// Other SDK modules use explicit native adapters. In particular, a public
// type need not be implemented by the primary RustV source for a module.
pub(super) fn sdk_aliases(module: &str) -> String {
    if EMBEDDED.iter().any(|&(name, _, types)| module == name && types.is_none()) {
        catalog_aliases(module)
    } else {
        String::new()
    }
}

embedded_modules! {
    "algorithms" => "",
    "bigdecimal",
    "calendar",
    "case",
    "cbor",
    "crc",
    "cron",
    "devicetree",
    "diff",
    "fuzzy",
    "humanize",
    "multiboot",
    "packet",
    "psf",
    "semver",
    "sketch",
    "tar",
    "editing",
    "encoding" => "",
    "error" => include_str!("values/error_host.rs"),
    "geo",
    "graph",
    "grid",
    "bytes" => "",
    "binary",
    "collections",
    "history",
    "iter" => include_str!("values/iter_types.rs"),
    "matrix",
    "initrd",
    "physics",
    "autodiff",
    "safetensors",
    "multipart",
    "sse",
    "packed",
    "sensors",
    "datagrid",
    "decimal",
    "tokenizer",
    "transformer",
    "http_stream",
    "dsp",
    "plot",
    "strokes",
    "vision",
    "atlas",
    "fat",
    "disk",
    "buffer",
    "elf",
    "pe",
    "uefi",
    "arduino",
    "firmware",
    "source",
    "modbus",
    "mqtt",
    "wire",
    "devices",
    "html",
    "webapp",
    "ui",
    "layout",
    "forms",
    "navigation",
    "neural",
    "tensor",
    "music",
    "numeric",
    "option" => "",
    "pcm",
    "random" => "",
    "ranges",
    "resample",
    "result" => "",
    "seq" => include_str!("values/seq_types.rs"),
    "stats" => include_str!("values/stats_types.rs"),
    "text" => include_str!("values/text_types.rs"),
    "tracing",
    "tween" => "",
    "unicode" => "",
    "url" => "pub type Ip = rv_Ip;\npub type Network = rv_Network;\n",
}

// A RustV library can import other libraries. Follow their declarations
// until no import is new. Compile each module once, including self-imports
// for host functions. Emit by registry order, never by hash iteration.
fn compile_imports(
    imports: &mut HashSet<String>,
    mut remember: impl FnMut(&'static str, &HashSet<String>),
) -> Result<HashMap<&'static str, String>> {
    let mut modules = HashMap::new();
    loop {
        let before = imports.len();
        for &(name, source, _) in EMBEDDED {
            if !imports.contains(name) || modules.contains_key(name) {
                continue;
            }
            let filename = format!("core/{name}/{name}.rv");
            let mut dependencies = Libraries {
                synchronous: true,
                host_declarations: true,
                ..Default::default()
            };
            let mut inputs = vec![(Path::new(&filename), source)];
            if name == "tracing" {
                inputs.push((Path::new("core/json/json_string.rv"), include_str!("../core/json/json_string.rv")));
            }
            if name == "url" {
                inputs.push((Path::new("core/url/url_address.rv"), include_str!("../core/url/url_address.rv")));
            }
            if name == "stats" {
                inputs.push((Path::new("core/stats/stats_series.rv"), include_str!("../core/stats/stats_series.rv")));
            }
            if name == "error" {
                inputs.push((Path::new("core/runtime/error_context.rv"), include_str!("../core/runtime/error_context.rv")));
            }
            if matches!(name, "bytes" | "text") {
                inputs.push((Path::new("core/bytes/byte_search.rv"), include_str!("../core/bytes/byte_search.rv")));
            }
            if name == "text" {
                let source = Path::new("core/text/text_case.rv");
                inputs.push((source, include_str!("../core/text/text_case.rv")));
                inputs.push((Path::new("core/text/text_views.rv"), include_str!("../core/text/text_views.rv")));
                inputs.push((Path::new("core/text/text_segments.rv"), include_str!("../core/text/text_segments.rv")));
                inputs.push((Path::new("core/text/text_ranges.rv"), include_str!("../core/text/text_ranges.rv")));
                inputs.push((Path::new("core/text/text_storage.rv"), include_str!("../core/text/text_storage.rv")));
                inputs.push((Path::new("core/text/decimal_parse.rv"), include_str!("../core/text/decimal_parse.rv")));
                inputs.push((Path::new("core/text/decimal_shortest.rv"), include_str!("../core/text/decimal_shortest.rv")));
                inputs.push((Path::new("core/text/text_decimal.rv"), include_str!("../core/text/text_decimal.rv")));
                dependencies.assets = super::assets::Assets::bundled(
                    source,
                    "unicode_case.bin",
                    include_bytes!("../core/text/unicode_case.bin"),
                );
            }
            if name == "bytes" {
                inputs.push((Path::new("core/bytes/byte_runs.rv"), include_str!("../core/bytes/byte_runs.rv")));
                inputs.push((Path::new("core/bytes/byte_segments.rv"), include_str!("../core/bytes/byte_segments.rv")));
                inputs.push((Path::new("core/bytes/utf8_decode.rv"), include_str!("../core/bytes/utf8_decode.rv")));
            }
            if name == "tensor" {
                inputs.push((Path::new("core/tensor/tensor_quantized.rv"), include_str!("../core/tensor/tensor_quantized.rv")));
                inputs.push((Path::new("core/tensor/tensor_spatial.rv"), include_str!("../core/tensor/tensor_spatial.rv")));
                inputs.push((Path::new("core/tensor/tensor_views.rv"), include_str!("../core/tensor/tensor_views.rv")));
                inputs.push((Path::new("core/tensor/tensor_sparse.rv"), include_str!("../core/tensor/tensor_sparse.rv")));
                inputs.push((Path::new("core/tensor/tensor_attention.rv"), include_str!("../core/tensor/tensor_attention.rv")));
                inputs.push((Path::new("core/tensor/tensor_vectors.rv"), include_str!("../core/tensor/tensor_vectors.rv")));
            }
            if name == "autodiff" {
                inputs.push((Path::new("core/tensor/autodiff_ops.rv"), include_str!("../core/tensor/autodiff_ops.rv")));
                inputs.push((Path::new("core/tensor/autodiff_recurrent.rv"), include_str!("../core/tensor/autodiff_recurrent.rv")));
                inputs.push((Path::new("core/autodiff/autodiff_lora.rv"), include_str!("../core/autodiff/autodiff_lora.rv")));
            }
            if name == "transformer" {
                inputs.push((Path::new("core/transformer/transformer_lora.rv"), include_str!("../core/transformer/transformer_lora.rv")));
                inputs.push((Path::new("core/transformer/transformer_batch.rv"), include_str!("../core/transformer/transformer_batch.rv")));
            }
            if name == "disk" {
                inputs.push((Path::new("core/uefi/disk_tables.rv"), include_str!("../core/uefi/disk_tables.rv")));
            }
            if name == "fat" {
                inputs.push((Path::new("core/uefi/fat_tables.rv"), include_str!("../core/uefi/fat_tables.rv")));
            }
            if name == "uefi" {
                inputs.push((Path::new("core/uefi/uefi_serial.rv"), include_str!("../core/uefi/uefi_serial.rv")));
                inputs.push((Path::new("core/uefi/uefi_ata.rv"), include_str!("../core/uefi/uefi_ata.rv")));
                inputs.push((Path::new("core/uefi/uefi_virtio.rv"), include_str!("../core/uefi/uefi_virtio.rv")));
                inputs.push((Path::new("core/uefi/uefi_io.rv"), include_str!("../core/uefi/uefi_io.rv")));
                inputs.push((Path::new("core/uefi/uefi_timer.rv"), include_str!("../core/uefi/uefi_timer.rv")));
                inputs.push((Path::new("core/uefi/uefi_events.rv"), include_str!("../core/uefi/uefi_events.rv")));
                inputs.push((Path::new("core/uefi/uefi_fault.rv"), include_str!("../core/uefi/uefi_fault.rv")));
                inputs.push((Path::new("core/uefi/uefi_link.rv"), include_str!("../core/uefi/uefi_link.rv")));
            }
            if name == "modbus" {
                inputs.push((Path::new("core/modbus/modbus_gateway.rv"), include_str!("../core/modbus/modbus_gateway.rv")));
            }
            if name == "forms" {
                inputs.push((Path::new("core/forms/forms_review.rv"), include_str!("../core/forms/forms_review.rv")));
                inputs.push((Path::new("core/forms/forms_design.rv"), include_str!("../core/forms/forms_design.rv")));
                inputs.push((Path::new("core/forms/forms_pages.rv"), include_str!("../core/forms/forms_pages.rv")));
                inputs.push((Path::new("core/forms/forms_draft.rv"), include_str!("../core/forms/forms_draft.rv")));
            }
            if name == "datagrid" {
                inputs.push((Path::new("core/datagrid/datagrid_edits.rv"), include_str!("../core/datagrid/datagrid_edits.rv")));
            }
            if name == "webapp" {
                inputs.push((Path::new("core/webapp/webapp_service.rv"), include_str!("../core/webapp/webapp_service.rv")));
                inputs.push((Path::new("core/webapp/webapp_coding.rv"), include_str!("../core/webapp/webapp_coding.rv")));
                inputs.push((Path::new("core/webapp/webapp_json.rv"), include_str!("../core/webapp/webapp_json.rv")));
                inputs.push((Path::new("core/webapp/webapp_document.rv"), include_str!("../core/webapp/webapp_document.rv")));
                inputs.push((Path::new("core/webapp/webapp_room.rv"), include_str!("../core/webapp/webapp_room.rv")));
                inputs.push((Path::new("core/json/json_string.rv"), include_str!("../core/json/json_string.rv")));
            }
            if matches!(name, "safetensors" | "webapp") {
                inputs.push((Path::new("core/json/json_literal.rv"), include_str!("../core/json/json_literal.rv")));
            }
            if name == "ui" {
                inputs.push((Path::new("core/ui/ui_view.rv"), include_str!("../core/ui/ui_view.rv")));
                inputs.push((Path::new("core/ui/ui_overlay.rv"), include_str!("../core/ui/ui_overlay.rv")));
                inputs.push((Path::new("core/ui/ui_canvas.rv"), include_str!("../core/ui/ui_canvas.rv")));
                inputs.push((Path::new("core/ui/ui_input.rv"), include_str!("../core/ui/ui_input.rv")));
                inputs.push((Path::new("core/ui/ui_display.rv"), include_str!("../core/ui/ui_display.rv")));
            }
            if name == "initrd" {
                inputs.push((Path::new("core/initrd/cpio.rv"), include_str!("../core/initrd/cpio.rv")));
            }
            if name == "sensors" {
                inputs.push((Path::new("core/arduino/sensors_trace.rv"), include_str!("../core/arduino/sensors_trace.rv")));
            }
            if name == "physics" {
                inputs.push((Path::new("core/physics/physics_contacts.rv"), include_str!("../core/physics/physics_contacts.rv")));
                inputs.push((Path::new("core/physics/physics_solver.rv"), include_str!("../core/physics/physics_solver.rv")));
            }
            if name == "http_stream" {
                inputs.push((Path::new("core/time/civil_calendar.rv"), include_str!("../core/time/civil_calendar.rv")));
                inputs.push((Path::new("core/time/utc.rv"), include_str!("../core/time/utc.rv")));
                inputs.push((Path::new("core/http/http_date.rv"), include_str!("../core/http/http_date.rv")));
                inputs.push((Path::new("core/http/http_content.rv"), include_str!("../core/http/http_content.rv")));
                inputs.push((Path::new("core/http/http_response.rv"), include_str!("../core/http/http_response.rv")));
                inputs.push((Path::new("core/http/http_tus.rv"), include_str!("../core/http/http_tus.rv")));
            }
            if name == "encoding" {
                inputs.push((Path::new("core/bytes/utf8_decode.rv"), include_str!("../core/bytes/utf8_decode.rv")));
                inputs.push((Path::new("core/bytes/utf8_text.rv"), include_str!("../core/bytes/utf8_text.rv")));
                inputs.push((Path::new("core/bytes/encoding_sync.rv"), include_str!("../core/bytes/encoding_sync.rv")));
            }
            if name == "random" {
                inputs.push((Path::new("core/random/random_draw.rv"), include_str!("../core/random/random_draw.rv")));
                inputs.push((Path::new("core/random/seeded.rv"), include_str!("../core/random/seeded.rv")));
            }
            if name == "arduino" {
                dependencies.assets = super::assets::Assets::bundled(
                    Path::new("core/arduino/arduino.rv"),
                    "avr_settings.rv",
                    include_bytes!("../core/arduino/avr_settings.rv"),
                );
                inputs.push((Path::new("core/arduino/arduino_records.rv"), include_str!("../core/arduino/arduino_records.rv")));
                inputs.push((Path::new("core/arduino/arduino_blocks.rv"), include_str!("../core/arduino/arduino_blocks.rv")));
                inputs.push((Path::new("core/arduino/arduino_control.rv"), include_str!("../core/arduino/arduino_control.rv")));
                inputs.push((Path::new("core/arduino/arduino_avr.rv"), include_str!("../core/arduino/arduino_avr.rv")));
                inputs.push((Path::new("core/arduino/arduino_pins.rv"), include_str!("../core/arduino/arduino_pins.rv")));
            }
            if name == "source" {
                inputs.push((Path::new("compiler/scanner.rv"), include_str!("../compiler/scanner.rv")));
                inputs.push((Path::new("compiler/integers.rv"), include_str!("../compiler/integers.rv")));
                inputs.push((Path::new("compiler/escapes.rv"), include_str!("../compiler/escapes.rv")));
                inputs.push((Path::new("compiler/names.rv"), include_str!("../compiler/names.rv")));
            }
            if name == "music" {
                inputs.push((Path::new("core/music/notes.rv"), include_str!("../core/music/notes.rv")));
            }
            let mut items = compile_sources(&inputs, &mut dependencies)?;
            dependencies.assets.append(&mut items, true);
            if name == "text" {
                items.push_str(concat!("\n/*\n", include_str!("../core/unicode/LICENSE.unicode.txt"), "*/\n"));
            }
            remember(name, &dependencies.standard);
            modules.insert(name, items);
            imports.extend(dependencies.standard);
        }
        if before == imports.len() {
            return Ok(modules);
        }
    }
}

// Only the bootstrap reads and translates the SDK sources for each
// import. A staged driver includes an immutable snapshot from that exact
// build. Generate from source on every stage so the bootstrap comparison
// still exercises the full frontend and can catch a stale declaration.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn embedded_image() -> Result<String> {
    use std::fmt::Write as _;
    let mut imports = EMBEDDED.iter().map(|&(name, _, _)| name.to_owned()).collect();
    let mut graph = std::collections::BTreeMap::new();
    let mut bodies = compile_imports(&mut imports, |name, dependencies| {
        graph.insert(name, dependencies.clone());
    })?;
    let (lantern, libraries) = lantern_source()?;
    graph.insert("@lantern", libraries);
    bodies.insert("@lantern", lantern);
    for (key, needs_text) in [("@math", false), ("@math-text", true)] {
        graph.insert(key, HashSet::new());
        bodies.insert(key, translate_math(needs_text)?);
    }
    // Encode all three fields as string literals. Source text and even
    // quotes in generated output stay data until a program imports them.
    let mut table = String::from("&[\n");
    for (name, dependencies) in graph {
        let mut deps: Vec<_> = dependencies.into_iter().collect();
        deps.sort_unstable();
        writeln!(table, "({name:?}, &{deps:?}, {:?}),", bodies[name]).unwrap();
    }
    table.push_str("]\n");
    Ok(table)
}

#[cfg(rv_prebuilt)]
fn compiled(name: &str) -> Option<(&'static [&'static str], &'static str)> {
    static IMAGE: &[(&str, &[&str], &str)] = include!(env!("RUSTV_SDK_IMAGE_RS"));
    let index = IMAGE.binary_search_by(|entry| entry.0.cmp(name)).ok()?;
    let (_, dependencies, body) = IMAGE[index];
    Some((dependencies, body))
}

#[cfg(rv_prebuilt)]
fn prebuilt_imports(imports: &mut HashSet<String>) -> Result<HashMap<&'static str, &'static str>> {
    if imports.is_empty() { return Ok(HashMap::new()); }
    use super::scanner::{rv_embedded_imports, RvList};
    let roots = RvList::new(imports.drain().collect());
    imports.extend(rv_embedded_imports(roots, |name| {
        let dependencies = compiled(&name).map_or(&[][..], |(deps, _)| deps);
        RvList::new(dependencies.iter().map(|&dep| dep.to_owned()).collect())
    }).into_vec());
    let mut modules = HashMap::new();
    for &(name, _, _) in EMBEDDED {
        if imports.contains(name) {
            let (_, body) = compiled(name).ok_or_else(|| format!("missing embedded module {name}"))?;
            modules.insert(name, body);
        }
    }
    Ok(modules)
}

fn lantern_source() -> Result<(String, HashSet<String>)> {
    let mut core = Libraries {
        synchronous: true,
        ..Default::default()
    };
    let code = compile_sources(
        &[
            (Path::new("core/lantern/lantern_math.rv"), include_str!("../core/lantern/lantern_math.rv")),
            (Path::new("core/lantern/lantern_collision.rv"), include_str!("../core/lantern/lantern_collision.rv")),
            (Path::new("core/lantern/lantern_rect.rv"), include_str!("../core/lantern/lantern_rect.rv")),
            (Path::new("core/lantern/lantern_camera.rv"), include_str!("../core/lantern/lantern_camera.rv")),
            (Path::new("core/lantern/lantern_grid.rv"), include_str!("../core/lantern/lantern_grid.rv")),
            (Path::new("core/lantern/lantern_mesh.rv"), include_str!("../core/lantern/lantern_mesh.rv")),
            (Path::new("core/lantern/lantern_movement.rv"), include_str!("../core/lantern/lantern_movement.rv")),
            (Path::new("core/lantern/lantern_clock.rv"), include_str!("../core/lantern/lantern_clock.rv")),
            (Path::new("core/lantern/lantern_animation.rv"), include_str!("../core/lantern/lantern_animation.rv")),
            (Path::new("core/lantern/lantern_scene.rv"), include_str!("../core/lantern/lantern_scene.rv")),
            (Path::new("core/lantern/lantern_motion.rv"), include_str!("../core/lantern/lantern_motion.rv")),
            (Path::new("core/lantern/lantern_terrain.rv"), include_str!("../core/lantern/lantern_terrain.rv")),
            (Path::new("core/lantern/lantern_rhythm.rv"), include_str!("../core/lantern/lantern_rhythm.rv")),
            (Path::new("core/lantern/lantern_burst.rv"), include_str!("../core/lantern/lantern_burst.rv")),
            (Path::new("core/lantern/lantern_sparks.rv"), include_str!("../core/lantern/lantern_sparks.rv")),
        ],
        &mut core,
    )?;
    Ok((code, core.standard))
}

pub(super) fn module(items: &str, libraries: &Libraries, executable: bool) -> Result<String> {
    #[cfg(rv_scanner)]
    let mut code = super::scanner::rv_module_open(libraries.inline, libraries.has_host_functions);
    #[cfg(not(rv_scanner))]
    let mut code = {
        // RustV's explicit returns, expression precedence and decimal notation
        // survive lowering. Exempt only the generated module from style checks.
        let mut code = if libraries.inline { String::new() } else { String::from(
            "#[allow(unused, nonstandard_style)]\n\
             #[allow(clippy::style, clippy::complexity, clippy::excessive_precision)]\n\
             #[forbid(unsafe_code)]\npub mod rustv {\n",
        ) };
        if libraries.has_host_functions {
            code.push_str("use super::host;\n");
        }
        code
    };
    if let Runtime::Import(owner) = &libraries.sync_runtime {
        #[cfg(rv_scanner)]
        code.push_str(&super::scanner::rv_shared_imports(
            owner.clone(), libraries.lantern,
            super::scanner::RvList::new(libraries.standard.iter().cloned().collect()),
        )?);
        #[cfg(not(rv_scanner))]
        {
            // Import the runtime itself. A glob of the owner would also
            // introduce the owner's program functions and record types.
            if libraries.lantern || libraries.standard.contains("engine") || libraries.standard.contains("native") {
                return Err("a shared consumer does not support Lantern or native ABI imports".into());
            }
            code.push_str("use std::convert::{TryFrom as _, TryInto as _};\n");
            code.push_str(&format!("pub use {owner}::__rustv_prelude::*;\n"));
            code.push_str("mod rustv_modules {\n");
            // The host binding belongs to this module. All library imports
            // must exist in the owner even when used only in a signature.
            let mut imports: Vec<_> = libraries.standard.iter().collect();
            imports.sort_unstable();
            for name in imports {
                if name == "host" {
                    code.push_str("pub(super) use super::super::host;\n");
                } else {
                    code.push_str(&format!("pub(super) use {owner}::rustv_modules::{name};\n"));
                }
            }
            code.push_str("}\n");
        }
        code.push_str(items);
        code.push_str("\n}\n");
        return Ok(code);
    }
    let export = libraries.sync_runtime == Runtime::Export;
    #[cfg(rv_scanner)]
    code.push_str(support(export));
    #[cfg(not(rv_scanner))]
    code.push_str(&support(export));
    if export {
        code.push_str("\n#[doc(hidden)]\npub(crate) mod rustv_modules {\n");
    } else {
        code.push_str("\nmod rustv_modules {\n");
    }
    // No C layout is involved here. Keep the slice implementation and
    // lifetimes identical to the exported --slices adapters.
    if libraries.standard.contains("native") {
        code.push_str("pub mod native {\nuse std::convert::TryFrom as _;\n");
        code.push_str(include_str!("abi_slices.rs"));
        code.push_str(include_str!("abi_bytes.rs"));
        code.push_str(include_str!("abi_arrays.rs"));
        code.push_str(&native_algorithms(true, items)?);
        code.push_str("\n}\n");
    }
    let mut imports = libraries.standard.clone();
    let lantern = if libraries.lantern {
        #[cfg(rv_prebuilt)]
        let code = {
            let (deps, code) = compiled("@lantern").ok_or("missing embedded Lantern")?;
            imports.extend(deps.iter().map(|&dep| dep.to_owned()));
            code
        };
        #[cfg(not(rv_prebuilt))]
        let code = {
            let (code, deps) = lantern_source()?;
            imports.extend(deps);
            code
        };
        Some(code)
    } else { None };
    // Check the emitted program and its Lantern helpers after read
    // lowering. The transitive module walk can still add text.
    let direct = imports.contains("text");
    let math = imports.contains("math");
    if direct || math {
        let uses = |name: &str| items.contains(name)
            || lantern.as_ref().is_some_and(|source| source.contains(name));
        let references = || uses("rustv_modules::text::");
        let formats = || uses("rustv_modules::math::rv_fixed64");
        #[cfg(rv_scanner)]
        let needed = super::scanner::rv_needs_text(export, direct, math, references, formats);
        #[cfg(not(rv_scanner))]
        let needed = (direct && (export || references())) || (math && (export || formats()));
        if needed && !direct {
            imports.insert("text".to_owned());
        } else if !needed && direct {
            imports.remove("text");
        }
    }
    #[cfg(rv_prebuilt)]
    let mut embedded = prebuilt_imports(&mut imports)?;
    #[cfg(not(rv_prebuilt))]
    let mut embedded = compile_imports(&mut imports, |_, _| {})?;
    let text = imports.contains("text");
    let bytes = imports.contains("bytes");
    if text || bytes {
        code.push_str("use super::RvList;\n");
    }
    for &(name, _, types) in EMBEDDED {
        let Some(items) = embedded.remove(name) else { continue };
        let catalog;
        let types = match types {
            Some(adapter) => adapter,
            None => {
                catalog = catalog_aliases(name);
                &catalog
            }
        };
        #[cfg(rv_scanner)]
        {
            use super::scanner::{rv_ModulePart as Part, rv_embedded_module};
            rv_embedded_module(name.to_owned(), |part| match part {
                Part::v_Code(chunk) => code.push_str(&chunk),
                Part::v_Types => code.push_str(types),
                Part::v_Values => code.push_str(&synchronous_values(types)),
                Part::v_TextHost => code.push_str(text_module()),
                Part::v_BytesHost => code.push_str(bytes_module()),
                Part::v_Body => code.push_str(&items),
            });
        }
        #[cfg(not(rv_scanner))]
        {
            code.push_str(&format!(
                "pub mod {name} {{ use super::super::{{__rustv_prelude::*, rustv_modules}};\n"
            ));
            // Keep the inner docs of the host helpers inside their own module.
            if name == "error" {
                code.push_str("mod host {\nuse super::*;\ntype NativeCause = ();\n");
                code.push_str(types);
                code.push_str("\n}\npub use self::host::{here, trace, Error};\n");
                code.push_str("pub type Location = rv_Location;\n");
            } else if name == "stats" {
                code.push_str(types);
                code.push_str("pub type Line = rv_Line;\n");
            } else if name == "text" {
                code.push_str(&text_module());
                code.push_str(types);
                code.push_str("\nuse std::convert::{TryFrom as _, TryInto as _};\n");
            } else if name == "bytes" {
                code.push_str(&bytes_module());
            } else if matches!(name, "iter" | "seq") {
                code.push_str(&synchronous_values(types));
            } else {
                code.push_str(types);
            }
            code.push_str(&items);
            code.push_str("\n}\n");
        }
    }
    if imports.contains("math") {
        code.push_str("pub mod math {\n");
        code.push_str(&synchronous_values(include_str!("values/bounds_host.rs")));
        code.push_str(&math_algorithms(text)?);
        code.push_str("\nuse std::convert::TryFrom as _;\n");
        code.push_str("\n}\n");
    }
    #[cfg(rv_scanner)]
    {
        use super::scanner::{rv_ModuleTail as Tail, rv_module_tail};
        rv_module_tail(
            libraries.standard.contains("host"), libraries.standard.contains("native"),
            libraries.standard.contains("engine"), lantern.is_some(), executable, libraries.inline,
            |part| match part {
                Tail::v_Code(chunk) => code.push_str(&chunk),
                Tail::v_Lantern => code.push_str(lantern.as_deref().expect("selected Lantern module")),
                Tail::v_Engine => {
                    code.push_str(include_str!("lantern/engine.rs"));
                    code.push_str(include_str!("lantern/canvas.rs"));
                }
                Tail::v_Items => code.push_str(items),
                Tail::v_ExitStatus => code.push_str(include_str!("exit_status.rs")),
            },
        );
    }
    #[cfg(not(rv_scanner))]
    {
        if libraries.standard.contains("host") {
            code.push_str("pub(super) use super::super::host;\n");
        }
        if libraries.standard.contains("engine") {
            code.push_str("pub use super::engine;\n");
        }
        code.push_str("}\n");
        if libraries.standard.contains("native") {
            code.push_str("pub use self::rustv_modules::native;\n");
        }
        if let Some(math) = lantern {
            code.push_str("pub mod lantern { use super::{__rustv_prelude::*, rustv_modules};\n");
            code.push_str(&math);
            code.push_str("\n}\n");
        }
        if libraries.standard.contains("engine") {
            code.push_str("pub mod engine {\n");
            // The standalone seed predates the native-profile importer. The
            // SDK build checks both embedded projections against the RustV source.
            code.push_str(include_str!("lantern/engine.rs"));
            code.push_str(include_str!("lantern/canvas.rs"));
            code.push_str("\n}\n");
        }
        code.push_str(items);
        if executable {
            code.push_str(include_str!("exit_status.rs"));
            code.push_str("pub fn entry() -> std::process::ExitCode { rv_main().exit_status() }\n");
        }
        if !libraries.inline { code.push_str("\n}\n"); }
    }
    Ok(code)
}

/// Application-owned Rust participates only when the caller explicitly
/// selects a host source file. The ordinary source importer stays separate.
pub(super) fn application(host: &Path, module: &str) -> Result<String> {
    let path = host
        .canonicalize()
        .map_err(|e| format!("{}: {e}", host.display()))?;
    let path = path.to_str().ok_or("host source path must be UTF-8")?;
    Ok(format!(
        "include!({path:?});\n{module}\nfn main() -> std::process::ExitCode {{ rustv::entry() }}\n"
    ))
}

fn library(backend: &mut Command, name: &str, file: &Path) -> Result<()> {
    if !file.is_file() {
        return Err(format!("missing native host library {}", file.display()));
    }
    let mut argument = std::ffi::OsString::from(format!("{name}="));
    argument.push(file);
    backend.arg("--extern").arg(argument);
    Ok(())
}

pub(super) fn link(backend: &mut Command, sdk: &Path, tests: bool) -> Result<()> {
    let visual = super::lantern_target(sdk, "lantern-engine");
    let engine = visual.join("liblantern_engine.rlib");
    if !engine.is_file() {
        return Err("a native game host requires the Lantern SDK. Check rustv1 --lantern and rustv1 --sdl".into());
    }
    let revision = fs::read_to_string(visual.join("REVISION"))
        .map_err(|e| format!("missing LanternEngine revision: {e}"))?;
    let revision = revision.trim();
    if revision.len() != 40 || !revision.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("invalid LanternEngine revision".into());
    }
    backend
        .arg("--cfg")
        .arg(format!("rustv_lantern_revision={revision:?}"))
        .env("RUSTV_LANTERN_REVISION", revision);
    if tests {
        backend.arg("--test");
    }
    backend.args(["--cfg", "rustv_host"]).arg("-L").arg(&visual);
    library(backend, "lantern_engine", &engine)?;
    // Textures and frame captures use the engine's embedded RustV codecs.
    let name = "sdl3_sys";
    let mut file = None;
    for entry in fs::read_dir(&visual).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry.file_name().to_str().is_some_and(|n| valid_library(n, name))
            && file.replace(entry.path()).is_some()
        {
            return Err(format!("ambiguous LanternEngine library {name}"));
        }
    }
    library(backend, name, &file.ok_or_else(|| format!("missing LanternEngine library {name}"))?)?;
    // The portable game component contains SDL and Lantern. The full SDK
    // also exposes its RustV HTTP client and the host serialization libraries.
    if cfg!(portable_sdk) {
        return Ok(());
    }
    backend.arg("-L").arg(sdk).arg("-L").arg(sdk.join("stdlib-deps"));
    library(backend, "rustv_std", &sdk.join("librustv_std.rlib"))?;
    library(backend, "rustv_modules", &sdk.join("librustv_modules.rlib"))?;
    // Command games link the RustV modules directly. There are no extra
    // host packages or external serialization libraries in this profile.
    if sdk.join("standalone.modules").is_file() {
        return Ok(());
    }
    let libraries = fs::read_to_string(sdk.join("packages/host-libraries.txt"))
        .map_err(|e| format!("missing native host library manifest: {e}"))?;
    for (name, file) in host_libraries(&libraries)? {
        library(backend, &name, &sdk.join("stdlib-deps").join(file))?;
    }
    Ok(())
}

#[cfg(rv_scanner)]
fn host_libraries(libraries: &str) -> Result<Vec<(String, String)>> {
    super::scanner::rv_host_libraries(libraries.to_owned()).map(|rows| rows.into_vec())
}

// Independent seed for compiler/targets.rv. Only a marked direct kit may
// omit both host serialization libraries.
#[cfg(not(rv_scanner))]
fn host_libraries(libraries: &str) -> Result<Vec<(String, String)>> {
    let mut rows = libraries.lines().peekable();
    let mut required = if rows.next_if_eq(&"records direct").is_some() {
        std::collections::BTreeSet::from(["url"])
    } else {
        std::collections::BTreeSet::from(["serde", "serde_json", "url"])
    };
    let mut files = Vec::new();
    for row in rows {
        let (name, file) = row.split_once(' ').ok_or("invalid native host library manifest")?;
        if !required.remove(name) || !valid_library(file, name) {
            return Err(format!("invalid native host library {name}"));
        }
        files.push((name.to_owned(), file.to_owned()));
    }
    if !required.is_empty() {
        return Err("incomplete native host library manifest".into());
    }
    Ok(files)
}

#[cfg(rv_scanner)]
fn valid_library(file: &str, name: &str) -> bool {
    super::scanner::rv_native_artifact(file.to_owned(), name.to_owned())
}

#[cfg(not(rv_scanner))]
fn valid_library(file: &str, name: &str) -> bool {
    file.strip_prefix(&format!("lib{name}-"))
        .and_then(|n| n.strip_suffix(".rlib"))
        .is_some_and(|hash| !hash.is_empty() && hash.bytes().all(|b| b.is_ascii_hexdigit()))
}

#[cfg(test)]
mod host_tests {
    use super::*;

    #[test]
    fn record_profiles_are_explicit_and_complete() {
        let url = "url liburl-123.a.rlib";
        assert!(host_libraries(&format!("records direct\n{url}\n")).is_err());
        let url = "url liburl-ABC07.rlib";
        let serde = "serde libserde-a.rlib\nserde_json libserde_json-0.rlib";
        let direct = format!("records direct\r\n{url}\r\n");
        assert_eq!(host_libraries(&direct).unwrap(), [("url".into(), "liburl-ABC07.rlib".into())]);
        assert_eq!(host_libraries(&format!("{url}\n{serde}")).unwrap().len(), 3);
        assert!(host_libraries(url).is_err());
        assert!(host_libraries(&format!("{direct}{serde}")).is_err());
        assert!(host_libraries(&format!("{direct}{url}")).is_err());
        assert!(host_libraries(&format!("{serde}\nurl ../liburl-0.rlib")).is_err());
    }
}
