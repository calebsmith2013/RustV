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

// This path is inserted into two Rust use statements. Accept only
// crate-relative identifiers. The host compiler resolves the modules.
pub(super) fn runtime_path(path: &str) -> Result<String> {
    fn identifier(part: &str) -> bool {
        !matches!(part, "_" | "crate" | "self" | "super" | "Self")
            && part.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    }
    if path.strip_prefix("crate::").is_some_and(|rest| rest.split("::").all(identifier)) {
        return Ok(path.to_owned());
    }
    Err("--use-runtime requires a crate path such as crate::model::rustv".into())
}

// Specialize only the compiler's own value helpers. Application expressions
// and calls use the normal parser, which emits direct calls in this mode.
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
        "rustv_value_types!(list, map);\n",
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
fn text_module() -> String {
    let segments = include_str!("../stdlib/modules/text_segments.rs")
        .replace("use rustv_std::", "use super::super::super::");
    let storage = include_str!("../stdlib/modules/text_storage.rs")
        .replace("use rustv_std::", "use super::super::super::");
    let decimal = include_str!("../stdlib/modules/decimal.rs");
    include_str!("../stdlib/modules/text.rs")
        .replace("\r\n", "\n")
        .replace("use rustv_std::", "use super::super::")
        .replace(
            "#[path = \"text_segments.rs\"]\nmod segments;",
            &format!("mod segments {{\n{segments}\n}}"),
        )
        .replace(
            "#[path = \"text_storage.rs\"]\nmod storage;",
            &format!("mod storage {{\n{storage}\n}}"),
        )
        .replace(
            "#[path = \"decimal.rs\"]\nmod decimal;",
            &format!("mod decimal {{\n{decimal}\n}}"),
        )
        .replace("pub async fn ", "pub fn ")
}

// Share the SDK byte operations, including lazy iterators. Standalone
// callers have no package dependencies or relative source files.
fn bytes_module() -> String {
    let mut module = include_str!("../stdlib/modules/bytes.rs")
        .replace("\r\n", "\n")
        .replace("rustv_std::", "super::super::")
        .replace("memchr::memmem::", "search::");
    for (name, source) in [
        ("runs", include_str!("../stdlib/modules/byte_runs.rs")),
        ("segments", include_str!("../stdlib/modules/byte_segments.rs")),
    ] {
        let nested = source.replace("rustv_std::", "super::super::super::");
        module = module.replace(
            &format!("#[path = \"byte_{name}.rs\"]\nmod {name};"),
            &format!("mod {name} {{\n{nested}\nuse std::convert::TryFrom as _;\n}}"),
        );
    }
    let search = include_str!("byte_search.rs");
    format!("mod search {{\n{search}\n}}\nuse std::convert::TryFrom as _;\n{module}")
        .replace("pub async fn ", "pub fn ")
        .replace(".await", "")
}

fn synchronous_values(source: &str) -> String {
    source.replace("use rustv_std::", "use super::super::")
        .replace("async fn ", "fn ")
        .replace("impl AsyncFn(", "impl Fn(")
        .replace(".await", "")
}

// Declare each embedded RustV module once, alongside its host type aliases.
// The frontend can test import names without retaining the source strings.
macro_rules! embedded_modules {
    ($($name:literal => $types:expr),* $(,)?) => {
        pub(super) fn supports(name: &str) -> bool {
            matches!(name, "bytes" | "error" | "math" | "random" | "seq" | "text" $(| $name)*)
        }

        const EMBEDDED: &[(&str, &str, &str)] = &[
            $(($name, include_str!(concat!("../core/", $name, ".rv")), $types)),*
        ];
    };
}

