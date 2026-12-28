#![forbid(unsafe_code)]
mod abi;
mod assets;
mod constants;
#[cfg_attr(target_arch = "wasm32", allow(dead_code, unused_imports))]
mod capabilities;
mod lengths;
mod record_rules;
mod declarations;
mod literals;
mod modules;
mod package_scope;
mod interpolation;
#[cfg(not(rv_scanner))]
include!("json.rs");
#[cfg(rv_scanner)]
#[path = "json_document.rs"]
mod json;
mod diagnostics;
mod source_diagnostics;
#[cfg(not(target_arch = "wasm32"))]
mod launch;
#[cfg(not(target_arch = "wasm32"))]
mod check_options;
#[cfg(not(target_arch = "wasm32"))]
mod game_host;
#[cfg(not(target_arch = "wasm32"))]
mod workspace;
#[cfg(not(target_arch = "wasm32"))]
mod frontend;
#[cfg(not(target_arch = "wasm32"))]
mod type_report;
#[cfg(not(target_arch = "wasm32"))]
mod incremental;
#[cfg(not(target_arch = "wasm32"))]
mod lockfile;
#[cfg(not(target_arch = "wasm32"))]
mod library;
#[cfg(not(target_arch = "wasm32"))]
mod api;
#[cfg(not(target_arch = "wasm32"))]
mod bundle;
#[cfg(not(target_arch = "wasm32"))]
mod console;
#[cfg(not(target_arch = "wasm32"))]
mod project_tools;
#[cfg(not(target_arch = "wasm32"))]
mod format;
#[cfg(not(target_arch = "wasm32"))]
mod lsp;
#[cfg(not(target_arch = "wasm32"))]
mod testing;
#[cfg(not(target_arch = "wasm32"))]
mod test_time;
#[cfg(not(target_arch = "wasm32"))]
mod benchmark;
#[cfg(not(target_arch = "wasm32"))]
mod test_coverage;
#[cfg(not(target_arch = "wasm32"))]
mod sdk;
#[cfg(not(target_arch = "wasm32"))]
mod update;
#[cfg(not(target_arch = "wasm32"))]
mod watch;
#[cfg(not(target_arch = "wasm32"))]
mod play;
#[cfg(not(target_arch = "wasm32"))]
mod web;
mod parser;
mod ir;
mod integers;
mod clauses;
mod generics;
mod locals;
mod source_sites;
mod calls;
mod signatures;
mod symbols;
mod methods;
mod constraints;
mod supertraits;
mod obligations;
#[cfg(not(rv_scanner))]
mod coverage;
mod inference;
mod flow;
mod semantic_types;
pub(crate) mod spelling;
mod emit_options;
mod synchronous;
#[cfg(any(portable_sdk, bundled_driver, all(rv_prebuilt, not(target_arch = "wasm32"))))]
mod sdk_digest;
#[cfg(portable_sdk)]
mod components;
#[cfg(portable_sdk)]
mod targets;
#[cfg(portable_sdk)]
mod rust_host;
#[cfg(portable_sdk)]
mod portable_reuse;
#[cfg(portable_sdk)]
mod platform_runtime;
#[cfg(bundled_driver)]
mod build_reuse;
use self::parser::Parser;
use std::env;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum StandardLibrary {
    Modules,
    Audio,
    Parquet,
}

// Keep the public module set and its precompiled library in one registry.
const STANDARD_MODULES: &[(&str, StandardLibrary)] = &[
    ("algorithms", StandardLibrary::Modules),
    ("archive", StandardLibrary::Modules),
    ("arduino", StandardLibrary::Modules),
    ("atlas", StandardLibrary::Modules),
    ("audio", StandardLibrary::Audio),
    ("autodiff", StandardLibrary::Modules),
    ("binary", StandardLibrary::Modules),
    ("buffer", StandardLibrary::Modules),
    ("bytes", StandardLibrary::Modules),
    ("cli", StandardLibrary::Modules),
    ("collections", StandardLibrary::Modules),
    ("color", StandardLibrary::Modules),
    ("compression", StandardLibrary::Modules),
    ("crypto", StandardLibrary::Modules),
    ("csv", StandardLibrary::Modules),
    ("datagrid", StandardLibrary::Modules),
    ("db", StandardLibrary::Modules),
    ("decimal", StandardLibrary::Modules),
    ("desktop", StandardLibrary::Modules),
    ("devices", StandardLibrary::Modules),
    ("disk", StandardLibrary::Modules),
    ("docopt", StandardLibrary::Modules),
    ("document", StandardLibrary::Modules),
    ("dotenv", StandardLibrary::Modules),
    ("dsp", StandardLibrary::Modules),
    ("editing", StandardLibrary::Modules),
    ("elf", StandardLibrary::Modules),
    ("encoding", StandardLibrary::Modules),
    ("env", StandardLibrary::Modules),
    ("error", StandardLibrary::Modules),
    ("fat", StandardLibrary::Modules),
    ("firmware", StandardLibrary::Modules),
    ("forms", StandardLibrary::Modules),
    ("fs", StandardLibrary::Modules),
    ("geo", StandardLibrary::Modules),
    ("git", StandardLibrary::Modules),
    ("glob", StandardLibrary::Modules),
    ("graph", StandardLibrary::Modules),
    ("grid", StandardLibrary::Modules),
    ("hash", StandardLibrary::Modules),
    ("history", StandardLibrary::Modules),
    ("html", StandardLibrary::Modules),
    ("http", StandardLibrary::Modules),
    ("http_stream", StandardLibrary::Modules),
    ("ids", StandardLibrary::Modules),
    ("initrd", StandardLibrary::Modules),
    ("io", StandardLibrary::Modules),
    ("iter", StandardLibrary::Modules),
    ("json", StandardLibrary::Modules),
    ("layout", StandardLibrary::Modules),
    ("lfs", StandardLibrary::Modules),
    ("log", StandardLibrary::Modules),
    ("math", StandardLibrary::Modules),
    ("matrix", StandardLibrary::Modules),
    ("modbus", StandardLibrary::Modules),
    ("mqtt", StandardLibrary::Modules),
    ("mssql", StandardLibrary::Modules),
    ("multipart", StandardLibrary::Modules),
    ("music", StandardLibrary::Modules),
    ("mysql", StandardLibrary::Modules),
    ("navigation", StandardLibrary::Modules),
    ("net", StandardLibrary::Modules),
    ("neural", StandardLibrary::Modules),
    ("numeric", StandardLibrary::Modules),
    ("option", StandardLibrary::Modules),
    ("packed", StandardLibrary::Modules),
    ("parallel", StandardLibrary::Modules),
    ("parquet", StandardLibrary::Parquet),
    ("pcm", StandardLibrary::Modules),
    ("pe", StandardLibrary::Modules),
    ("physics", StandardLibrary::Modules),
    ("plot", StandardLibrary::Modules),
    ("postgres", StandardLibrary::Modules),
    ("process", StandardLibrary::Modules),
    ("qr", StandardLibrary::Modules),
    ("random", StandardLibrary::Modules),
    ("ranges", StandardLibrary::Modules),
    ("raster", StandardLibrary::Modules),
    ("regex", StandardLibrary::Modules),
    ("resample", StandardLibrary::Modules),
    ("result", StandardLibrary::Modules),
    ("safetensors", StandardLibrary::Modules),
    ("sdl", StandardLibrary::Modules),
    ("sensors", StandardLibrary::Modules),
    ("seq", StandardLibrary::Modules),
    ("service", StandardLibrary::Modules),
    ("source", StandardLibrary::Modules),
    ("sse", StandardLibrary::Modules),
    ("stats", StandardLibrary::Modules),
    ("storage", StandardLibrary::Modules),
    ("streams", StandardLibrary::Modules),
    ("strokes", StandardLibrary::Modules),
    ("syntax", StandardLibrary::Modules),
    ("system", StandardLibrary::Modules),
    ("task", StandardLibrary::Modules),
    ("tensor", StandardLibrary::Modules),
    ("terminal", StandardLibrary::Modules),
    ("test", StandardLibrary::Modules),
    ("text", StandardLibrary::Modules),
    ("time", StandardLibrary::Modules),
    ("tokenizer", StandardLibrary::Modules),
    ("toml", StandardLibrary::Modules),
    ("tracing", StandardLibrary::Modules),
    ("transformer", StandardLibrary::Modules),
    ("tween", StandardLibrary::Modules),
    ("uefi", StandardLibrary::Modules),
    ("ui", StandardLibrary::Modules),
    ("unicode", StandardLibrary::Modules),
    ("url", StandardLibrary::Modules),
    ("uuid", StandardLibrary::Modules),
    ("vault", StandardLibrary::Modules),
    ("vision", StandardLibrary::Modules),
    ("wav", StandardLibrary::Modules),
    ("webapp", StandardLibrary::Modules),
    ("wire", StandardLibrary::Modules),
    ("xml", StandardLibrary::Modules),
];

fn standard_library(name: &str) -> Option<StandardLibrary> {
    STANDARD_MODULES
        .iter()
        .find_map(|(module, library)| (*module == name).then_some(*library))
}

fn is_standard_module(name: &str) -> bool {
    standard_library(name).is_some()
}

#[cfg(not(rv_scanner))]
fn lex(source: &str, starts: &mut Vec<usize>) -> Result<Vec<String>> {
    let mut chars = source.char_indices().peekable();
    let mut out = Vec::new();
    while let Some((start, c)) = chars.next() {
        if c.is_whitespace() {
            continue;
        }
        if c == '/' && chars.next_if(|&(_, ch)| ch == '/').is_some() {
            for (_, ch) in chars.by_ref() {
                if ch == '\n' {
                    break;
                }
            }
            continue;
        }
        starts.push(start);
        let mut token = String::from(c);
        if c == '"' {
            token = literals::quoted(&mut chars.by_ref().map(|(_, ch)| ch))?;
        } else if c.is_ascii_digit() && out.last().is_some_and(|word: &String| word == ".") {
            // A projection ends before the next dot, even in a chain like value.0.1.
            while let Some((_, ch)) = chars.next_if(|(_, ch)| ch.is_ascii_digit() || *ch == '_') {
                token.push(ch);
            }
        } else if c == '0' && chars.peek().is_some_and(|(_, ch)| matches!(ch, 'b' | 'o' | 'x')) {
            while let Some((_, ch)) = chars.next_if(|(_, ch)| ch.is_ascii_alphanumeric() || *ch == '_') {
                token.push(ch);
            }
        } else if c.is_ascii_digit() {
            while let Some((_, ch)) = chars.next_if(|(_, ch)| ch.is_ascii_digit() || *ch == '_') {
                token.push(ch);
            }
            let tail = &source[start + token.len()..];
            if let Some(suffix) = ["i64", "u32", "i32", "u16", "i16", "u8", "i8"].iter().find(|s| tail.starts_with(**s)) {
                token.push_str(suffix);
                for _ in 0..suffix.len() { chars.next(); }
            } else {
                if !source[start + token.len()..].starts_with("..")
                    && chars.next_if(|&(_, ch)| ch == '.').is_some()
                {
                    token.push('.');
                    if !chars.peek().is_some_and(|(_, ch)| ch.is_ascii_digit()) {
                        return Err("missing fractional digits".into());
                    }
                    while let Some((_, ch)) = chars.next_if(|(_, ch)| ch.is_ascii_digit() || *ch == '_') {
                        token.push(ch);
                    }
                }
                if let Some((_, e)) = chars.next_if(|&(_, ch)| matches!(ch, 'e' | 'E')) {
                    token.push(e);
                    if let Some((_, sign)) = chars.next_if(|&(_, ch)| matches!(ch, '+' | '-')) {
                        token.push(sign);
                    }
                    while let Some((_, ch)) = chars.next_if(|(_, ch)| ch.is_ascii_digit() || *ch == '_') {
                        token.push(ch);
                    }
                }
                let rest = &source[start + token.len()..];
                if rest.starts_with("f32") || rest.starts_with("f64") {
                    token.push_str(&rest[..3]);
                    for _ in 0..3 { chars.next(); }
                }
                if literals::is_float(&token) {
                    token = literals::float(&token)?;
                }
            }
        } else if c.is_ascii_alphabetic() || c == '_' {
            while let Some((_, ch)) =
                chars.next_if(|(_, ch)| ch.is_ascii_alphanumeric() || *ch == '_')
            {
                token.push(ch);
            }
        } else if !"()[]{},;:.=+-*/%<>!&|^~?".contains(c) {
            return Err(format!("unexpected character {c:?}"));
        }
        if c == '.' && chars.next_if(|&(_, ch)| ch == '.').is_some() {
            token.push('.');
            if chars.next_if(|&(_, ch)| ch == '=').is_some() {
                token.push('=');
            }
        } else if matches!(c, '&' | '|') && chars.next_if(|&(_, ch)| ch == c).is_some() {
            token.push(c);
        } else if matches!(c, '=' | '<' | '!' | '+' | '-' | '*' | '/' | '%')
            && chars.next_if(|&(_, ch)| ch == '=').is_some()
        {
            token.push('=');
        }
        out.push(token);
    }
    Ok(out)
}

fn check_output(input: &Path, output: &Path) -> Result<()> {
    // Refuse existing aliases of the input, including hard links.
    if output.exists() {
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            let a = input.metadata().map_err(|e| e.to_string())?;
            let b = output.metadata().map_err(|e| e.to_string())?;
            if (a.dev(), a.ino()) == (b.dev(), b.ino()) {
                return Err("output aliases source".into());
            }
        }
        if input.canonicalize().ok() == output.canonicalize().ok() {
            return Err("output aliases source".into());
        }
    }
    Ok(())
}

struct TestHarness {
    code: String,
    ownership: package_scope::Packages,
    #[cfg(not(target_arch = "wasm32"))]
    coverage: Option<test_coverage::Coverage>,
}

#[derive(Default)]
struct EditorSnapshot {
    files: std::collections::BTreeMap<std::path::PathBuf, String>,
    ownership: package_scope::Packages,
}

#[derive(Default)]
struct Libraries {
    ownership: package_scope::Packages,
    #[cfg(not(target_arch = "wasm32"))]
    failure: Option<frontend::recovery::Failure>,
    #[cfg(not(target_arch = "wasm32"))]
    incremental_project: Option<std::path::PathBuf>,
    #[cfg(browser_frontend)]
    browser_tokens: Vec<constants::Source>,
    origins: Option<diagnostics::Sources>,
    // Standalone programs own the full set of unqualified type names.
    // Emitted modules can refer to types supplied later by their host.
    complete_types: bool,
    // Requested only for explicit type reports and editor inlay hints.
    local_types: Option<std::collections::BTreeMap<std::path::PathBuf, inference::LocalTypes>>,
    discarded_results: Option<std::collections::BTreeMap<std::path::PathBuf, Vec<usize>>>,
    frontend_only: bool,
    // A host must be supplied explicitly, or by the consumer of an emitted module.
    host_declarations: bool,
    has_host_functions: bool,
    // Cargo checks all sibling modules together and reports errors in native files too.
    for_cargo: bool,
    test_harness: bool,
    runtime_sites: bool,
    #[cfg(not(target_arch = "wasm32"))]
    coverage: Option<test_coverage::Coverage>,
    assets: assets::Assets,
    playground: Option<PlaygroundCalls>,
    target: Option<capabilities::Target>,
    compiled_web: bool,
    synchronous: bool,
    inline: bool,
    sync_runtime: synchronous::Runtime,
    abi: Option<abi::Interface>,
    sdk_only: bool,
    packages: std::collections::BTreeSet<String>,
    cargo_imports: std::collections::BTreeSet<String>,
    standard: std::collections::HashSet<String>,
    external: bool,
    lantern: bool,
    game_loop: bool,
    canvas: bool,
    has_main: bool,
    has_spawn: bool,
}

#[derive(Default)]
struct PlaygroundCalls {
    modules: std::collections::BTreeMap<String, std::collections::HashSet<String>>,
    native_core: std::collections::HashSet<String>,
}

impl Libraries {
    #[cfg(rv_scanner)]
    fn native_headers(&self, module_only: bool, shared: bool, visual: bool) -> (String, String, bool) {
        let program = scanner::rv_ProgramMode {
            p_complete: self.complete_types,
            p_has_main: self.has_main,
            p_children: self.has_spawn,
            p_tests: self.test_harness,
            p_module_only: module_only,
            p_cargo: self.for_cargo,
            p_external: self.external,
            p_packages: !self.packages.is_empty(),
            p_imports: !self.cargo_imports.is_empty(),
            p_lantern: self.lantern,
            p_synchronous: self.synchronous,
            p_web: self.compiled_web,
            p_playground: self.playground.is_some(),
            p_abi: self.abi.is_some(),
            p_host_declarations: self.host_declarations,
            p_host_functions: self.has_host_functions,
            p_services: self.target.is_some_and(capabilities::Target::services),
            p_repositories: self.target.is_some_and(capabilities::Target::repositories),
        };
        let modules = self.standard.iter().map(|name| {
            (name.clone(), synchronous::supports(name))
        }).collect();
        scanner::rv_native_headers(program, scanner::RvList::new(modules), shared, visual)
    }

    // Stage zero cannot depend on the program wrapper it is about to emit.
    #[cfg(not(rv_scanner))]
    fn native_headers(&self, module_only: bool, shared: bool, visual: bool) -> (String, String, bool) {
        let mut code = String::from("#![forbid(unsafe_code)]\n");
        let eligible = !module_only && self.native_entry_mode();
        let owns_main = eligible && !self.test_harness;
        let standalone = eligible && (!self.lantern || visual) && self.standalone_imports();
        let parallel = self.has_spawn || self.lantern || !self.packages.is_empty() || self.standard.iter().any(|name| {
            matches!(name.as_str(), "task" | "parallel" | "stats" | "io" | "fs" | "net" | "http" |
                    "hash" | "desktop" | "document") || self.service_import(name)
        });
        code.push_str(if owns_main && (parallel || !standalone) {
            "use rustv_std::prelude::parallel::*;\n"
        } else if owns_main {
            "use rustv_std::prelude::serial::*;\n"
        } else {
            "use rustv_std::prelude::*;\n"
        });
        if shared {
            code.push_str("use rustv_sdk::{core as rustv_std, modules as rustv_modules, parquet as rustv_parquet, audio as rustv_audio, lantern as rustv_lantern};\n");
        }
        if visual {
            code.push_str("use rustv_visual as lantern;\n");
        } else if self.lantern {
            code.push_str("use rustv_lantern as lantern;\n");
        }
        let mut helper = String::new();
        if self.standard.contains("desktop") || self.standard.contains("document") || self.standard.contains("lfs") || self.standard.contains("process") {
            helper.push_str("async fn rv_sdk_path() -> std::path::PathBuf { std::env::var_os(\"RUSTV_SDK\").map(Into::into).unwrap_or_else(|| std::path::PathBuf::from(env!(\"RUSTV_BUILD_SDK\"))) }");
        }
        (code, helper, standalone)
    }

    #[cfg(not(rv_scanner))]
    // A library test receives an entry point from its runner.
    fn native_entry_mode(&self) -> bool {
        self.complete_types && (self.has_main || self.test_harness)
            && !self.for_cargo && !self.external
            && !self.synchronous && !self.compiled_web
            && self.playground.is_none() && self.abi.is_none()
            && !self.host_declarations && !self.has_host_functions
            && self.cargo_imports.is_empty()
    }

    #[cfg(not(rv_scanner))]
    fn service_import(&self, name: &str) -> bool {
        (self.target.is_some_and(capabilities::Target::services) &&
            matches!(name, "crypto" | "mysql" | "mssql" | "postgres" | "vault")) ||
            (self.target.is_some_and(capabilities::Target::repositories) && matches!(name, "git" | "lfs"))
    }

    #[cfg(not(rv_scanner))]
    fn standalone_imports(&self) -> bool {
        self.standard.iter().all(|name| {
            matches!(name.as_str(), "task" | "stats" | "parallel" | "time" | "env" |
                     "color" | "glob" | "syntax" | "xml" | "uuid" | "ids" | "log" |
                     "db" | "encoding" | "net" | "http" | "unicode" | "url" |
                     "hash" | "desktop" | "document" |
                     "compression" | "csv" | "storage" | "process" | "io" | "fs" | "json" |
                     "terminal" | "toml" | "wav" | "audio" | "parquet" | "qr" | "raster" | "sdl" | "test" |
                     "archive" | "cli" | "docopt" | "dotenv" | "regex" | "service" | "streams" | "system") ||
                self.service_import(name) || synchronous::supports(name)
        })
    }

    fn uses_standard_library(&self, wanted: StandardLibrary) -> bool {
        self.standard
            .iter()
            .any(|module| standard_library(module) == Some(wanted))
    }
}

#[cfg(not(rv_scanner))]
fn seed_entry(code: &mut String, module_only: bool, with_engine: bool) {
    if module_only {
        // The Cargo bridge also checks a binary target. Its entry point
        // should not impose a main function on a collection of helpers.
        code.push_str("fn main() {}");
    } else {
        code.push_str("fn main() -> std::process::ExitCode { let _trace = rustv_std::trace::start(); if let Some(ca) = option_env!(\"RUSTV_CA_BUNDLE\") { if std::env::var_os(\"SSL_CERT_FILE\").is_none() { std::env::set_var(\"SSL_CERT_FILE\", ca); } } run_app(Box::pin(");
        if with_engine {
            code.push_str("lantern::run_lantern_main(rv_main())");
        } else {
            code.push_str("async { rv_main().await.exit_status() }");
        }
        code.push_str(")) }");
    }
}

fn source_error(report: Option<&source_diagnostics::Report>, input: &Path, source: &str, offset: usize, message: String) -> String {
    coded_error(report, input, source, offset, None, message)
}

fn coded_error(report: Option<&source_diagnostics::Report>, input: &Path, source: &str,
    offset: usize, code: Option<&str>, message: String) -> String {
    let mut message = modules::display(message);
    if let Some(report) = report { report.source(input, source, offset, code, &message); }
    if let Some(code) = code { message = format!("error[{code}]: {message}"); }
    let prefix = &source[..offset];
    let line = 1 + prefix.bytes().filter(|&b| b == b'\n').count();
    let column = 1 + prefix.rsplit('\n').next().unwrap().chars().count();
    format!("{}:{line}:{column}: {message}", input.display())
}

fn tokenize_file(input: &Path, source: &str, report: Option<&source_diagnostics::Report>) -> Result<constants::Source> {
    let mut starts = Vec::new();
    let words = tokens(source, &mut starts)
        .map_err(|message| source_error(report, input, source, starts.last().copied().unwrap_or(0), message))?;
    Ok(constants::Source { words, starts })
}

fn compile_sources<S: AsRef<str>>(sources: &[(&Path, S)], libraries: &mut Libraries) -> Result<String> {
    compile_with_report(sources, libraries, None)
}

fn compile_with_report<S: AsRef<str>>(
    sources: &[(&Path, S)], libraries: &mut Libraries, report: Option<&source_diagnostics::Report>,
) -> Result<String> {
    let files = sources.iter().map(|(input, source)| tokenize_file(input, source.as_ref(), report))
        .collect::<Result<Vec<_>>>()?;
    compile_tokens(sources, libraries, files, report)
}

fn compile_tokens<S: AsRef<str>>(
    sources: &[(&Path, S)], libraries: &mut Libraries, files: Vec<constants::Source>,
    report: Option<&source_diagnostics::Report>,
) -> Result<String> {
    let result = compile_pass(sources, libraries, files, report);
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(site) = libraries.failure.take() {
        return result.map_err(|err| frontend::recovery::collect(err, site, sources, report));
    }
    result
}

fn compile_pass<S: AsRef<str>>(
    sources: &[(&Path, S)], libraries: &mut Libraries, mut files: Vec<constants::Source>,
    report: Option<&source_diagnostics::Report>,
) -> Result<String> {
    // Imported RustV traits use the same discovery and binding as local
    // modules. Their implementations are already in the SDK. Keep the
    // interface in the source table for declaration sites in diagnostics.
    if !modules::uses(&files, "streams") {
        return compile_units(sources, libraries, files, report, &[]);
    }
    let mut expanded = sources.iter().map(|(path, text)| (*path, text.as_ref())).collect::<Vec<_>>();
    let path = Path::new("core/streams/streams.rv");
    let text = include_str!("../core/streams/streams.rv");
    expanded.push((path, text));
    files.push(tokenize_file(path, text, report)?);
    compile_units(&expanded, libraries, files, report, &["streams"])
}

fn compile_units<S: AsRef<str>>(
    sources: &[(&Path, S)], libraries: &mut Libraries, mut files: Vec<constants::Source>,
    report: Option<&source_diagnostics::Report>, interfaces: &[&str],
) -> Result<String> {
    let application_files = sources.len() - interfaces.len();
    let mut declarations = declarations::Declarations::default();
    declarations.complete_types = libraries.complete_types;
    declarations.typing.standalone = libraries.frontend_only;
    let mut items = String::new();
    let mut checks = Vec::new();
    let mut conflicts = Vec::new();
    #[cfg(rv_scanner)]
    let mut namespaces = files.iter_mut().map(|file| {
        scanner::with_words(&mut file.words, scanner::rv_unit_module)
    }).collect::<Vec<_>>();
    #[cfg(not(rv_scanner))]
    let mut namespaces = files.iter().map(|f| match f.words.as_slice() {
        [keyword, name, ..] if keyword == "module" => name.clone(),
        _ => String::new(),
    }).collect::<Vec<_>>();
    let scope = libraries.ownership.modules(sources.iter().zip(&namespaces)
        .take(application_files).map(|((path,_), name)| (*path, name.as_str())));
    let owners = sources.iter().map(|(p,_)| libraries.ownership.owner(p)).collect::<Vec<_>>();
    for (namespace, owner) in namespaces.iter_mut().zip(&owners) {
        if !owner.is_empty() { *namespace = scope.namespace(owner, namespace); }
    }
    for (namespace, name) in namespaces[application_files..].iter_mut().zip(interfaces) {
        *namespace = modules::standard(name);
    }
    let mut fixed_types = false;
    for (index, (file, module)) in files.iter_mut().zip(&namespaces).enumerate() {
        declarations.typing.records().collect(index, module, file).map_err(|(_, token, message)| {
            let (input, source) = &sources[index];
            let source = source.as_ref();
            source_error(report, input, source, file.starts.get(token).copied().unwrap_or(source.len()), message)
        })?;
        #[cfg(rv_scanner)]
        let (fixed, predicates) = scanner::with_words(&mut file.words, |words| {
            scanner::rv_unit_features(words, index >= application_files, |name| {
                declarations.contracts.exported.insert(modules::symbol(module, &name));
            })
        });
        #[cfg(not(rv_scanner))]
        let (fixed, predicates) = {
            let mut fixed = false;
            let mut predicates = false;
            for window in file.words.windows(3) {
                predicates |= window[0] == "where";
                fixed |= window[0] == "array" && window[1] == "<"
                    || matches!(window[0].as_str(), "<" | ",") && window[1] == "const";
                if index >= application_files && window[0] == "trait" {
                    declarations.contracts.exported.insert(modules::symbol(module, &window[1]));
                } else if window[0] == "pub" && window[1] == "trait" {
                    declarations.contracts.exported.insert(modules::symbol(module, &window[2]));
                }
            }
            (fixed, predicates || file.words.iter().rev().take(2).any(|t| t == "where"))
        };
        fixed_types |= fixed;
        if predicates {
            clauses::lower(index, file).map_err(|(_, token, message)| {
                let (input, source) = &sources[index];
                let source = source.as_ref();
                source_error(report, input, source, file.starts.get(token).copied().unwrap_or(source.len()), message)
            })?;
        }
    }
    let imports = modules::bind(&mut files, interfaces, &libraries.ownership, &scope, &owners)
        .map_err(|(index, token, message)| {
        let (input, source) = &sources[index];
        let source = source.as_ref();
        source_error(report, input, source, files[index].starts.get(token).copied().unwrap_or(source.len()), message)
    })?;
    // Signatures include array sizes. Resolve their constants before
    // indexing the declarations so every use sees the canonical length.
    if fixed_types {
        declarations.constants = constants::fold_arrays(&mut files).map_err(|(index, token, message)| {
            let (input, source) = &sources[index];
            let source = source.as_ref();
            source_error(report, input, source, files[index].starts.get(token).copied().unwrap_or(source.len()), message)
        })?;
    }
    let methods = files.iter().any(|f| f.words.iter().any(|t| t == "impl" || t == "trait"));
    for (index, (file, namespace)) in files.iter_mut().zip(&namespaces).enumerate() {
        declarations.typing.begin_file(&file.words);
        declarations.discover_calls(&mut file.words, namespace, methods, index, &file.starts, index >= application_files);
    }
    if !libraries.synchronous && !libraries.frontend_only {
        declarations.plan_calls(&mut files);
    }
    let parents = &mut declarations.contracts.parents;
    if let Some((site, message)) = parents.link() {
        let (input, source) = &sources[site.file];
        return Err(source_error(report, input, source.as_ref(), site.offset, message));
    }
    declarations.typing.rules.parents = parents.clone();
    declarations.methods.link_defaults(&declarations.contracts);
    if !fixed_types {
        declarations.constants = constants::fold(&mut files).map_err(|(index, token, message)| {
            let (input, source) = &sources[index];
            let source = source.as_ref();
            source_error(report, input, source, files[index].starts.get(token).copied().unwrap_or(source.len()), message)
        })?;
    }
    #[cfg(not(target_arch = "wasm32"))]
    let mut used = std::collections::BTreeSet::new();
    for (index, ((input, source), file)) in sources.iter().zip(files).take(application_files).enumerate() {
        let unit = (application_files > 1).then_some(index as u64);
        #[cfg(not(target_arch = "wasm32"))]
        let unit = match (&libraries.incremental_project, unit) {
            (Some(root), Some(_)) => Some(incremental::module_id(root, input, &mut used)),
            _ => unit,
        };
        declarations.namespace = std::mem::take(&mut namespaces[index]);
        declarations.typing.records().namespace.clone_from(&declarations.namespace);
        declarations.typing.begin_file(&file.words);
        let (code, pending, issues) = compile_file(input, source.as_ref(), file, libraries, unit, &mut declarations, report)?;
        items.push_str(&code);
        checks.push(pending);
        conflicts.push(issues);
    }
    // The browser opens one source location at a time. CLI and LSP users
    // can fix independent type references across files in one pass.
    let limit = if cfg!(browser_frontend) || !libraries.complete_types { 1 } else { 20 };
    let native = libraries.playground.as_ref().map(|calls| &calls.native_core);
    let mut errors = Vec::new();
    for ((input, source), pending) in sources.iter().zip(checks) {
        declarations.validate(pending, native, libraries.target, |offset, message| {
            errors.push(source_error(report, input, source.as_ref(), offset, message));
            errors.len() < limit
        });
        if errors.len() >= limit { break; }
    }
    if !errors.is_empty() { return Err(errors.join("\n")); }
    // Names, generic arities and fields are now valid across the project.
    if !libraries.for_cargo {
        if let Some((index, offset, message)) = declarations.typing.layout_problem() {
            let (file, text) = &sources[index];
            return Err(source_error(report, file, text.as_ref(), offset, message));
        }
    }
    // Preserve the raw backend stream when explicitly requested. Declaration
    // errors have priority over type conflicts that might depend on them.
    {
        let explain = !libraries.for_cargo && (libraries.frontend_only || !libraries.complete_types || libraries.origins.is_some());
        for ((input, source), mut issues) in sources.iter().zip(conflicts) {
            if !explain {
                // Generated Rust units share an implementation namespace.
                // Only RustV can check module privacy, even in raw mode.
                issues.retain(|i| matches!(i.code, "E0451" | "E0616"));
                if issues.is_empty() { continue; }
            }
            if let Some(report) = report {
                for issue in issues.iter().take(64 - errors.len()) {
                    report.conflict(input, source.as_ref(), issue, sources);
                }
            }
            diagnostics::conflicts(&mut errors, input, source.as_ref(), issues, sources);
            if errors.len() >= 64 { break; }
        }
        if !errors.is_empty() { return Err(errors.join("\n")); }
    }
    items.push_str(&imports);
    libraries.has_main = declarations.has_main();
    Ok(items)
}