embedded_modules! {
    "algorithms" => "",
    "editing" => include_str!("../stdlib/modules/editing_types.rs"),
    "geo" => include_str!("../stdlib/modules/geo_types.rs"),
    "graph" => include_str!("../stdlib/modules/graph_types.rs"),
    "grid" => include_str!("../stdlib/modules/grid_types.rs"),
    "binary" => include_str!("../stdlib/modules/binary_types.rs"),
    "collections" => include_str!("../stdlib/modules/collections_types.rs"),
    "history" => include_str!("../stdlib/modules/history_types.rs"),
    "iter" => include_str!("../stdlib/modules/iter_types.rs"),
    "matrix" => include_str!("../stdlib/modules/matrix_types.rs"),
    "music" => include_str!("../stdlib/modules/music_types.rs"),
    "numeric" => include_str!("../stdlib/modules/numeric_types.rs"),
    "option" => include_str!("../stdlib/modules/option_values.rs"),
    "pcm" => include_str!("../stdlib/modules/pcm_types.rs"),
    "ranges" => include_str!("../stdlib/modules/ranges_types.rs"),
    "resample" => include_str!("../stdlib/modules/resample_types.rs"),
    "result" => include_str!("../stdlib/modules/result_values.rs"),
    "stats" => include_str!("../stdlib/modules/stats_series.rs"),
    "tween" => "",
}

// A RustV library can import other libraries. Follow their declarations
// until no import is new. Compile each module once, including self-imports
// for host functions. Emit by registry order, never by hash iteration.
fn compile_imports(imports: &mut HashSet<String>) -> Result<HashMap<&'static str, String>> {
    let mut modules = HashMap::new();
    loop {
        let before = imports.len();
        for &(name, source, _) in EMBEDDED {
            if !imports.contains(name) || modules.contains_key(name) {
                continue;
            }
            let filename = format!("core/{name}.rv");
            let mut dependencies = Libraries {
                synchronous: true,
                host_declarations: true,
                ..Default::default()
            };
            let mut inputs = vec![(Path::new(&filename), source)];
            if name == "music" {
                inputs.push((Path::new("core/notes.rv"), include_str!("../core/notes.rv")));
            }
            let items = compile_sources(&inputs, &mut dependencies)?;
            modules.insert(name, items);
            imports.extend(dependencies.standard);
        }
        if before == imports.len() {
            return Ok(modules);
        }
    }
}