fn compile_file(
    input: &Path,
    source: &str,
    file: constants::Source,
    libraries: &mut Libraries,
    unit: Option<u64>,
    declarations: &mut declarations::Declarations,
    report: Option<&source_diagnostics::Report>,
) -> Result<(String, declarations::Checks, Vec<inference::Issue>)> {
    let constants::Source { words, starts } = file;
    if libraries.local_types.is_some() {
        declarations.typing.graph.locals = Some(Default::default());
    }
    // Only the native checker can finish inference for opaque Cargo or
    // custom package signatures. Public SDK signatures travel in the driver.
    if libraries.complete_types && !libraries.for_cargo && !declarations.typing.opaque_imports {
        declarations.typing.graph.require_types();
    }
    if libraries.discarded_results.is_some() {
        declarations.typing.graph.discarded = Some(Vec::new());
    }
    let mut parser = Parser {
        failure_code: None,
        flow: flow::Flow::default(),
        declarations: std::mem::take(declarations),
        trace: libraries.origins.is_some().then(diagnostics::Trace::default),
        assertion_sites: libraries.test_harness.then(Vec::new),
        runtime_sites: libraries.runtime_sites.then(Vec::new),
        runtime_function: String::new(),
        error_sites: Vec::new(),
        #[cfg(not(target_arch = "wasm32"))]
        probes: test_coverage::begin(libraries.coverage.as_ref(), input),
        #[cfg(target_arch = "wasm32")]
        probes: None,
        assets: std::mem::take(&mut libraries.assets),
        playground: libraries.playground.take(),
        target: libraries.target,
        asset_source: libraries.abi.is_none().then(|| input.to_owned()),
        compiled_web: libraries.compiled_web,
        synchronous: libraries.synchronous,
        freestanding: libraries.abi.is_some(),
        spawned: false,
        has_spawn: false,
        deferred_calls: Default::default(),
        closure_inputs: Default::default(),
        folded: None,
        shared_callbacks: Default::default(),
        game_loop: false,
        canvas: false,
        exports: Vec::new(),
        host_exports: Vec::new(),
        standard: Default::default(),
        external: Default::default(),
        aliases: Default::default(),
        #[cfg(rv_scanner)]
        type_imports: Default::default(),
        #[cfg(rv_scanner)]
        headers: Default::default(),
        words: words.into(),
    };
    let parse_error = |parser: &Parser, message: String| {
        let consumed = starts.len() - parser.words.len();
        let offset = if message == "unexpected end of file" {
            source.len()
        } else {
            starts.get(consumed.saturating_sub(1)).copied().unwrap_or(0)
        };
        coded_error(report, input, source, offset, parser.failure_code, message)
    };
    let mut imports_lantern = false;
    while parser.at("use") {
        parser.expect("use")?;
        let kind = parser.name().map_err(|e| parse_error(&parser, e))?;
        #[cfg(rv_scanner)]
        let imported = match scanner::rv_import_form(
            kind.clone(), libraries.abi.is_some(), libraries.synchronous,
            parser.at("math"), parser.at("engine"),
            |group, item| libraries.target.and_then(|target| target.check(&group, &item)),
        ).map_err(|e| parse_error(&parser, e))? {
            Some(name) => {
                if name == "engine" { parser.expect("engine")?; }
                if scanner::rv_import_binding(name.clone(), parser.standard.contains(&name))
                    .map_err(|e| parse_error(&parser, e))?
                {
                    parser.standard.insert(name.clone());
                }
                imports_lantern |= kind == "lantern";
                name
            }
            None => {
                let module = parser.name().map_err(|e| parse_error(&parser, e))?;
                let mode = scanner::rv_ImportMode {
                    p_synchronous: libraries.synchronous,
                    p_frontend: libraries.frontend_only,
                    p_sdk_only: libraries.sdk_only,
                };
                scanner::rv_import_module(
                    kind.clone(), module.clone(), mode,
                    libraries.target.and_then(|target| target.check(&kind, &module)),
                    parser.standard.contains(&module) || parser.external.contains(&module),
                    (kind == "sdk" && libraries.cargo_imports.contains(&module))
                        || (kind == "rust" && libraries.packages.contains(&module)),
                    || synchronous::supports(&module),
                    || parser.declarations.typing.sdk_package(&module),
                    || {
                        if !is_standard_module(&module) {
                            return Some(spelling::unknown("standard module", &module,
                                STANDARD_MODULES.iter().map(|&(name, _)| name)));
                        }
                        parser.playground.as_ref().filter(|calls| !calls.modules.contains_key(&module))
                            .map(|_| format!("use std {module} is unavailable in the playground"))
                    },
                ).map_err(|e| parse_error(&parser, e))?;
                if kind == "std" {
                    parser.standard.insert(module.clone());
                } else {
                    if kind == "sdk" {
                        libraries.packages.insert(module.clone());
                    } else {
                        libraries.external = true;
                        libraries.cargo_imports.insert(module.clone());
                    }
                    parser.external.insert(module.clone());
                }
                module
            }
        };
        #[cfg(not(rv_scanner))]
        let imported = {
            if libraries.abi.is_some() && kind != "native"
                && !(kind == "std" && parser.at("math"))
            {
                return Err(parse_error(&parser, "native libraries support use std math and use native".into()));
            }
            if let Some(target) = libraries.target {
                let restriction = match kind.as_str() {
                    "rust" => target.check("feature", "cargo"),
                    "lantern" if parser.at("engine") => target.check("module", "engine"),
                    "lantern" | "native" | "host" => target.check("module", &kind),
                    _ => None,
                };
                if let Some(message) = restriction {
                    return Err(parse_error(&parser, message));
                }
            }
            let mut imported = kind.clone();
            match kind.as_str() {
                "native" if libraries.synchronous => {
                    if !parser.standard.insert("native".into()) {
                        return Err(parse_error(&parser, "duplicate native import".into()));
                    }
                }
                "native" => {
                    return Err(parse_error(&parser, "use native requires build-lib, emit-header or a synchronous module".into()));
                }
                "host" if libraries.synchronous => {
                    if !parser.standard.insert("host".into()) {
                        return Err(parse_error(&parser, "duplicate host import".into()));
                    }
                }
                "lantern" => {
                    if parser.at("engine") {
                        if !libraries.synchronous {
                            return Err(parse_error(&parser,
                                "use lantern engine needs emit-sync or --lantern-host".into()));
                        }
                        parser.expect("engine")?;
                        imported = "engine".into();
                        if !parser.standard.insert("engine".into()) {
                            return Err(parse_error(&parser, "duplicate engine import".into()));
                        }
                    }
                    imports_lantern = true;
                }
                "std" | "rust" | "sdk" => {
                    let module = parser.name().map_err(|e| parse_error(&parser, e))?;
                    imported = module.clone();
                    if let Some(message) = libraries.target.and_then(|target| target.check(&kind, &module)) {
                        return Err(parse_error(&parser, message));
                    }
                    if libraries.synchronous && (kind != "std" || !synchronous::supports(&module)) {
                        return Err(parse_error(&parser, format!(
                            "cannot embed `use {kind} {module};`\n  = synchronous modules support a subset of std, \
                             use native, use lantern, use lantern engine and use host\n  = list imports with `rustv --modules --sync`"
                        )));
                    }
                    if module == "lantern" && kind == "std" {
                        return Err(parse_error(&parser,
                            "duplicate or reserved module lantern\n  = import Lantern with `use lantern;`".into()));
                    }
                    if module == "lantern"
                        || parser.external.contains(&module)
                        || parser.standard.contains(&module)
                    {
                        return Err(parse_error(
                            &parser,
                            format!("duplicate or reserved module {module}"),
                        ));
                    }
                    if kind == "sdk" || kind == "rust" {
                        if libraries.frontend_only && !(kind == "sdk" && parser.declarations.typing.sdk_package(&module)) {
                            return Err(parse_error(&parser, format!(
                                "use {kind} {module} requires a full check. Run `rustv check` with its host dependencies"
                            )));
                        }
                        if kind == "sdk" {
                            libraries.packages.insert(module.clone());
                        } else if libraries.sdk_only {
                            return Err(parse_error(
                                &parser,
                                format!("use rust {module} requires Cargo, which is disabled by --sdk-only"),
                            ));
                        } else {
                            libraries.external = true;
                            libraries.cargo_imports.insert(module.clone());
                        }
                        if libraries.packages.contains(&module)
                            && libraries.cargo_imports.contains(&module)
                        {
                            return Err(parse_error(
                                &parser,
                                format!("{module} cannot use both SDK and Cargo resolution"),
                            ));
                        }
                        parser.external.insert(module);
                    } else {
                        if !is_standard_module(&module) {
                            return Err(parse_error(
                                &parser,
                                spelling::unknown("standard module", &module,
                                    STANDARD_MODULES.iter().map(|&(name, _)| name)),
                            ));
                        }
                        if parser.playground.as_ref().is_some_and(|calls| !calls.modules.contains_key(&module)) {
                            return Err(parse_error(&parser,
                                format!("use std {module} is unavailable in the playground")));
                        }
                        parser.standard.insert(module);
                    }
                }
                _ => {
                    return Err(parse_error(
                        &parser,
                        "expected lantern, std, sdk or rust".into(),
                    ))
                }
            }
            imported
        };
        parser.import_name(imported).map_err(|e| parse_error(&parser, e))?;
        parser.expect(";").map_err(|e| parse_error(&parser, e))?;
    }
    libraries.lantern |= imports_lantern;
    libraries.standard.extend(parser.standard.iter().cloned());
    let items = parser.items(libraries.abi.as_mut(), libraries.host_declarations)
        .map_err(|message| {
            #[cfg(not(target_arch = "wasm32"))]
            let mut message = message;
            #[cfg(not(target_arch = "wasm32"))]
            if libraries.complete_types && !libraries.for_cargo && !libraries.synchronous {
                let at = (starts.len() - parser.words.len()).saturating_sub(1);
                if let Some(&offset) = starts.get(at) {
                    let missing_end = frontend::recovery::add_hint(parser.words.tokens(), at, &mut message);
                    libraries.failure = Some(frontend::recovery::Failure {
                        path: input.to_owned(), offset, missing_end,
                    });
                }
            }
            parse_error(&parser, message)
        })?;
    libraries.has_host_functions |= !parser.host_exports.is_empty();
    let items = source_sites::with_error_sites(items, input, source, &starts, parser.error_sites);
    let items = match parser.runtime_sites {
        Some(sites) => source_sites::with_runtime_sites(items, input, source, &starts, sites),
        None => items,
    };
    #[cfg(not(target_arch = "wasm32"))]
    let items = match (&mut libraries.coverage, parser.probes) {
        (Some(coverage), Some((_, positions))) => {
            coverage.register(input, source, &starts, positions);
            items
        }
        (None, Some((_, positions))) => test_coverage::sdk_module(input, source, &starts, positions, items),
        _ => items,
    };
    #[cfg(not(target_arch = "wasm32"))]
    let items = match parser.assertion_sites {
        Some(sites) if !sites.is_empty() => testing::with_sites(items, input, source, &starts, sites),
        _ => items,
    };
    if !parser.declarations.typing.opaque_imports && !libraries.for_cargo {
        parser.flow.validate(&mut parser.declarations.typing.graph);
    }
    *declarations = parser.declarations;
    let checks = declarations.finish_file(&starts);
    let types = libraries.local_types.as_mut().map(|files| files.entry(input.to_owned()).or_default());
    let issues = declarations.typing.finish(parser.words.tokens(), &starts, types,
        (!libraries.frontend_only).then_some(&mut parser.closure_inputs), methods::ReceiverCheck {
            methods: &declarations.methods, contracts: &declarations.contracts, namespace: &declarations.namespace,
        });
    if let Some(map) = &mut libraries.discarded_results {
        let positions = declarations.typing.discarded_results.drain(..)
            .filter_map(|token| starts.get(token).copied()).collect();
        map.insert(input.to_owned(), positions);
    }
    let mut items = items;
    if !parser.closure_inputs.is_empty() {
        parser.closure_inputs.apply(&mut items, |_, _| {});
        if let Some(trace) = &mut parser.trace {
            trace.resolve_inputs(&parser.closure_inputs);
        }
    }
    #[cfg(browser_frontend)]
    libraries.browser_tokens.push(parser.words.browser_words(&starts));
    libraries.game_loop |= parser.game_loop;
    libraries.has_spawn |= parser.has_spawn;
    libraries.playground = parser.playground;
    libraries.canvas |= parser.canvas;
    libraries.assets = parser.assets;
    let unit = if libraries.frontend_only {
        String::new()
    } else if let Some(index) = unit {
        source_unit(index, items, parser.exports, parser.host_exports)
    } else {
        items
    };
    if let (Some(origins), Some(trace)) = (&mut libraries.origins, parser.trace) {
        origins.add(input, source, starts, trace, &unit);
    }
    Ok((unit, checks, issues))
}

#[cfg(rv_scanner)]
fn source_unit(index: u64, items: String, exports: Vec<String>, bindings: Vec<String>) -> String {
    scanner::rv_source_unit(index, items, scanner::RvList::new(exports), scanner::RvList::new(bindings))
}

// Keep the seed independent of the generated compiler components.
#[cfg(not(rv_scanner))]
fn source_unit(index: u64, items: String, exports: Vec<String>, bindings: Vec<String>) -> String {
    let mut unit = format!("mod source_{index} {{ use super::*;\n{items}\n}}\n");
    if !exports.is_empty() {
        unit.push_str(&format!("pub use self::source_{index}::{{{}}};\n", exports.join(", ")));
    }
    if !bindings.is_empty() {
        unit.push_str(&format!("pub(crate) use self::source_{index}::{{{}}};\n", bindings.join(", ")));
    }
    unit
}

// The full Linux SDK carries matched native startup objects and linker inputs.
fn bundled_compiler(root: &Path) -> Result<Command> {
    let native = root.join("native");
    let mut command = Command::new(native.join("ld-linux-x86-64.so.2"));
    let libs = env::join_paths([root.join("lib"), native.clone()]).map_err(|e| e.to_string())?;
    command
        .arg("--library-path")
        .arg(libs)
        .arg(root.join("bin/rustc"));
    Ok(command)
}

#[cfg(all(not(portable_sdk), target_os = "linux"))]
fn bundled_backend(root: &Path, runtime_root: &Path, distribute: bool) -> Result<Command> {
    let native = root.join("native");
    let mut command = bundled_compiler(root)?;
    // The application launcher selects its own loader and CA bundle.
    // Leave no runtime dependency on the SDK used for the link.
    let (loader, search) = if distribute {
        command.env_remove("RUSTV_CA_BUNDLE");
        (Path::new("/lib64/ld-linux-x86-64.so.2").to_owned(), Path::new("$ORIGIN/lib").to_owned())
    } else {
        command.env("RUSTV_CA_BUNDLE", runtime_root.join("ca-certificates.crt"));
        let native = runtime_root.join("native");
        (native.join("ld-linux-x86-64.so.2"), native)
    };

    let option = |prefix: &str, path: &Path| {
        let mut arg = std::ffi::OsString::from(prefix);
        arg.push(path);
        arg
    };
    let linker = root.join("rustv-linker");
    command
        .arg("--sysroot")
        .arg(root)
        .args(["-C", "linker-flavor=ld.lld"]);
    command.arg("-C").arg(option("linker=", &linker));
    command.arg("-L").arg(option("native=", &native));
    for object in ["Scrt1.o", "crti.o", "crtn.o", "libc_nonshared.a"] {
        command
            .arg("-C")
            .arg(option("link-arg=", &native.join(object)));
    }
    command.arg("-C").arg(option("link-arg=--dynamic-linker=", &loader));
    command.args(["-C", "link-arg=--disable-new-dtags"]);
    command.arg("-C").arg(option("link-arg=-rpath=", &search));
    Ok(command)
}

#[cfg(all(not(portable_sdk), any(target_os = "macos", windows)))]
fn bundled_backend(root: &Path, _runtime_root: &Path, _: bool) -> Result<Command> {
    let backend = root.join("bin").join(format!("rustc{}", env::consts::EXE_SUFFIX));
    let mut command = Command::new(&backend);
    command.arg("--sysroot").arg(root);
    let mut native = std::ffi::OsString::from("native=");
    native.push(root.join("native/lib"));
    command.arg("-L").arg(native);
    #[cfg(target_os = "macos")]
    let linker = {
        let target = match env::consts::ARCH {
            "aarch64" => "aarch64-apple-darwin",
            "x86_64" => "x86_64-apple-darwin",
            arch => return Err(format!("no macOS backend for {arch}")),
        };
        let sdk = root.join("sysroot");
        if !sdk.join("usr/lib/libSystem.tbd").is_file() {
            return Err(format!("the installed macOS SDK is missing its system link interfaces at {}", sdk.display()));
        }
        command.env("SDKROOT", sdk).args(["-C", "linker-flavor=ld64.lld"]);
        root.join("lib/rustlib").join(target).join("bin/rust-lld")
    };
    #[cfg(target_os = "windows")]
    let linker = {
        let tools = root.join("lib/rustlib/x86_64-pc-windows-gnu/bin/self-contained");
        let paths = env::join_paths([root.join("bin"), tools.clone(), root.join("native/bin")])
            .map_err(|e| format!("invalid path in Windows SDK: {e}"))?;
        command.env("PATH", paths).arg("-Clink-self-contained=yes");
        tools.join("x86_64-w64-mingw32-gcc.exe")
    };
    for tool in [&backend, &linker] {
        if !tool.is_file() {
            return Err(format!("missing native SDK tool {}", tool.display()));
        }
    }
    let mut option = std::ffi::OsString::from("linker=");
    option.push(&linker);
    command.arg("-C").arg(option);
    Ok(command)
}

#[cfg(not(any(portable_sdk, target_os = "linux", target_os = "macos", windows)))]
fn bundled_backend(_: &Path, _: &Path, _: bool) -> Result<Command> {
    Err(format!("no bundled backend for {}", env::consts::OS))
}

// The SDK lives beside the driver, even when the installer puts a link on PATH.
// macOS returns the path used to launch it, which can be the link in ~/.local/bin.
fn driver_path() -> Result<std::path::PathBuf> {
    let path = env::current_exe().map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    let path = path.canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

// A release kit installs both targets in a single atomic component. Local
// builds and the combined Linux kit keep them beside the driver.
fn lantern_target(kit: &Path, target: &str) -> std::path::PathBuf {
    if cfg!(portable_sdk) {
        kit.join("components/lantern").join(target)
    } else {
        kit.join(target)
    }
}

fn read_source(file: &Path, import_rust: bool) -> Result<String> {
    if !import_rust || file.extension().is_none_or(|ext| ext != "rs") {
        return fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()));
    }
    let driver = driver_path()?;
    let importer = driver.with_file_name(format!("rustv-import{}", env::consts::EXE_SUFFIX));
    let path = std::path::absolute(file).map_err(|e| e.to_string())?;
    let result = Command::new(&importer).arg(path).output()
        .map_err(|e| format!("cannot run {}: {e}", importer.display()))?;
    if !result.status.success() {
        return Err(format!("Rust import failed for {}\n{}", file.display(),
                           String::from_utf8_lossy(&result.stderr).trim_end()));
    }
    String::from_utf8(result.stdout).map_err(|e| format!("invalid Rust importer output: {e}"))
}

// A reader may finish before the driver has printed a complete listing.
// Treat a closed pipe as success and preserve other output errors.
fn write_info(message: impl std::fmt::Display) -> Result<()> {
    match writeln!(std::io::stdout().lock(), "{message}") {
        Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => Err(e.to_string()),
        _ => Ok(()),
    }
}

fn run() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    #[cfg(not(target_arch = "wasm32"))]
    if args.len() == 3 && args[0] == "--emit-embedded-sdk" && args[1] == "-o" {
        let image = synchronous::embedded_image()?;
        return std::fs::write(&args[2], image).map_err(|e| format!("write embedded SDK: {e}"));
    }
    #[cfg(not(target_arch = "wasm32"))]
    if args.first().is_some_and(|a| a == "check") && args.iter().any(|a| a == "--json") {
        return source_diagnostics::run(&args[1..]);
    }
    run_args(args, None)
}

fn run_args(args: Vec<std::ffi::OsString>, harness: Option<&mut TestHarness>) -> Result<()> {
    run_compiler(args, harness, None)
}