pub(super) fn module(items: &str, libraries: &Libraries, executable: bool) -> Result<String> {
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
    if let Runtime::Import(owner) = &libraries.sync_runtime {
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
        code.push_str(items);
        code.push_str("\n}\n");
        return Ok(code);
    }
    let export = libraries.sync_runtime == Runtime::Export;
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
        code.push_str("\n}\n");
    }
    let mut imports = libraries.standard.clone();
    let lantern = if libraries.lantern {
        let mut core = Libraries {
            synchronous: true,
            ..Default::default()
        };
        let code = compile_sources(
            &[
                (Path::new("core/lantern_math.rv"), include_str!("../core/lantern_math.rv")),
                (Path::new("core/lantern_collision.rv"), include_str!("../core/lantern_collision.rv")),
                (Path::new("core/lantern_rect.rv"), include_str!("../core/lantern_rect.rv")),
                (Path::new("core/lantern_camera.rv"), include_str!("../core/lantern_camera.rv")),
                (Path::new("core/lantern_grid.rv"), include_str!("../core/lantern_grid.rv")),
                (Path::new("core/lantern_mesh.rv"), include_str!("../core/lantern_mesh.rv")),
                (Path::new("core/lantern_movement.rv"), include_str!("../core/lantern_movement.rv")),
                (Path::new("core/lantern_clock.rv"), include_str!("../core/lantern_clock.rv")),
                (Path::new("core/lantern_animation.rv"), include_str!("../core/lantern_animation.rv")),
                (Path::new("core/lantern_scene.rv"), include_str!("../core/lantern_scene.rv")),
                (Path::new("core/lantern_motion.rv"), include_str!("../core/lantern_motion.rv")),
                (Path::new("core/lantern_terrain.rv"), include_str!("../core/lantern_terrain.rv")),
                (Path::new("core/lantern_rhythm.rv"), include_str!("../core/lantern_rhythm.rv")),
                (Path::new("core/lantern_burst.rv"), include_str!("../core/lantern_burst.rv")),
                (Path::new("core/lantern_sparks.rv"), include_str!("../core/lantern_sparks.rv")),
            ],
            &mut core,
        )?;
        imports.extend(core.standard);
        Some(code)
    } else { None };
    let mut embedded = compile_imports(&mut imports)?;
    for (name, source) in [
        ("error", include_str!("../stdlib/modules/error.rs")),
        ("random", include_str!("../stdlib/modules/seeded.rs")),
        ("seq", include_str!("../stdlib/modules/seq.rs")),
    ] {
        if !imports.contains(name) { continue; }
        code.push_str(&format!("pub mod {name} {{\n"));
        code.push_str(&synchronous_values(source));
        // Keep the SDK file's inner documentation at the top of the module.
        if name == "seq" {
            code.push_str("\nuse std::convert::TryFrom as _;\n");
        }
        code.push_str("\n}\n");
    }
    let text = imports.contains("text");
    let bytes = imports.contains("bytes");
    if text || bytes {
        code.push_str("use super::RvList;\n");
    }
    if bytes {
        code.push_str("pub mod bytes {\n");
        code.push_str(&bytes_module());
        code.push_str("\n}\n");
    }
    if text {
        code.push_str("pub mod text {\n");
        code.push_str(&text_module());
        code.push_str("\nuse std::convert::{TryFrom as _, TryInto as _};\n");
        code.push_str("\n}\n");
    }
    for &(name, _, types) in EMBEDDED {
        let Some(items) = embedded.remove(name) else { continue };
        code.push_str(&format!(
            "pub mod {name} {{ use super::super::{{__rustv_prelude::*, rustv_modules}};\n"
        ));
        // Keep the inner docs of the host helpers inside their own module.
        if matches!(name, "option" | "result" | "stats") {
            code.push_str("mod host {\n");
            code.push_str(&synchronous_values(types).replace("use super::super::RvList;", "use super::RvList;"));
            code.push_str("\n}\npub use self::host::*;\n");
            if name == "stats" {
                code.push_str("pub type Line = rv_Line;\n");
            }
        } else if name == "iter" {
            code.push_str(&synchronous_values(types));
        } else {
            code.push_str(types);
        }
        code.push_str(&items);
        code.push_str("\n}\n");
    }
    if imports.contains("math") {
        code.push_str("pub mod math {\n");
        code.push_str(&synchronous_values(include_str!("../stdlib/modules/math.rs")));
        code.push_str("\nuse std::convert::TryFrom as _;\n");
        code.push_str("\n}\n");
    }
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
        code.push_str(include_str!("../native/engine.rs"));
        code.push_str(include_str!("../native/canvas.rs"));
        code.push_str("\n}\n");
    }
    code.push_str(items);
    if executable {
        code.push_str(include_str!("exit_status.rs"));
        code.push_str("pub fn entry() -> std::process::ExitCode { rv_main().exit_status() }\n");
    }
    if !libraries.inline { code.push_str("\n}\n"); }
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
    let visual = sdk.join("lantern-engine");
    let engine = visual.join("liblantern_engine.rlib");
    if !engine.is_file() {
        return Err("--lantern-host requires a private LanternEngine SDK".into());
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
    let libraries = fs::read_to_string(sdk.join("packages/host-libraries.txt"))
        .map_err(|e| format!("missing native host library manifest: {e}"))?;
    let mut required = std::collections::BTreeSet::from(["serde", "serde_json", "reqwest"]);
    for line in libraries.lines() {
        let (name, file) = line
            .split_once(' ')
            .ok_or("invalid native host library manifest")?;
        if !required.remove(name) || !valid_library(file, name) {
            return Err(format!("invalid native host library {name}"));
        }
        library(backend, name, &sdk.join("stdlib-deps").join(file))?;
    }
    if !required.is_empty() {
        return Err("incomplete native host library manifest".into());
    }
    let mut png = None;
    for entry in fs::read_dir(&visual).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        if entry
            .file_name()
            .to_str()
            .is_some_and(|n| valid_library(n, "png"))
            && png.replace(entry.path()).is_some()
        {
            return Err("ambiguous LanternEngine PNG library".into());
        }
    }
    library(
        backend,
        "png",
        &png.ok_or("missing LanternEngine PNG library")?,
    )
}

fn valid_library(file: &str, name: &str) -> bool {
    file.strip_prefix(&format!("lib{name}-"))
        .and_then(|n| n.strip_suffix(".rlib"))
        .is_some_and(|hash| !hash.is_empty() && hash.bytes().all(|b| b.is_ascii_hexdigit()))
}