fn run_compiler(
    args: Vec<std::ffi::OsString>,
    harness: Option<&mut TestHarness>,
    buffers: Option<&EditorSnapshot>,
) -> Result<()> {
    #[cfg(portable_sdk)]
    let (args, options) = targets::Options::parse(args)?;
    compile_command(args, harness, buffers, #[cfg(portable_sdk)] options, false)
}

fn compile_command(
    args: Vec<std::ffi::OsString>,
    harness: Option<&mut TestHarness>,
    buffers: Option<&EditorSnapshot>,
    #[cfg(portable_sdk)] options: targets::Options,
    distribute: bool,
) -> Result<()> {
    #[cfg(portable_sdk)]
    if args.first().is_some_and(|a| a == "targets") {
        return options.list();
    }
    #[cfg(portable_sdk)]
    if args.first().is_some_and(|a| a == "sdk-crates") {
        return options.crates();
    }
    #[cfg(portable_sdk)]
    if let Some(file) = options.programs.as_deref() {
        return options.build_programs(file, &args[1..]);
    }
    #[cfg(portable_sdk)]
    if let Some(host) = options.rust_host.as_deref() {
        return rust_host::build(&options, host, &args[1..]);
    }
    let mut args = args;
    #[cfg(not(target_arch = "wasm32"))]
    if args.len() == 1 && (args[0] == "--help" || args[0] == "-h") {
        #[cfg(portable_sdk)]
        let overview = targets::help();
        #[cfg(not(portable_sdk))]
        let overview = launch::help();
        return write_info(format_args!(
            "{overview}

Watch and share
  {}
  rustv play [PROJECT] [--no-open] [--once] [--port N] [--native | --compiled | --tests]
  rustv package [PROJECT] [--native | --compiled] [-o OUTPUT]
  rustv bundle [PROJECT] [--locked] [--library FILE] [-O] -o DIRECTORY|APP.zip
  {}

Development SDK
  rustv build [-O] --native-host FILE.rv|DIRECTORY [--test] -o OUTPUT
  rustv doctor [--quick]
  rustv lsp [--stdio] [--for MODE]
  rustv docs [--print] [QUERY | --api CALL | --play LESSON | --guide CHAPTER | --gallery]
  rustv update [--check] [--version X.Y.Z] [--from DIRECTORY] [--prefix DIRECTORY] [--no-path] [--lantern]

Projects
  {}
  rustv env [--project DIRECTORY] [--list | --check | --example | --set NAME | --unset NAME | --line]
  rustv mcp [--stdio] [--project DIRECTORY | --no-project]
  rustv new [--lib] DIRECTORY
  rustv new --web|--ui|--ai|--sqlite|--iot|--os|--arduino DIRECTORY
  rustv new --form [--web] DIRECTORY
  rustv new --exercise --list
  rustv new --exercise NAME DIRECTORY
  rustv sources [PROJECT]
  rustv types [--json] [--locked] [PROJECT | SOURCE...]
  rustv tree [--json] [--locked] [PROJECT]
  rustv check | test | lock | tree | sources --workspace [--package NAME] [DIRECTORY]
  rustv fmt [--check | --stdout] [PROJECT | SOURCE...]
  rustv api diff [--json] [--locked] OLD NEW
  rustv doc [--private] [--json] [--check] [--locked] [--stdout | -o FILE] [PROJECT | SOURCE...]
  rustv lint [--json] [--deny-warnings] [PROJECT | SOURCE...]
  rustv fix [--check | --dry-run] [PROJECT | SOURCE...]
  rustv test [PROJECT] [--filter TEXT] [--list] [--virtual-time] [--record-time FILE | --replay-time FILE [--repeat N]] [--coverage] [--coverage-by-test] [--lcov FILE] [--min-coverage PERCENT] [--min-branch-coverage PERCENT] [--bench [--iterations N]]
  rustv bench [PROJECT] [--filter TEXT] [--iterations N] [--samples N] [--save NAME] [--compare NAME] [--history]
  rustv lock [--check] [PROJECT]
  rustv check [--lib] [--locked] [--incremental-dir DIR] [PROJECT]
  rustv capabilities [--json] [NAME]
  rustv check --fast [--for installed|full|portable|sync|web|playground] [--json] [--lib] [--locked] [PROJECT]
    Run RustV source checks without rustc or Cargo.
  rustv build [-O] [--locked] [--incremental-dir DIR] [PROJECT] [-o PROGRAM]
  rustv run [--tasks FILE] [PROJECT] [-- ARG...]
  rustv tasks [--json] FILE
A directory loads RustV.toml and the .rv files beside the entry point. Without a path these commands use the current project.",
            watch::USAGE,
            library::USAGE,
            console::USAGE,
        ));
    }
    #[cfg(not(target_arch = "wasm32"))]
    if args.first().is_some_and(|arg| arg == "new") {
        return launch::new(&args[1..]);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if args.first().is_some_and(|arg| arg == "sources") {
        return workspace::describe(&args[1..]);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if args.first().is_some_and(|arg| arg == "fmt") {
        return self::format::run(&args[1..]);
    }
    #[cfg(not(target_arch = "wasm32"))]
    match args.first().and_then(|s| s.to_str()) {
        Some("types") => return type_report::run(&args[1..]),
        Some("tree") => return workspace::tree::run(&args[1..]),
        Some("test") => return testing::run(&args[1..], false),
        Some("bench") => return testing::run(&args[1..], true),
        Some("api") => return api::run(&args[1..]),
        Some("console") => return console::run(&args[1..]),
        Some("env") => return project_tools::run(false, &args[1..]),
        Some("mcp") => return project_tools::run(true, &args[1..]),
        Some("bundle") => return bundle::run(&args[1..]),
        Some("doc") => return lsp::document(&args[1..]),
        Some("lint") => return lsp::inspect(&args[1..], false),
        Some("fix") => return lsp::inspect(&args[1..], true),
        Some("lock") => return lockfile::run(&args[1..]),
        Some("library") => return library::run(&args[1..]),
        Some("lsp") => return lsp::run(&args[1..]),
        #[cfg(portable_sdk)]
        Some("sdk") => return components::run(&args[1..]),
        Some("doctor") => return sdk::doctor(&args[1..]),
        Some("docs") => return sdk::docs(&args[1..]),
        Some("update") => return update::run(&args[1..]),
        Some("watch") => return watch::run(args[1..].to_vec()),
        Some("play") => return play::run(args[1..].to_vec(), false),
        Some("package") => return play::run(args[1..].to_vec(), true),
        _ => (),
    }
    #[cfg(not(target_arch = "wasm32"))]
    if args.first().is_some_and(|arg| arg == "project") {
        #[cfg(portable_sdk)]
        if args.len() == 4 && args[1] == "--pack-target" {
            return targets::project_target(Path::new(&args[2]), &args[3]);
        }
        let driver = driver_path()?;
        let importer = driver.with_file_name(format!("rustv-import{}", env::consts::EXE_SUFFIX));
        let status = Command::new(&importer)
            .arg("--project").args(&args[1..])
            .env("RUSTV_PROJECT_COMPILER", &driver)
            .status().map_err(|e| format!("cannot run {}: {e}", importer.display()))?;
        std::process::exit(status.code().unwrap_or(1));
    }
    #[cfg(not(target_arch = "wasm32"))]
    if args.first().is_some_and(|arg| arg == "tasks") {
        return launch::tasks(&args[1..]);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if args.first().is_some_and(|arg| arg == "run" || arg == "preview") {
        return launch::run(args);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let playground = if args.first().is_some_and(|arg| arg == "web") {
        let Some(game) = web::export(args)? else { return Ok(()); };
        // A playground export uses the same source and asset snapshot as
        // check. Only publish it after the native type checker succeeds.
        args = vec!["check".into()];
        args.extend(game.sources.iter().map(|file| file.as_os_str().to_owned()));
        Some(game)
    } else {
        None
    };
    if args.len() == 1 && args[0] == "--version" {
        return write_info(format_args!("rustv {}", include_str!("../VERSION").trim()));
    }
    #[cfg(not(target_arch = "wasm32"))]
    if args.first().is_some_and(|arg| arg == "capabilities") {
        return capabilities::run(&args[1..]);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if args.first().is_some_and(|arg| arg == "--modules") {
        return launch::list_modules(&args[1..]);
    }
    if args.len() == 1 && args[0] == "--sdl" {
        let exe = driver_path()?;
        let path = lantern_target(exe.parent().ok_or("missing compiler directory")?, "lantern-engine");
        if path.join("librustv_visual.rlib").is_file() {
            let info = fs::read_to_string(path.join("SDL"))
                .map_err(|e| format!("missing SDL identity: {e}"))?;
            return write_info(info.trim());
        }
        return write_info("No native SDL");
    }
    if args.len() == 1 && args[0] == "--lantern" {
        #[cfg(portable_sdk)]
        if targets::headless()? {
            return write_info("No Lantern (headless SDK)");
        }
        let exe = driver_path()?;
        let path = lantern_target(exe.parent().ok_or("missing compiler directory")?, "lantern-engine");
        if path.join("librustv_visual.rlib").is_file() {
            let revision = fs::read_to_string(path.join("REVISION")).map_err(|e| e.to_string())?;
            return write_info(format_args!("LanternEngine {}", revision.trim()));
        }
        return write_info("Lantern core");
    }
    let checking = args.first().is_some_and(|arg| arg == "check");
    // A metadata-only check should leave the tree alone even in a shell
    // configured for incremental builds. Only a check flag opts into writes.
    #[cfg(not(target_arch = "wasm32"))]
    let explicit_cache =
        if checking || (!cfg!(portable_sdk) && args.first().is_some_and(|s| s == "build")) {
            let directory = launch::option(&mut args, "--incremental-dir")?;
            if directory
                .as_ref()
                .is_some_and(|s| s.is_empty() || s.as_encoded_bytes().starts_with(b"--"))
            {
                return Err("expected a directory after --incremental-dir".into());
            }
            directory.map(std::path::PathBuf::from)
        } else {
            None
        };
    #[cfg(target_arch = "wasm32")]
    let explicit_cache: Option<std::path::PathBuf> = None;
    #[cfg(not(portable_sdk))]
    let build_cache = explicit_cache.clone().or_else(|| {
        env::var_os("RUSTV_INCREMENTAL_DIR")
            .filter(|path| !path.is_empty())
            .map(std::path::PathBuf::from)
    });
    #[cfg(portable_sdk)]
    let build_cache = &options.incremental;
    let cache_dir = if checking {
        explicit_cache.as_deref()
    } else if env::var_os("RUSTV_FORCE_REBUILD").is_some() {
        None
    } else {
        build_cache.as_deref()
    };
    #[cfg(not(target_arch = "wasm32"))]
    let mut project = None;
    #[cfg(not(target_arch = "wasm32"))]
    let module_only;
    #[cfg(target_arch = "wasm32")]
    let module_only = checking && args.iter().skip(1).any(|arg| arg == "--lib");
    #[cfg(not(target_arch = "wasm32"))]
    let _scratch = if checking {
        let check_options::Options {
            inputs: mut sources, library, fast, workspace, target,
        } = check_options::take(args.split_off(1), false)?;
        module_only = library;
        if workspace {
            return workspace::Group::load(&sources)?.check(fast, module_only, cache_dir, target);
        }
        project = workspace::expand(&mut sources, None)?;
        if fast {
            if cache_dir.is_some() {
                return Err("--incremental-dir applies to full checks. Omit it for --fast".into());
            }
            let ownership = project.map(|p| p.packages).unwrap_or_default();
            return frontend::source_check(&sources, module_only, buffers.map(|b| &b.files), None, &ownership, target);
        }
        args.extend(sources);
        // Keep metadata out of the source directory, even when rustc fails.
        let scratch = launch::Work::stage(&env::temp_dir(), cache_dir)?;
        args.push("-o".into());
        args.push(scratch.0.join("check.rmeta").into());
        Some(scratch)
    } else {
        module_only = false;
        None
    };
    let application = checking || args.first().is_some_and(|arg| arg == "build");
    let (optimize, sdk_only) = emit_options::take_build(&mut args, buffers.is_some());
    #[cfg(not(target_arch = "wasm32"))]
    if args.first().is_some_and(|a| a == "build")
        && args.get(1).is_some_and(|a| a == "--native-host" || a == "--lantern-host" || a == "--sdl-host")
    {
        let mode = args[1].to_str().unwrap_or_default();
        let tests = args.get(3).is_some_and(|a| a == "--test");
        let output = args[args.len() - 2] == "-o";
        #[cfg(rv_scanner)]
        let engine = scanner::rv_standalone_host(mode.into(), args.len() as u64, tests, output)?;
        #[cfg(not(rv_scanner))]
        let engine = if args.len() == 5 + usize::from(tests) && output {
            Some(mode != "--native-host")
        } else if mode == "--lantern-host" {
            None
        } else {
            return Err(format!("expected {mode} FILE.rv|DIRECTORY [--test] -o OUTPUT"));
        };
        #[cfg(portable_sdk)]
        if mode != "--native-host" && !options.local_engine() {
            return Err("native game hosts require the installed host target".into());
        }
        if buffers.is_some() {
            return Err("native hosts require an explicit build".into());
        }
        if let Some(engine) = engine {
            return game_host::standalone(
                Path::new(&args[2]), Path::new(args.last().unwrap()), optimize, tests, engine,
                #[cfg(portable_sdk)] &options,
            );
        }
    }
    let host = if args.first().is_some_and(|arg| arg == "build")
        && args.get(1).is_some_and(|arg| arg == "--lantern-host")
    {
        if args.len() < 6 {
            return Err("expected --lantern-host HOST.rv|DIRECTORY|HOST.rs SOURCE.rv ... -o OUTPUT".into());
        }
        args.remove(1);
        Some(std::path::PathBuf::from(args.remove(1)))
    } else {
        None
    };
    let host_tests = host.is_some() && args.get(1).is_some_and(|arg| arg == "--test");
    if host_tests {
        args.remove(1);
    }
    #[cfg(not(target_arch = "wasm32"))]
    if application && !checking {
        project = workspace::build(&mut args)?;
    }
    let emit_options::Options {
        sdk_module, source_map, for_cargo, inline, slices, export_runtime, runtime_owner,
    } = emit_options::take(&mut args)?;
    let Some(emit_options::Mode { native, synchronous, host_declarations }) =
        emit_options::input_mode(&args, slices, host.is_some())
    else {
        return Err(
            "usage: rustv1 build [--sdk-only] [-O|--optimize] [--lantern-host HOST.rv|DIRECTORY|HOST.rs [--test]] SOURCE.rv|SOURCE.rs [SOURCE ...] -o OUTPUT | build --native-host|--sdl-host|--lantern-host FILE.rv|DIRECTORY [--test] -o OUTPUT | check [--lib] PROJECT | run [-O] SOURCE... [-- ARG...] | preview [--frame N] SOURCE... -o IMAGE.png | new --lantern DIRECTORY | emit-module SOURCE.rv [SOURCE ...] -o OUTPUT | emit-sync [--inline|--slices|--export-runtime|--use-root-runtime|--use-runtime PATH]|emit-header|build-lib SOURCE.rv [SOURCE ...] -o OUTPUT"
                .into(),
        );
    };
    let input = Path::new(&args[1]);
    let output = Path::new(args.last().unwrap());
    #[cfg(not(target_arch = "wasm32"))]
    let native_host = host.as_ref()
        .filter(|p| p.is_dir() || p.extension().is_some_and(|s| s == "rv"))
        .map(|p| game_host::lower(p, "lib.rv", output))
        .transpose()?;
    #[cfg(not(target_arch = "wasm32"))]
    let host = native_host.as_ref().map(|h| h.entry.clone()).or(host);
    if let Some(file) = &host {
        if file.extension().is_none_or(|s| s != "rs") || !file.is_file() {
            return Err("--lantern-host requires a native .rv host, a directory with lib.rv or a .rs file".into());
        }
        check_output(file, output)?;
    }
    let mut libraries = Libraries {
        ownership: buffers.map(|b| &b.ownership).or_else(|| harness.as_ref().map(|h| &h.ownership))
            .cloned().unwrap_or_default(),
        sdk_only,
        synchronous,
        inline,
        sync_runtime: if export_runtime {
            synchronous::Runtime::Export
        } else if let Some(owner) = runtime_owner {
            synchronous::Runtime::Import(owner)
        } else {
            synchronous::Runtime::Local
        },
        for_cargo,
        abi: native.then(|| abi::Interface::new(slices)),
        host_declarations,
        ..Default::default()
    };
    #[cfg(not(target_arch = "wasm32"))]
    let project = project.map(|resolved| {
        libraries.ownership = resolved.packages;
        resolved.root
    });
    #[cfg(not(target_arch = "wasm32"))]
    if cache_dir.is_some() && application && host.is_none() {
        #[cfg(portable_sdk)]
        let project = project.or_else(|| {
            options
                .program_manifest
                .as_deref()
                .and_then(Path::parent)
                .map(Path::to_owned)
        });
        libraries.incremental_project = project.map(|root| root.canonicalize().unwrap_or(root));
    }
    #[cfg(not(portable_sdk))]
    if application && !synchronous && libraries.target.is_none() {
        // Select the smaller command interface before resolving imports
        // and calls, even if the user did not request a separate check.
        libraries.target = capabilities::Target::command_build()?;
    }
    #[cfg(portable_sdk)]
    if application && !synchronous {
        // The requested packs can be external to the running SDK. Check
        // portable restrictions here, then validate components per pack.
        libraries.target = Some(capabilities::Target::portable_build());
    }
    if distribute {
        let target = match libraries.target {
            Some(target) => target,
            None => capabilities::Target::named("full")?,
        };
        libraries.target = Some(target.for_bundle());
    }
    libraries.test_harness = harness.is_some();
    // Emitted modules can be used with a separate host. Only executable
    // builds own the runtime hook and the matching source table.
    libraries.runtime_sites = application && !checking && !synchronous && !libraries.compiled_web;
    #[cfg(not(target_arch = "wasm32"))]
    let mut harness = harness;
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(runner) = harness.as_deref_mut() {
        libraries.coverage = runner.coverage.take();
    }
    if source_map {
        if args.len() != 4 || input.extension().is_none_or(|s| s != "rv") {
            return Err("emit-sync --source-map expects one .rv source".into());
        }
        libraries.origins = Some(diagnostics::Sources::default());
    }
    let mut sources: Vec<_> = args[1..args.len() - 2].iter().map(Path::new).collect();
    // Module numbers enter Rust's symbol names. Keep them stable across CLI
    // argument orders, including a Make source list and a shell glob.
    sources.sort_by(|left, right| left.file_name().cmp(&right.file_name()).then_with(|| left.cmp(right)));
    let sources: Vec<_> = sources.into_iter().map(|file| {
        // Portable builds check the resolved output in each target directory.
        if !cfg!(portable_sdk) || !application {
            check_output(file, output)?;
        }
        if let Some(buffers) = buffers {
            return buffers.files.get(file).map(|s| (file, s.clone()))
                .ok_or_else(|| format!("missing editor buffer for {}", file.display()));
        }
        read_source(file, application).map(|source| (file, source))
    }).collect::<Result<_>>()?;
    #[cfg(bundled_driver)]
    // A native host can include arbitrarily many Rust modules and assets.
    // Never reuse a receipt that has only captured the RustV source files.
    let receipt = |assets: &assets::Assets| {
        if !distribute && args[0] == "build" && host.is_none() && harness.is_none() && cache_dir.is_none() {
            build_reuse::BuildKey::capture(&sources, output, optimize, assets)
        } else { None }
    };
    // Keep the fast path before parsing when no asset call is possible.
    #[cfg(bundled_driver)]
    let defer = sources.iter().any(|(_, source)| source.contains("embed_bytes") || source.contains("embed_text"));
    #[cfg(bundled_driver)]
    let mut key = if defer { None } else { receipt(&libraries.assets) };
    #[cfg(bundled_driver)]
    if key.as_ref().is_some_and(|key| key.matches(output)) { return Ok(()); }
    if (application || args[0] == "build-lib") &&
        sources.iter().all(|(path, _)| path.extension().is_some_and(|ext| ext == "rv")) {
        libraries.origins = diagnostics::Sources::enabled();
        libraries.complete_types = host.is_none() && !native;
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(game) = &playground {
        libraries.ownership = game.ownership.clone();
        libraries.playground = Some(game.calls()?);
    }
    let mut items = compile_sources(&sources, &mut libraries)?;
    if let Some(name) = sdk_module {
        let aliases = synchronous::sdk_aliases(&name);
        if !aliases.is_empty() {
            items.push('\n');
            items.push_str(&aliases);
        }
    }
    if checking && !module_only && !libraries.has_main {
        return Err("expected fn main(). Use rustv1 check --lib to check functions without an entry point.".into());
    }
    #[cfg(not(target_arch = "wasm32"))]
    let page = playground.map(|game| {
        let mut portable = sources.clone();
        game.ownership.standalone(&mut portable)?;
        game.prepare(&portable, &libraries)
    }).transpose()?;
    if !cfg!(portable_sdk) || !application {
        libraries.assets.check_output(output)?;
    }
    if let Some(preview) = env::var_os("RUSTV_LANTERN_PREVIEW_FILE") {
        libraries.assets.check_output(Path::new(&preview))?;
    }
    #[cfg(bundled_driver)]
    if defer {
        key = receipt(&libraries.assets);
        if key.as_ref().is_some_and(|key| key.matches(output)) { return Ok(()); }
    }
    libraries.assets.append(&mut items, !application);
    if let Some(abi) = &libraries.abi {
        items = if slices {
            abi.slices(&items)?
        } else if args[0] == "emit-header" {
            abi.header()?
        } else {
            abi.library(&items)?
        };
    } else if synchronous {
        items = synchronous::module(&items, &libraries, host.is_some())?;
    }
    if args[0] == "emit-module" || args[0] == "emit-sync" || args[0] == "emit-header" {
        if libraries.external || !libraries.packages.is_empty() {
            return Err("emitted modules support standard and Lantern imports only".into());
        }
        if source_map {
            if let Some(map) = &mut libraries.origins {
                map.write_map(&items)?;
            }
        }
        // Cargo tracks generated modules by mtime. Rebuilding the seed with an
        // unchanged translation should leave its SDK consumers fresh.
        if output.symlink_metadata().is_ok_and(|m| m.is_file() && m.len() == items.len() as u64)
            && fs::read(output).is_ok_and(|old| old == items.as_bytes())
        {
            return Ok(());
        }
        return fs::write(output, items).map_err(|e| e.to_string());
    }
    let exe = driver_path()?;
    let lib = exe.parent().ok_or("missing compiler directory")?;
    #[cfg(portable_sdk)]
    {
        if libraries.external {
            return Err("use rust requires Cargo interop, unavailable in the portable SDK".into());
        }
        for (module, _) in STANDARD_MODULES {
            if libraries.standard.contains(*module) && !targets::supports(module) {
                return Err(format!("std {module} is unavailable in the portable SDK"));
            }
        }
    }
    let bundled = lib.join("backend");
    #[cfg(rv_scanner)]
    let shared = scanner::rv_shared_sdk(
        cfg!(target_os = "linux"), cfg!(portable_sdk), libraries.external,
        libraries.uses_standard_library(StandardLibrary::Parquet),
        || bundled.join("lib/librustv_sdk.so").is_file(),
    );
    #[cfg(not(rv_scanner))]
    let shared = cfg!(target_os = "linux") && !cfg!(portable_sdk) && !libraries.external
        && libraries.uses_standard_library(StandardLibrary::Parquet)
        && bundled.join("lib/librustv_sdk.so").is_file();
    let local_engine = || {
        let visual = lantern_target(lib, "lantern-engine");
        let installed = visual.join("librustv_visual.rlib").is_file();
        #[cfg(portable_sdk)]
        let installed = installed && options.local_engine();
        installed
    };
    #[cfg(rv_scanner)]
    let visual = scanner::rv_visual_link(
        libraries.lantern, libraries.game_loop, synchronous, checking,
        libraries.test_harness, cfg!(portable_sdk), local_engine,
        |name| lib.join(name).is_file(),
    )?;
    #[cfg(rv_scanner)]
    let (with_engine, interface) = (visual.p_engine, visual.p_interface.as_deref());
    // Stage zero must choose the same target before RustV can compile itself.
    #[cfg(not(rv_scanner))]
    let (with_engine, interface) = {
        let with_engine = !synchronous && libraries.lantern && local_engine();
        let interface = match (libraries.lantern && !with_engine, checking, libraries.test_harness) {
            (true, true, _) => Some("librustv_visual_check.rmeta"),
            (true, _, true) => Some("librustv_visual_check.rlib"),
            _ => None,
        }.filter(|name| cfg!(portable_sdk) || lib.join(name).is_file());
        if libraries.game_loop && libraries.lantern && !with_engine && interface.is_none() {
            return Err("lantern.run and lantern.sketch need the Lantern SDK. Check this compiler with rustv1 --lantern. A portable release kit can install the engine with rustv sdk add lantern. You can also use the HTML playground.".into());
        }
        (with_engine, interface)
    };
    let (mut code, helper, standalone) = libraries.native_headers(module_only, shared, with_engine || interface.is_some());
    // The standalone kit has the workers but only a subset of the modules.
    // Diagnose missing services before passing any input to rustc.
    #[cfg(rv_scanner)]
    scanner::rv_check_native_kit(standalone, native, host.is_some(), || {
        lib.join("standalone.modules").is_file()
    })?;
    #[cfg(not(rv_scanner))]
    if !standalone && !native && host.is_none() && lib.join("standalone.modules").is_file() {
        return Err("this program requires the full RustV SDK. Run make compiler and use build/rustv. The standalone SDK supports local commands, tests and installed SDK packages.".into());
    }
    code.push_str(&items);
    code.push_str(&helper);
    if let Some(runner) = harness {
        code.push_str(&runner.code);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(coverage) = libraries.coverage.take() {
            coverage.runtime(&mut code);
            runner.coverage = Some(coverage);
        }
    } else {
        #[cfg(rv_scanner)]
        code.push_str(&scanner::rv_native_entry(module_only, with_engine));
        #[cfg(not(rv_scanner))]
        seed_entry(&mut code, module_only, with_engine);
    }
    if let Some(file) = &host {
        code = synchronous::application(file, &items)?;
    } else if native {
        code = items;
    }

    if libraries.external {
        // The Cargo bridge has its own diagnostic protocol.
        libraries.origins = None;
    }
    let plan = LinkPlan {
        input, code: &code, libraries: &libraries,
        #[cfg(portable_sdk)]
        portable: &options,
        partition: sources.len() > 1,
        incremental: cache_dir,
        checking,
        optimize,
        native,
        host: host.is_some(),
        host_tests,
        game_entry: None,
        shared,
        with_engine,
        interface,
    };
    #[cfg(portable_sdk)]
    options.build(lib, output, &sources, &plan, |library, target, staged| {
        link(&plan, library, staged, target)
    })?;
    #[cfg(not(portable_sdk))]
    link(&plan, lib, output, distribute, #[cfg(bundled_driver)] key)?;
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(page) = page {
        return page.publish();
    }
    Ok(())
}

// One translation and one snapshot of the embedded data for every backend.
struct LinkPlan<'a> {
    #[cfg(portable_sdk)]
    portable: &'a targets::Options,
    input: &'a Path,
    code: &'a str,
    libraries: &'a Libraries,
    partition: bool,
    incremental: Option<&'a Path>,
    checking: bool,
    optimize: bool,
    native: bool,
    host: bool,
    host_tests: bool,
    game_entry: Option<&'a Path>,
    shared: bool,
    with_engine: bool,
    interface: Option<&'a str>,
}

fn link(
    plan: &LinkPlan<'_>,
    lib: &Path,
    output: &Path,
    #[cfg(portable_sdk)] target: &str,
    #[cfg(not(portable_sdk))] distribute: bool,
    #[cfg(bundled_driver)] key: Option<build_reuse::BuildKey>,
) -> Result<()> {
    let LinkPlan {
        #[cfg(portable_sdk)]
        portable,
        input, code, libraries, partition, checking, optimize, native, host, host_tests, game_entry,
        shared, with_engine, interface,
        #[cfg(not(target_arch = "wasm32"))]
        incremental,
        #[cfg(target_arch = "wasm32")]
        incremental: _,
    } = *plan;
    let bundled = lib.join("backend");
    #[cfg(portable_sdk)]
    let distribute = false;
    let use_bundle = !cfg!(portable_sdk) && !libraries.external && bundled.is_dir();
    // The builder may stage a package before its deployment SDK is installed.
    let mut runtime_lib = lib.to_owned();
    if use_bundle && !distribute {
        if let Some(path) = env::var_os("RUSTV_RUNTIME_SDK") {
            runtime_lib = path.into();
            if !runtime_lib.is_absolute() {
                return Err("RUSTV_RUNTIME_SDK must be an absolute deployment path".into());
            }
        }
    }
    let runtime_backend = runtime_lib.join("backend");
    #[cfg(portable_sdk)]
    let mut backend = targets::backend(Some(lib))?;
    #[cfg(not(portable_sdk))]
    let mut backend = if use_bundle {
        bundled_backend(&bundled, &runtime_backend, distribute)?
    } else {
        Command::new("rustc")
    };
    #[cfg(portable_sdk)]
    {
        // Keep the driver native, even when the SDK's libraries are for another target.
        backend.arg("--target").arg(target);
        let name = target.replace('-', "_").to_ascii_uppercase();
        let mut linker = env::var_os(format!("CARGO_TARGET_{name}_LINKER"));
        if linker.is_none() && !platform_runtime::configure(&mut backend, lib, target)? {
            let local = lib.join(format!("{target}-cc{}", env::consts::EXE_SUFFIX));
            linker = local.is_file().then(|| local.into_os_string());
        }
        if let Some(linker) = linker {
            let mut option = std::ffi::OsString::from("linker=");
            option.push(linker);
            backend.arg("-C").arg(option);
        }
    }
    #[cfg(rv_scanner)]
    {
        #[cfg(portable_sdk)]
        let msvc = target.ends_with("-windows-msvc");
        #[cfg(not(portable_sdk))]
        let msvc = cfg!(target_env = "msvc");
        let mode = scanner::rv_BackendMode {
            p_optimize: optimize, p_native: native, p_host: host, p_external: libraries.external,
            p_msvc: msvc, p_portable: cfg!(portable_sdk), p_partition: partition,
        };
        let flags = scanner::rv_backend_flags(
            mode,
            || std::thread::available_parallelism().map_or(1, |n| n.get() as u64),
            || fs::read_to_string(lib.join("sdk.version")).unwrap_or_default(),
        );
        backend.args(flags.into_vec());
    }
    #[cfg(not(rv_scanner))]
    {
        #[cfg(portable_sdk)]
        if host && fs::read_to_string(lib.join("sdk.version"))
            .is_ok_and(|version| version.lines().any(|line| line == "data-libs"))
        {
            backend.args(["--cfg", "rustv_data"]);
        }
        if optimize || native {
            // Keep integer overflow behavior independent of the optimizer.
            backend.args(["-Copt-level=3", "-Coverflow-checks=yes"]);
        }
        if optimize && !native && !host && !libraries.external {
            // An SDK can bring in large debug sections from its host standard
            // library. Keep symbols for backtraces in optimized applications.
            backend.arg("-Cstrip=debuginfo");
            #[cfg(portable_sdk)]
            let msvc = target.ends_with("-windows-msvc");
            #[cfg(not(portable_sdk))]
            let msvc = cfg!(target_env = "msvc");
            if msvc {
                // Replace the PE linker timestamp with a content-based value.
                backend.arg("-Clink-arg=/Brepro");
            }
        }
        // Multi-file applications have independent modules for rustc to check.
        // The SDK records support for parallel frontend queries when it is built.
        if partition && !libraries.external {
            let workers = std::thread::available_parallelism().map_or(1, usize::from).min(8);
            if workers > 1 && fs::read_to_string(lib.join("sdk.version"))
                .is_ok_and(|version| version.lines().any(|line| line == "parallel-frontend"))
            {
                backend.arg(format!("-Zthreads={workers}"));
            }
        }
    }
    #[cfg(portable_sdk)]
    if portable.rust_host.is_some() {
        return portable.link_rust_host(backend, input, lib, target, code, output);
    }
    if native {
        backend.args(["--crate-type=staticlib", "-Cpanic=abort", "-Ccodegen-units=1",
                      "-Clto=fat", "-Crelocation-model=pic"]);
    } else if host && (game_entry.is_none() || libraries.lantern) {
        synchronous::link(&mut backend, lib, host_tests)?;
    } else if shared {
        let mut library = std::ffi::OsString::from("rustv_sdk=");
        library.push(bundled.join("lib/librustv_sdk.so"));
        backend.arg("--extern").arg(library).arg("-Cprefer-dynamic");
        if !distribute {
            for path in [
                runtime_backend.join("lib"),
                runtime_backend.join("lib/rustlib/x86_64-unknown-linux-gnu/lib"),
            ] {
                let mut flag = std::ffi::OsString::from("link-arg=-rpath=");
                flag.push(path);
                backend.arg("-C").arg(flag);
            }
        }
    } else {
        // Native entry points import SDK symbols directly and do not have
        // a portable import list. Link the two libraries common to all kits.
        if host {
            backend.args(["--cfg", "rustv_host"]);
            if host_tests {
                backend.arg("--test");
            }
        }
        #[cfg(rv_scanner)]
        for (name, file, deps) in scanner::rv_native_archives(
            host || libraries.uses_standard_library(StandardLibrary::Modules),
            libraries.uses_standard_library(StandardLibrary::Audio),
            libraries.uses_standard_library(StandardLibrary::Parquet),
            libraries.lantern, cfg!(portable_sdk), libraries.standard.contains("http"),
        ).into_vec() {
            let mut arg = std::ffi::OsString::from(format!("{name}="));
            arg.push(lib.join(file));
            backend.arg("--extern").arg(arg);
            if let Some(directory) = deps {
                backend.arg("-L").arg(lib.join(directory));
            }
        }
        #[cfg(not(rv_scanner))]
        for name in [
            "rustv_std",
            "rustv_modules",
            "rustv_audio",
            "rustv_parquet",
            "rustv_lantern",
        ] {
            if name == "rustv_parquet"
                && !libraries.uses_standard_library(StandardLibrary::Parquet)
            {
                continue;
            }
            if name == "rustv_audio" && !libraries.uses_standard_library(StandardLibrary::Audio) {
                continue;
            }
            if name == "rustv_modules" && !host
                && !libraries.uses_standard_library(StandardLibrary::Modules)
            {
                continue;
            }
            if name == "rustv_lantern" && !libraries.lantern {
                continue;
            }
            let mut arg = std::ffi::OsString::from(format!("{name}="));
            #[cfg(portable_sdk)]
            if name == "rustv_modules" && libraries.standard.contains("http") {
                let http = lib.join("components/http");
                arg.push(http.join("librustv_http.rlib"));
                backend.arg("--extern").arg(arg).arg("-L").arg(http.join("deps"));
                continue;
            }
            arg.push(lib.join(format!("lib{name}.rlib")));
            backend.arg("--extern").arg(arg);
        }
    }
    if with_engine || interface.is_some() {
        let mut library = std::ffi::OsString::from("rustv_visual=");
        if let Some(name) = interface {
            library.push(lib.join(name));
        } else {
            let visual = lantern_target(lib, "lantern-engine");
            library.push(visual.join("librustv_visual.rlib"));
            backend.arg("-L").arg(&visual);
        }
        backend.arg("--extern").arg(library);
    }
    for package in &libraries.packages {
        let file = lib.join("packages").join(format!("lib{package}.rlib"));
        if !file.is_file() {
            return Err(format!(
                "package {package} is missing from the installed SDK"
            ));
        }
        let mut arg = std::ffi::OsString::from(format!("{package}="));
        arg.push(file);
        backend.arg("--extern").arg(arg);
    }
    #[cfg(not(target_arch = "wasm32"))]
    let mut generated = None;
    if checking {
        backend.arg("--emit=metadata");
    }
    #[cfg(not(target_arch = "wasm32"))]
    if !native && !libraries.external {
        if let Some(directory) = incremental {
            #[cfg(portable_sdk)]
            let directory = &directory.join(target);
            if !host {
                generated = incremental::application(&mut backend, directory, plan, output)?;
            } else {
                let mut flag = std::ffi::OsString::from("incremental=");
                flag.push(directory);
                backend.arg("-C").arg(flag);
            }
        }
    }
    backend
        .arg("-L")
        .arg(lib)
        .arg("-L")
        .arg(lib.join("stdlib-deps"));
    // A partial linker write must not replace a working executable. The staged
    // path stays stable so rustc can reuse its target-local incremental data.
    #[cfg(bundled_driver)]
    let stage_without_key = !checking
        && (host || native || incremental.is_some())
        && build_reuse::replaceable_output(output);
    #[cfg(bundled_driver)]
    let stage = if use_bundle && (key.is_some() || stage_without_key) {
        let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        Some(launch::Work::stage(parent, incremental.map(|_| output))?)
    } else { None };
    #[cfg(bundled_driver)]
    let staged_output = stage.as_ref().and_then(|dir| output.file_name().map(|name| dir.0.join(name)));
    #[cfg(bundled_driver)]
    let backend_output = staged_output.as_deref().unwrap_or(output);
    #[cfg(not(bundled_driver))]
    let backend_output = output;
    #[cfg(not(target_arch = "wasm32"))]
    let source = game_entry.or_else(|| generated.as_ref().map(|file| file.0.as_path()));
    #[cfg(target_arch = "wasm32")]
    let source: Option<&Path> = game_entry;
    if libraries.external {
        let mut cargo = Command::new(if cfg!(windows) { "python" } else { "python3" });
        cargo.arg(lib.join("cargo_build.py")).arg(input).arg(output);
        cargo.args(backend.get_args());
        backend = cargo;
    } else {
        backend
            .args([
                if host || native { "--edition=2024" } else { "--edition=2021" },
                "--crate-name",
                if native { "rustv_lib" } else { "rustv_app" },
                "-A",
                "unused",
                "-A",
                "nonstandard_style",
            ])
            .arg(source.unwrap_or(Path::new("-")))
            .arg("-o")
            .arg(backend_output);
    }
    backend.env("RUSTV_BUILD_SDK", runtime_lib);
    #[cfg(not(target_arch = "wasm32"))]
    let _asset_dir = if libraries.assets.is_empty() {
        None
    } else {
        let dir = launch::Work::new(&std::env::temp_dir())?;
        libraries.assets.stage(&dir.0, &mut backend)?;
        Some(dir)
    };
    let success = if let Some(origins) = &libraries.origins {
        origins.compile(&mut backend, code, source.map(|_| Path::new("rustv/app.rs")))?
    } else if source.is_some() {
        backend.status().map_err(|e| e.to_string())?.success()
    } else {
        let mut child = backend.stdin(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        let sent = child.stdin.take().unwrap().write_all(code.as_bytes());
        let status = child.wait().map_err(|e| e.to_string())?;
        if status.success() {
            sent.map_err(|e| e.to_string())?;
        }
        status.success()
    };
    if !success {
        if !with_engine && interface.is_none() && libraries.lantern && !libraries.synchronous {
            eprintln!("This SDK includes Lantern core. For windows and sound, use rustv1 from the Lantern SDK. Check with rustv1 --lantern.");
        }
        return Err(if checking { "type check failed" } else { "native compilation failed" }.into());
    }
    #[cfg(bundled_driver)]
    if let Some(staged) = staged_output {
        // Incremental builds seed rustc's cache even without a freshness receipt.
        if let Some(key) = key {
            let _ = key.record(&staged);
        }
        fs::rename(staged, output).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("rustv: {error}");
        std::process::exit(1);
    }
}

#[cfg(rv_scanner)]
#[allow(unused, nonstandard_style)]
mod scanner {
    // The compiler components cannot suspend. Compile the whole set as
    // one synchronous RustV module in the scope containing these adapters.
    include!(env!("RUSTV_SCANNER_RS"));

    #[cfg(all(rv_prebuilt, not(target_arch = "wasm32")))]
    mod manifest {
        mod host {
            pub fn rv_index_limit() -> u64 { usize::MAX as u64 }
            pub fn rv_number_text(value: f64) -> String { value.to_string() }
        }
        include!(env!("RUSTV_MANIFEST_RS"));
    }

    // Keep the parser's table positions instead of converting through JSON.
    // Quoted strings, dates and booleans must stay distinct in the schema.
    #[cfg(all(rv_prebuilt, not(target_arch = "wasm32")))]
    fn manifest_nodes(data: String) -> Result<rv_ManifestTree, String> {
        use manifest::rustv as toml;
        use rv_ManifestKind as Kind;
        let document = toml::rv_document(data)?;
        let nodes = document.p_nodes.into_vec().into_iter().map(|node| {
            let kind = match node.p_kind {
                toml::c_TABLE | toml::c_IMPLICIT | toml::c_DOTTED | toml::c_INLINE | toml::c_INNER => Kind::v_Table,
                toml::c_ARRAY | toml::c_SERIES => Kind::v_Array,
                toml::c_STRING => Kind::v_StringValue,
                toml::c_LITERAL if matches!(node.p_value.as_str(), "true" | "false") => Kind::v_Boolean,
                _ => Kind::v_Other,
            };
            rv_ManifestNode(node.p_parent, node.p_key, kind, node.p_value)
        }).collect();
        rv_manifest_tree(RvList::new(nodes))
    }

    // Validate the caller's alias and the complete edited project before
    // publishing any staged files. The seed uses the same RustV editor.
    #[cfg(rv_prebuilt)]
    pub(super) fn attach_dependency(
        data: &[u8],
        name: &std::ffi::OsStr,
        target: String,
        replace: bool,
    ) -> Result<String, String> {
        let name = name.to_str().ok_or("expected UTF-8 archive option")?.to_owned();
        if !rv__manifest_name(name.clone()) {
            return Err("invalid dependency key".into());
        }
        let source = std::str::from_utf8(data).map_err(|e| e.to_string())?.to_owned();
        let edited = manifest::rustv::rv_attach_dependency(source, name, target, replace)?;
        manifest_fields(edited.clone(), false)?;
        Ok(edited)
    }

    #[cfg(rv_prebuilt)]
    pub(super) fn archived_manifest(data: String) -> Result<(), String> {
        let tree = manifest_nodes(data)?;
        rv_archived_manifest(tree, |name| format!("{name:?}"))
    }

    #[cfg(rv_prebuilt)]
    pub(super) fn manifest_fields(data: String, group: bool) -> Result<String, String> {
        let tree = manifest_nodes(data)?;
        let quote = |name: String| format!("{name:?}");
        if group { rv_program_manifest(tree, quote) } else { rv_project_manifest(tree, quote) }
    }

    // The source has one owner between scans. Share its original vector
    // with RustV during the walk and restore it before reading any result.
    pub(super) fn with_words<T>(words: &mut Vec<String>, read: impl FnOnce(RvList<String>) -> T) -> T {
        let source = RvList::new(std::mem::take(words));
        let answer = read(source.clone());
        *words = source.into_vec();
        answer
    }

    pub(super) fn closure_input(name: &str, known: String, fields: Vec<String>, synchronous: bool) -> String {
        rv_closure_input(name.to_owned(), known, RvList::new(fields), synchronous)
    }

    pub(super) fn closure_signature(patterns: Vec<String>, inputs: Vec<String>, tupled: bool) -> String {
        rv_closure_signature(RvList::new(patterns), RvList::new(inputs), tupled)
    }

    pub(super) fn reference_arguments(
        count: usize, slots: &[super::signatures::CallbackSlot], synchronous: bool, stored: bool,
    ) -> (Vec<String>, Vec<String>, Vec<String>) {
        let slots = slots.iter().map(|s| (s.position as u64, s.arity as u64, s.writable)).collect();
        let (params, args, inputs) = rv_reference_arguments(count as u64, RvList::new(slots), synchronous, stored);
        (params.into_vec(), args.into_vec(), inputs.into_vec())
    }

    pub(super) fn cleanup_plan(exit: &super::ir::Exit, active: Arc<Vec<u64>>) -> super::ir::ExitPlan {
        let plan = rv_cleanup_plan(exit.kind, RvList(active), exit.block as u64, exit.iteration as u64,
            exit.attempt as u64, exit.value.is_some());
        super::ir::ExitPlan { actions: plan.p_actions.into_vec(), preserve: plan.p_preserve }
    }

    pub(super) fn length_argument_end(words: Arc<Vec<String>>, start: usize) -> usize {
        rv_length_argument_end(RvList(words), start as u64) as usize
    }

    pub(super) fn array_lengths(words: &mut Vec<String>) -> Vec<(usize, usize)> {
        let lengths = with_words(words, rv_array_lengths);
        lengths.0.iter().map(|&(start, end)| (start as usize, end as usize)).collect()
    }

    fn known_kind(name: &str) -> Option<rv_TypeKind> {
        use rv_TypeKind as Kind;
        Some(match name {
            "?" => Kind::v_Variable,
            "bytes" => Kind::v_Bytes,
            "list" => Kind::v_List,
            "array" => Kind::v_Array,
            "text" => Kind::v_Text,
            "set" => Kind::v_Set,
            "map" => Kind::v_Map,
            "map_key_view" => Kind::v_Keys,
            "map_value_view" => Kind::v_Values,
            "iter.Iter" => Kind::v_Iterator(0),
            "tuple" => Kind::v_Tuple,
            "option" => Kind::v_Option,
            "result" => Kind::v_Result,
            "fn" => Kind::v_Function,
            view => Kind::v_Iterator(super::inference::view_index(view)? as u64 + 1),
        })
    }

    fn projection(access: super::inference::Projection) -> rv_Projection {
        use super::inference::Projection;
        match access {
            Projection::Direct => rv_Projection::v_Direct,
            Projection::Item(id) => rv_Projection::v_Item(id),
            Projection::IterIndex(index) => rv_Projection::v_IterIndex(index),
            Projection::IterValue(byte, ch) => rv_Projection::v_IterValue(byte, ch),
            Projection::Tuple(index) => rv_Projection::v_Tuple(index as u64),
            Projection::Payload => rv_Projection::v_Payload,
            Projection::Error => rv_Projection::v_Error,
            Projection::Input(index) => rv_Projection::v_Input(index as u64),
            Projection::Output => rv_Projection::v_Output,
        }
    }

    pub(super) fn select_type(
        access: super::inference::Projection,
        source: &super::inference::Term<'_>,
    ) -> u64 {
        let Some(kind) = known_kind(source.name) else { return super::inference::UNKNOWN };
        rv_select_projection(kind, source.args.len() as u64, projection(access), |index| {
            source.args[index as usize]
        })
    }

    pub(super) fn solve_types(terms: &super::inference::Terms, edges: &[super::inference::Edge])
        -> super::inference::Solution
    {
        use rv_TypeKind as Kind;
        // Intern only names without a dedicated projection or binding rule.
        let mut names = std::collections::HashMap::new();
        let nodes = RvList::new(terms.ranges().map(|(name, args)| rv_TypeTerm {
            p_kind: known_kind(name).unwrap_or_else(|| {
                let next = names.len() as u64;
                Kind::v_Named(*names.entry(name).or_insert(next))
            }),
            p_start: args.start as u64,
            p_arity: args.len() as u64,
        }).collect());
        let edges = RvList::new(edges.iter().map(|edge| rv_TypeEdge {
            p_expected: edge.expected,
            p_actual: edge.actual,
            p_access: projection(edge.access),
        }).collect());
        let result = rv_infer_types(nodes, RvList(terms.arguments.clone()), edges);
        super::inference::Solution {
            links: Arc::unwrap_or_clone(result.p_links.0),
            waiting: Arc::unwrap_or_clone(result.p_waiting.0),
            conflicts: result.p_conflicts.0.iter().map(|c| {
                (c.p_edge as usize, c.p_expected, c.p_actual)
            }).collect(),
        }
    }

    pub(super) fn flow_fallthrough(actions: Vec<rv_FlowAction>) -> Vec<u64> {
        Arc::unwrap_or_clone(rv_flow_fallthrough(RvList::new(actions)).0)
    }

    pub(super) fn inherited_bounds(parents: Vec<Vec<usize>>, masks: Vec<u64>) -> (Vec<u64>, Vec<usize>) {
        let rows = parents.into_iter().map(|row| {
            RvList::new(row.into_iter().map(|n| n as u64).collect())
        }).collect();
        let (facts, cycle) = rv_inherited_bounds(RvList::new(rows), RvList::new(masks));
        (facts.into_vec(), cycle.0.iter().map(|&n| n as usize).collect())
    }

    pub(super) fn solve_layout(count: usize, slots: usize, rules: Vec<super::semantic_types::layout::Rule>)
        -> (Vec<usize>, Vec<bool>)
    {
        let rules = rules.into_iter().map(|rule| rv_LayoutRule {
            p_owner: rule.owner as u64, p_target: rule.target as u64,
            p_needs: RvList::new(rule.needs.into_iter().map(|n| n as u64).collect()),
        }).collect();
        let result = rv_solve_layout(count as u64, slots as u64, RvList::new(rules));
        (result.p_cycle.0.iter().map(|&n| n as usize).collect(), Arc::unwrap_or_clone(result.p_active.0))
    }

    pub(super) fn callback_edges(
        words: &Arc<Vec<String>>, body: usize, lookup: impl Fn(usize) -> Option<u64>,
    ) -> Vec<u64> {
        rv_callback_edges(RvList(words.clone()), body as u64, |i| lookup(i as usize)).into_vec()
    }

    pub(super) fn callback_cycles(edges: Vec<Vec<u64>>) -> Vec<bool> {
        rv_callback_cycles(RvList::new(edges.into_iter().map(RvList::new).collect())).into_vec()
    }
    pub(super) fn call_body(
        words: &Arc<Vec<String>>,
        start: usize,
        scalar: bool,
        lookup: impl Fn(usize) -> Option<u64>,
    ) -> super::calls::Body {
        let body = rv_call_body(RvList(words.clone()), start as u64, scalar, |i| lookup(i as usize));
        super::calls::Body {
            size: body.p_size,
            callees: body.p_callees.into_vec(),
            scalar: body.p_scalar,
        }
    }

    pub(super) fn direct_calls(bodies: Vec<super::calls::Body>) -> Vec<(u64, bool)> {
        let bodies = bodies.into_iter().map(|body| rv_CallBody {
            p_size: body.size,
            p_callees: RvList::new(body.callees),
            p_scalar: body.scalar,
        }).collect();
        Arc::unwrap_or_clone(rv_direct_calls(RvList::new(bodies)).0)
    }

    pub(super) fn select_method(known: bool, associated: bool, choices: Vec<super::methods::Candidate>)
        -> super::methods::Choice
    {
        use super::methods::Choice;
        let choices = RvList::new(choices.into_iter().map(|item| rv_MethodCandidate {
            p_matches: item.matches,
            p_contract: item.contract,
            p_visible: item.visible,
            p_equivalent: item.equivalent,
            p_associated: item.associated,
        }).collect());
        match rv_select_method(known, associated, choices) {
            rv_MethodChoice::v_Use(i) => Choice::Use(i as usize),
            rv_MethodChoice::v_Hidden(i) => Choice::Hidden(i as usize),
            rv_MethodChoice::v_WrongReceiver(i) => Choice::WrongReceiver(i as usize),
            rv_MethodChoice::v_Ambiguous => Choice::Ambiguous,
            rv_MethodChoice::v_Missing => Choice::Missing,
        }
    }

    pub(super) fn bound_proof(bound: &str, needed: &str) -> super::obligations::Proof {
        use super::obligations::Proof;
        match rv_bound_proof(bound.to_owned(), needed.to_owned()) {
            rv_BoundProof::v_Implied => Proof::Implied,
            rv_BoundProof::v_Conflict => Proof::Conflict,
            rv_BoundProof::v_Missing => Proof::Missing,
        }
    }

    pub(super) fn parameter_problem(name: &str, declared: &[String], needed: &str) -> Option<String> {
        let problem = rv_parameter_problem(name.to_owned(), RvList::new(declared.to_vec()), needed.to_owned());
        (!problem.is_empty()).then_some(problem)
    }

    pub(super) fn bound_rule(name: &str, bound: &str, declared: bool, implemented: bool) -> super::obligations::Rule {
        use super::obligations::Rule;
        match rv_bound_rule(name.into(), bound.into(), declared, implemented) {
            rv_BoundRule::v_Accept => Rule::Accept,
            rv_BoundRule::v_Elements => Rule::Elements,
            rv_BoundRule::v_Reject(message) => Rule::Reject(message),
        }
    }

    pub(super) fn check_associated(
        name: &str, required: Vec<String>, supplied: Vec<String>,
    ) -> Option<(usize, String)> {
        let issue = rv_check_associated(name.into(), RvList::new(required), RvList::new(supplied));
        (!issue.p_message.is_empty()).then_some((issue.p_index as usize, issue.p_message))
    }

    pub(super) fn check_contract(
        name: &str,
        required: &[super::constraints::Requirement],
        provided: &[super::constraints::Requirement],
    ) -> Option<(usize, String)> {
        let convert = |members: &[super::constraints::Requirement]| {
            RvList::new(members.iter().map(|m| rv_Requirement {
                p_name: m.name.clone(),
                p_labels: RvList::new(m.labels.clone()),
                p_defaulted: m.defaulted,
            }).collect())
        };
        let issue = rv_check_contract(name.to_owned(), convert(required), convert(provided));
        (!issue.p_message.is_empty()).then_some((issue.p_index as usize, issue.p_message))
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn flow_warnings(words: &[String]) -> Vec<(usize, u8)> {
        let warnings = rv_flow_warnings(RvList::new(words.to_vec()));
        warnings.0.iter().map(|&(pos, kind)| (pos as usize, kind as u8)).collect()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn definition_ranges(words: &[&str]) -> Vec<(usize, usize)> {
        let words = RvList::new(words.iter().map(|w| (*w).to_owned()).collect());
        rv_definition_ranges(words).0.iter().map(|&(a, b)| (a as usize, b as usize)).collect()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn dependent_bodies(callers: Vec<Vec<usize>>, changes: Vec<usize>) -> Vec<bool> {
        let ids = |v: Vec<usize>| RvList::new(v.into_iter().map(|i| i as u64).collect());
        rv_dependent_bodies(RvList::new(callers.into_iter().map(ids).collect()), ids(changes)).into_vec()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn recovery_plan(words: &mut Vec<String>, open: usize, close: usize, at: usize, missing: bool) -> rv_Recovery {
        with_words(words, |source| rv_recovery_plan(source, open as u64, close as u64, at as u64, missing))
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(super) fn function_bodies(words: &mut Vec<String>, openings: Vec<usize>) -> Vec<super::frontend::Body> {
        let positions = RvList::new(openings.into_iter().map(|i| i as u64).collect());
        let bodies = with_words(words, |source| rv_function_bodies(source, positions));
        bodies.0.iter().map(|body| super::frontend::Body {
            open: body.p_opening as usize,
            close: body.p_closing as usize,
            external: body.p_external_input,
        }).collect()
    }

    pub(super) fn source_symbols(words: &mut Vec<String>) -> Vec<super::symbols::Symbol> {
        let symbols = with_words(words, rv_source_symbols);
        symbols.0.iter().map(|s| super::symbols::Symbol {
            first: s.p_first as usize,
            owner: s.p_owner as usize,
            end: s.p_end as usize,
            variants: s.p_variants.0.iter().map(|v| super::symbols::Variant {
                name: v.p_name as usize,
                close: v.p_close as usize,
            }).collect(),
        }).collect()
    }

    // Borrow the immutable token stream across nested parser callbacks.
    pub fn shared_tokens(words: Arc<Vec<String>>) -> RvList<String> {
        RvList(words)
    }

    pub fn pattern_head(words: Arc<Vec<String>>, pos: usize, depth: usize,
                        constant: bool, imported: bool, library: bool) -> (rv_PatternHead, usize) {
        let parsed = rv_parse_pattern_head(RvList(words), pos as u64, depth as u64,
                                                    constant, imported, library);
        (parsed.p_form, parsed.p_next as usize)
    }

    pub fn pattern_path(words: Arc<Vec<String>>, pos: usize) -> (rv_PatternPath, usize) {
        let parsed = rv_parse_pattern_path(RvList(words), pos as u64);
        (parsed.p_form, parsed.p_next as usize)
    }

    pub fn callback_once(words: Arc<Vec<String>>, body: usize, at: usize, name: &str) -> bool {
        rv_callback_once(RvList(words), body as u64, at as u64, name.to_owned())
    }

    pub fn callback_value(
        words: Arc<Vec<String>>, first: usize, local: bool, declared: bool, factory: bool,
    ) -> bool {
        rv_callback_value(RvList(words), first as u64, local, declared, factory)
    }

    pub fn rebind_argument(words: Arc<Vec<String>>, first: usize) -> Option<usize> {
        let pos = rv_rebind_argument(RvList(words), first as u64) as usize;
        (pos != 0).then_some(pos)
    }

    pub fn comparison(words: Arc<Vec<String>>, start: usize, end: usize, bound: impl Fn(usize) -> bool) -> bool {
        rv_read_comparison(RvList(words), start as u64, end as u64, |index| bound(index as usize))
    }

    pub fn local_list(words: Arc<Vec<String>>, name: usize, first: usize) -> Option<usize> {
        let pos = rv_local_list(RvList(words), name as u64, first as u64) as usize;
        (pos != 0).then_some(pos)
    }

    pub fn final_match(words: Arc<Vec<String>>, first: usize) -> Option<usize> {
        let pos = rv_final_match(RvList(words), first as u64) as usize;
        (pos != 0).then_some(pos)
    }

    pub fn index_receiver(words: Arc<Vec<String>>, first: usize) -> bool {
        rv_index_receiver(RvList(words), first as u64)
    }

    pub fn append_input(
        words: Arc<Vec<String>>, root: usize, start: usize, end: usize, read: impl Fn() -> Option<String>,
    ) -> (Option<String>, bool) {
        rv_append_input(RvList(words), root as u64, start as u64, end as u64, read)
    }

    pub fn counter_update(
        words: Arc<Vec<String>>, first: usize, instrumented: bool,
        same_integer: impl Fn(String, String) -> bool,
    ) -> bool {
        rv_counter_update(RvList(words), first as u64, instrumented, same_integer)
    }

    pub fn subscript_value(
        words: Arc<Vec<String>>, first: usize, open: usize, close: usize, input: rv_IndexInput,
        comparison: impl Fn() -> bool, stable: impl Fn() -> Option<String>,
    ) -> (String, bool) {
        rv_subscript_value(RvList(words), first as u64, open as u64, close as u64, input, comparison, stable)
    }

    pub fn final_input(words: Arc<Vec<String>>, first: usize, block: usize) -> Option<usize> {
        let pos = rv_final_input(RvList(words), first as u64, block as u64) as usize;
        (pos != 0).then_some(pos)
    }

    pub fn final_read(
        words: Arc<Vec<String>>, first: usize, end: usize, block: usize, declared: usize,
    ) -> bool {
        rv_final_read(RvList(words), first as u64, end as u64, block as u64, declared as u64)
    }

    pub fn return_end(
        words: Arc<Vec<String>>, start: usize, explicit: bool, imported: impl Fn(&str) -> bool,
    ) -> usize {
        rv_return_end(RvList(words), start as u64, explicit, |name| imported(&name)) as usize
    }

    pub fn statement(words: Arc<Vec<String>>, pos: usize, in_loop: bool) -> (rv_Statement, usize) {
        let parsed = rv_parse_statement(RvList(words), pos as u64, in_loop);
        (parsed.p_form, parsed.p_next as usize)
    }

    pub fn primary(words: Arc<Vec<String>>, pos: usize, bound: bool, external: bool,
                   synchronous: bool) -> (rv_Primary, usize) {
        let parsed = rv_parse_primary(RvList(words), pos as u64, bound, external, synchronous);
        (parsed.p_form, parsed.p_next as usize)
    }

    // File imports are fixed before the first declaration. Share the
    // RustV collection snapshots across signatures and local annotations.
    pub struct TypeImports {
        standard: RvList<String>,
        external: RvList<String>,
        aliases: RvMap<String, String>,
        synchronous: bool,
    }

    impl TypeImports {
        pub fn new(
            standard: &std::collections::HashSet<String>,
            external: &std::collections::HashSet<String>,
            aliases: &std::collections::BTreeMap<String, String>,
            synchronous: bool,
        ) -> Self {
            Self {
                standard: RvList::new(standard.iter().cloned().collect()),
                external: RvList::new(external.iter().cloned().collect()),
                aliases: RvMap::from(aliases.clone()),
                synchronous,
            }
        }
    }

    pub fn trait_bounds(
        words: Arc<Vec<String>>, start: usize, name: &str, freestanding: bool, traits: Vec<String>,
    ) -> (usize, super::Result<String>) {
        let parsed = rv_parse_bounds(RvList(words), start as u64, name.to_owned(), freestanding, RvList::new(traits));
        let result = if parsed.p_error.is_empty() { Ok(parsed.p_code) } else { Err(parsed.p_error) };
        (parsed.p_next as usize, result)
    }

    pub fn parse_type(
        words: Arc<Vec<String>>,
        start: usize,
        imports: &TypeImports,
        infer: bool,
    ) -> (usize, super::Result<String>) {
        let parsed = rv_parse_type(
            RvList(words),
            start as u64,
            imports.standard.clone(),
            imports.external.clone(),
            imports.aliases.clone(),
            imports.synchronous,
            infer,
            0,
        );
        let result = if parsed.p_error.is_empty() {
            Ok(parsed.p_code)
        } else {
            Err(parsed.p_error)
        };
        (parsed.p_next as usize, result)
    }

    pub fn parse_type_arguments(
        words: Arc<Vec<String>>,
        start: usize,
        imports: &TypeImports,
    ) -> (usize, super::Result<Vec<String>>) {
        let parsed = rv_parse_type_arguments(
            RvList(words), start as u64,
            imports.standard.clone(), imports.external.clone(), imports.aliases.clone(), imports.synchronous,
        );
        let result = if parsed.p_error.is_empty() {
            Ok(Arc::unwrap_or_clone(parsed.p_types.0))
        } else { Err(parsed.p_error) };
        (parsed.p_next as usize, result)
    }

    pub fn reserved_name(name: &str) -> bool {
        rv_reserved_name(name.to_owned())
    }

    pub fn reserved_type(name: &str) -> bool {
        rv_reserved_type(name.to_owned())
    }

    pub fn parse_type_parameters(
        words: Arc<Vec<String>>, start: usize, owner: &str, freestanding: bool, has_json: bool, has_csv: bool,
        traits: Vec<String>,
    ) -> (usize, super::Result<(Vec<String>, Vec<String>)>) {
        let parsed = rv_parse_type_parameters(
            RvList(words), start as u64, owner.to_owned(), freestanding, has_json, has_csv, RvList::new(traits),
        );
        let result = if parsed.p_error.is_empty() {
            Ok((Arc::unwrap_or_clone(parsed.p_names.0), Arc::unwrap_or_clone(parsed.p_bounds.0)))
        } else { Err(parsed.p_error) };
        (parsed.p_next as usize, result)
    }

    pub fn signature_layout(words: Arc<Vec<String>>, header: std::ops::Range<usize>)
        -> super::signatures::Layout
    {
        let shape = rv_signature_layout(RvList(words), header.start as u64, header.end as u64);
        super::signatures::Layout {
            count: shape.p_count as usize,
            names: Arc::unwrap_or_clone(shape.p_names.0),
            defaults: shape.p_defaults.0.iter().map(|&n| n as usize).collect(),
            slots: shape.p_slots.0.iter()
                .map(|slot| super::signatures::CallbackSlot {
                    position: slot.p_position as usize,
                    arity: slot.p_arity as usize,
                    writable: slot.p_writable,
                })
                .collect(),
        }
    }

    pub fn parse_signature(
        words: Arc<Vec<String>>,
        start: usize,
        imports: &TypeImports,
        synchronous: bool,
        exported: bool,
    ) -> (Vec<rv_SignatureParameter>, usize, super::Result<String>) {
        let parsed = rv_parse_signature(
            RvList(words),
            start as u64,
            imports.standard.clone(),
            imports.external.clone(),
            imports.aliases.clone(),
            synchronous,
            exported,
        );
        let output = parsed.p_output;
        let result = if output.p_error.is_empty() {
            Ok(output.p_code)
        } else {
            Err(output.p_error)
        };
        (Arc::unwrap_or_clone(parsed.p_params.0), output.p_next as usize, result)
    }

    pub fn record_fields(tokens: Vec<String>) -> Option<Vec<usize>> {
        let fields = rv_record_layout(RvList::new(tokens))?;
        Some(fields.elements().map(|index| index as usize).collect())
    }

    pub fn render_record_reader(
        name: String,
        applied: String,
        names: Vec<String>,
        bounds: Vec<String>,
        columns: Vec<(String, Vec<String>, String)>,
        strict: bool,
    ) -> String {
        let fields = columns.into_iter().map(|(name, spellings, fallback)| {
            rv_RecordInput(name, RvList::new(spellings), fallback)
        }).collect();
        rv_render_record_reader(
            name, applied, RvList::new(names), RvList::new(bounds), RvList::new(fields), strict,
        )
    }

    pub fn render_csv_schema(
        name: String,
        declaration: String,
        applied: String,
        columns: Vec<(String, String, String)>,
        types: Vec<String>,
        aliases: Vec<String>,
        strict: bool,
    ) -> String {
        let fields = columns.into_iter().map(|(name, kind, fallback)| {
            rv_CsvField(name, kind, fallback)
        }).collect();
        rv_render_csv_schema(
            name, declaration, applied, RvList::new(fields),
            RvList::new(types), RvList::new(aliases), strict,
        )
    }

    pub fn render_record(
        name: String,
        attrs: String,
        synchronous: bool,
        restricted: bool,
        declaration: String,
        applied: String,
        fields: Vec<String>,
        args: Vec<String>,
        names: Vec<String>,
    ) -> String {
        rv_render_record(
            name,
            attrs,
            synchronous,
            restricted,
            declaration,
            applied,
            RvList::new(fields),
            RvList::new(args),
            RvList::new(names),
        )
    }

    pub fn tokens(source: &str, starts: &mut Vec<usize>) -> super::Result<Vec<String>> {
        let bytes: Arc<[u8]> = Arc::from(source.as_bytes());
        let spans = rv_scan_tokens(bytes);
        let mut tokens = Vec::with_capacity(spans.0.len());
        starts.reserve(spans.0.len());
        for span in spans.as_slice() {
            let start = usize::try_from(span.p_start).map_err(|_| "invalid span")?;
            starts.push(start);
            if span.p_start == span.p_end {
                match source.as_bytes().get(start) {
                    Some(b'"') => {
                        // An escape may have failed before the missing closing quote.
                        super::literals::quoted(&mut source[start + 1..].chars())?;
                        return Err("unterminated string".into());
                    }
                    Some(b'0'..=b'9') => return Err("missing fractional digits".into()),
                    Some(128..=255) => {
                        if let Some(c) = source.get(start..).and_then(|s| s.chars().next()) {
                            return Err(format!("unexpected character {c:?}"));
                        }
                    }
                    _ => {}
                }
                return Err(format!("invalid token at byte {}", span.p_end));
            }
            let end = usize::try_from(span.p_end).map_err(|_| "invalid span")?;
            let raw = source.get(start..end).ok_or("invalid token boundary")?;
            // Non-ASCII punctuation is rejected by scan_tokens. Only
            // quoted tokens may contain UTF-8 beyond their first byte.
            match *raw.as_bytes().first().ok_or("empty token")? {
                b'"' => tokens.push(super::literals::quoted(&mut raw[1..].chars())?),
                b'0'..=b'9' if super::literals::is_float(raw) => tokens.push(super::literals::float(raw)?),
                b'a'..=b'z' | b'A'..=b'Z' | b'_' | b'0'..=b'9'
                | b'(' | b')' | b'[' | b']' | b'{' | b'}' | b',' | b';' | b':' | b'.'
                | b'=' | b'+' | b'-' | b'*' | b'/' | b'%' | b'<' | b'>' | b'!' | b'&'
                | b'|' | b'^' | b'~' | b'?' => tokens.push(raw.to_owned()),
                byte => return Err(format!("unexpected character {:?}", char::from(byte))),
            }
        }
        Ok(tokens)
    }
}

#[cfg(rv_scanner)]
use self::scanner::tokens as lex;
use self::interpolation::tokens;

/// WebAssembly uses the same scanner, parser and generated Rust as rustv1.
/// Return token positions as UTF-8 byte offsets together with the lowered
/// module. The browser runtime never evaluates the generated Rust.
#[cfg(browser_frontend)]
pub(super) fn browser_module(source: &str, program: bool) -> Result<String> {
    browser_files(&[(Path::new("main.rv"), source)], program)
}

// One frontend invocation preserves cross-file declarations, constant folding,
// aliases and the original file locations used by the interpreter.
#[cfg(browser_frontend)]
pub(super) fn browser_project(data: &[u8]) -> Result<String> {
    let request = json::parse(data)?;
    let files = request.list()?;
    if !(2..=33).contains(&files.len()) { return Err("expected 2 to 33 RustV files".into()); }
    let mut sources = Vec::new();
    let mut total = 0;
    for entry in files {
        let [name, source] = entry.list()? else { return Err("expected a source name and text".into()); };
        let (name, source) = (name.text()?, source.text()?);
        total += source.len();
        if name.len() > 240 || !name.ends_with(".rv") || name.chars().any(char::is_control)
            || source.len() > 32768 || total > 131072 {
            return Err("use up to 32 KiB per RustV file and 128 KiB of source in total".into());
        }
        sources.push((Path::new(name), source));
    }
    browser_files(&sources, true)
}

#[cfg(browser_frontend)]
fn browser_files(sources: &[(&Path, &str)], program: bool) -> Result<String> {
    use std::fmt::Write as _;
    // Only the manual builder compiles embedded SDK declarations. User
    // programs and multi-file projects still reject host functions.
    let mut libraries = Libraries {
        complete_types: program,
        host_declarations: !program,
        ..Default::default()
    };
    let mut module = compile_sources(sources, &mut libraries)?;
    libraries.assets.append(&mut module, false);
    if libraries.external || !libraries.packages.is_empty() {
        return Err("main.rv:1:1: use rust and use sdk require a native installation".into());
    }
    let count: usize = libraries.browser_tokens.iter().map(|file| file.words.len()).sum();
    let mut result = format!("{count}\n");
    for (file, tokens) in libraries.browser_tokens.into_iter().enumerate() {
        let constants::Source { words, starts: offsets } = tokens;
        for (index, (offset, word)) in offsets.into_iter().zip(&words).enumerate() {
            let level = parser::infix_at(&words[index..])
                .map_or(0, |(op, _)| parser::operator_level(op));
            if sources.len() > 1 { write!(result, "{file} ").unwrap(); }
            writeln!(result, "{offset} {level} {word}").unwrap();
        }
    }
    result.push_str(&module);
    Ok(result)
}
