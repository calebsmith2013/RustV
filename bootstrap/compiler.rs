#![forbid(unsafe_code)]
mod parser;
#[cfg(portable_sdk)]
mod targets;
#[cfg(portable_sdk)]
mod portable_reuse;
#[cfg(bundled_driver)]
mod build_reuse;
use parser::Parser;
use std::env;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

type Result<T> = std::result::Result<T, String>;

#[cfg(not(rv_scanner))]
fn tokens(source: &str, starts: &mut Vec<usize>) -> Result<Vec<String>> {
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
            let mut text = String::new();
            loop {
                match chars.next().map(|(_, ch)| ch) {
                    Some('"') => break,
                    Some('\\') => text.push(match chars.next().map(|(_, ch)| ch) {
                        Some('n') => '\n',
                        Some('t') => '\t',
                        Some('r') => '\r',
                        Some('\\') => '\\',
                        Some('"') => '"',
                        _ => return Err("invalid escape".into()),
                    }),
                    Some(ch) if ch != '\n' => text.push(ch),
                    _ => return Err("unterminated string".into()),
                }
            }
            token = format!("{text:?}");
        } else if c == '0' && chars.peek().is_some_and(|(_, ch)| matches!(ch, 'b' | 'o' | 'x')) {
            while let Some((_, ch)) = chars.next_if(|(_, ch)| ch.is_ascii_alphanumeric() || *ch == '_') {
                token.push(ch);
            }
        } else if c.is_ascii_digit() {
            while let Some((_, ch)) = chars.next_if(|(_, ch)| ch.is_ascii_digit()) {
                token.push(ch);
            }
            if !source[start + token.len()..].starts_with("..")
                && chars.next_if(|&(_, ch)| ch == '.').is_some()
            {
                token.push('.');
                let first = chars
                    .next_if(|(_, ch)| ch.is_ascii_digit())
                    .ok_or("missing fractional digits")?;
                token.push(first.1);
                while let Some((_, ch)) = chars.next_if(|(_, ch)| ch.is_ascii_digit()) {
                    token.push(ch);
                }
                let mut suffix = chars.clone();
                if suffix.next().is_some_and(|(_, ch)| ch == 'f')
                    && suffix.next().is_some_and(|(_, ch)| ch == '6')
                    && suffix.next().is_some_and(|(_, ch)| ch == '4')
                {
                    token.push_str("f64");
                    chars = suffix;
                }
            }
        } else if c.is_ascii_alphabetic() || c == '_' {
            while let Some((_, ch)) =
                chars.next_if(|(_, ch)| ch.is_ascii_alphanumeric() || *ch == '_')
            {
                token.push(ch);
            }
        } else if !"()[]{},;:.=+-*/%<>!&|?".contains(c) {
            return Err(format!("unexpected character {c:?}"));
        }
        if c == '.' && chars.next_if(|&(_, ch)| ch == '.').is_some() {
            token.push('.');
            if chars.next_if(|&(_, ch)| ch == '=').is_some() {
                token.push('=');
            }
        } else if matches!(c, '&' | '|') {
            if chars.next_if(|&(_, ch)| ch == c).is_none() {
                return Err(format!("expected {c}{c}"));
            }
            token.push(c);
        } else if matches!(c, '=' | '<' | '>' | '!' | '+' | '-' | '*' | '/' | '%')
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

#[derive(Default)]
struct Libraries {
    sdk_only: bool,
    packages: std::collections::BTreeSet<String>,
    cargo_imports: std::collections::BTreeSet<String>,
    standard: std::collections::HashSet<String>,
    external: bool,
    lantern: bool,
}

fn compile_file(input: &Path, source: &str, libraries: &mut Libraries, unit: Option<usize>) -> Result<String> {
    let diagnostic = |offset: usize, message: String| {
        let prefix = &source[..offset];
        let line = 1 + prefix.bytes().filter(|&b| b == b'\n').count();
        let column = 1 + prefix.rsplit('\n').next().unwrap().chars().count();
        format!("{}:{line}:{column}: {message}", input.display())
    };
    let mut starts = Vec::new();
    let words = tokens(source, &mut starts)
        .map_err(|message| diagnostic(starts.last().copied().unwrap_or(0), message))?;
    let mut parser = Parser {
        spawned: false,
        exports: Vec::new(),
        standard: Default::default(),
        external: Default::default(),
        words: words.into(),
    };
    let parse_error = |parser: &Parser, message: String| {
        let consumed = starts.len() - parser.words.len();
        let offset = if message == "unexpected end of file" {
            source.len()
        } else {
            starts.get(consumed.saturating_sub(1)).copied().unwrap_or(0)
        };
        diagnostic(offset, message)
    };
    let mut imports_lantern = false;
    while parser.at("use") {
        parser.expect("use")?;
        let kind = parser.name().map_err(|e| parse_error(&parser, e))?;
        match kind.as_str() {
            "lantern" => {
                imports_lantern = true;
            }
            "std" | "rust" | "sdk" => {
                let module = parser.name().map_err(|e| parse_error(&parser, e))?;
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
                    if ![
                        "text", "json", "math", "toml", "csv", "url", "http", "xml", "glob", "wav", "log", "time",
                        "parquet", "git", "io", "desktop", "vault", "service", "process", "lfs", "document", "archive", "bytes", "fs", "env", "task",
                        "encoding", "random", "audio", "error", "regex", "syntax",
                    ]
                    .contains(&module.as_str())
                    {
                        return Err(parse_error(
                            &parser,
                            format!("unknown standard module {module}"),
                        ));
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
        parser.expect(";").map_err(|e| parse_error(&parser, e))?;
    }
    libraries.lantern |= imports_lantern;
    libraries.standard.extend(parser.standard.iter().cloned());
    let items = parser.items().map_err(|e| parse_error(&parser, e))?;
    if let Some(index) = unit {
        let names = parser.exports.join(", ");
        Ok(format!(
            "mod source_{index} {{ use super::*;
{items}
}}
pub use source_{index}::{{{names}}};
"
        ))
    } else {
        Ok(items)
    }
}

// The full Linux SDK carries matched native startup objects and linker inputs.
#[cfg(not(portable_sdk))]
fn bundled_backend(root: &Path, runtime_root: &Path) -> Result<Command> {
    let native = root.join("native");
    let runtime_native = runtime_root.join("native");
    let mut command = Command::new(native.join("ld-linux-x86-64.so.2"));
    let libs = env::join_paths([root.join("lib"), native.clone()]).map_err(|e| e.to_string())?;
    command
        .arg("--library-path")
        .arg(libs)
        .arg(root.join("bin/rustc"));
    command.env("RUSTV_CA_BUNDLE", runtime_root.join("ca-certificates.crt"));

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
    command.arg("-C").arg(option(
        "link-arg=--dynamic-linker=",
        &runtime_native.join("ld-linux-x86-64.so.2"),
    ));
    command.args(["-C", "link-arg=--disable-new-dtags"]);
    command.arg("-C").arg(option("link-arg=-rpath=", &runtime_native));
    Ok(command)
}

fn read_source(file: &Path, import_rust: bool) -> Result<String> {
    if !import_rust || file.extension().is_none_or(|ext| ext != "rs") {
        return fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()));
    }
    let driver = env::current_exe().map_err(|e| e.to_string())?;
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

fn run() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    #[cfg(portable_sdk)]
    let (args, options) = targets::Options::parse(args)?;
    #[cfg(portable_sdk)]
    if args.first().is_some_and(|a| a == "targets") {
        return options.list();
    }
    if args.len() == 1 && args[0] == "--version" {
        println!("rustv {}", include_str!("../VERSION").trim());
        return Ok(());
    }
    let sdk_only = args.first().is_some_and(|arg| arg == "build")
        && args.get(1).is_some_and(|arg| arg == "--sdk-only");
    let first_source = if sdk_only { 2 } else { 1 };
    if args.len() < first_source + 3
        || args[args.len() - 2] != "-o"
        || !(args[0] == "build" || args[0] == "emit-module" && args.len() == 4)
        || args[first_source..args.len() - 2].iter().any(|arg| arg == "--sdk-only")
    {
        return Err(
            "usage: rustv1 build [--sdk-only] SOURCE.rv|SOURCE.rs [SOURCE ...] -o OUTPUT | emit-module FILE.rv -o OUTPUT"
                .into(),
        );
    }
    let input = Path::new(&args[first_source]);
    let output = Path::new(args.last().unwrap());
    let mut libraries = Libraries { sdk_only, ..Libraries::default() };
    let mut items = String::new();
    let mut sources: Vec<_> = args[first_source..args.len() - 2].iter().map(Path::new).collect();
    let partition = sources.len() > 1;
    // Module numbers enter Rust's symbol names. Keep them stable across CLI
    // argument orders, including a Make source list and a shell glob.
    sources.sort_by(|left, right| left.file_name().cmp(&right.file_name()).then_with(|| left.cmp(right)));
    let sources: Vec<_> = sources.into_iter().map(|file| {
        #[cfg(portable_sdk)]
        let check_here = args[0] == "emit-module";
        #[cfg(not(portable_sdk))]
        let check_here = true;
        if check_here {
            check_output(file, output)?;
        }
        read_source(file, args[0] == "build").map(|source| (file, source))
    }).collect::<Result<_>>()?;
    #[cfg(bundled_driver)]
    let key = if args[0] == "build" { build_reuse::BuildKey::capture(&sources, output) } else { None };
    #[cfg(bundled_driver)]
    if key.as_ref().is_some_and(|key| key.matches(output)) { return Ok(()); }
    for (index, (file, source)) in sources.iter().enumerate() {
        items.push_str(&compile_file(
            file,
            source,
            &mut libraries,
            partition.then_some(index),
        )?);
    }
    if args[0] == "emit-module" {
        if libraries.lantern
            || libraries.external
            || !libraries.packages.is_empty()
        {
            return Err("emitted modules support standard imports only".into());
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
    let exe = env::current_exe().map_err(|e| e.to_string())?;
    let lib = exe.parent().ok_or("missing compiler directory")?;
    #[cfg(portable_sdk)]
    {
        if libraries.external {
            return Err("use rust requires Cargo interop, unavailable in the portable SDK".into());
        }
        if libraries.lantern {
            return Err("Lantern is unavailable in the portable SDK".into());
        }
        for module in [
            "archive", "audio", "desktop", "document", "git", "http", "lfs", "parquet",
            "process", "service", "syntax", "vault",
        ] {
            if libraries.standard.contains(module) {
                return Err(format!("std {module} is unavailable in the portable SDK"));
            }
        }
    }
    let bundled = lib.join("backend");
    let shared = !cfg!(portable_sdk) && !libraries.external
        && libraries.standard.contains("parquet")
        && bundled.join("lib/librustv_sdk.so").is_file();
    let mut code = String::from("#![forbid(unsafe_code)]\nuse rustv_std::prelude::*;\n");
    if shared {
        code.push_str("use rustv_sdk::{core as rustv_std, modules as rustv_modules, parquet as rustv_parquet, audio as rustv_audio, lantern as rustv_lantern};\n");
    }
    if libraries.lantern {
        code.push_str("use rustv_lantern as lantern;\n");
    }
    code.push_str(&items);
    if libraries.standard.contains("desktop") || libraries.standard.contains("document") || libraries.standard.contains("lfs") || libraries.standard.contains("process") {
        code.push_str("async fn rv_sdk_path() -> std::path::PathBuf { std::env::var_os(\"RUSTV_SDK\").map(Into::into).unwrap_or_else(|| std::path::PathBuf::from(env!(\"RUSTV_BUILD_SDK\"))) }");
    }
    code.push_str("fn main() -> std::process::ExitCode { if let Some(ca) = option_env!(\"RUSTV_CA_BUNDLE\") { if std::env::var_os(\"SSL_CERT_FILE\").is_none() { std::env::set_var(\"SSL_CERT_FILE\", ca); } } run_app(Box::pin(async { rv_main().await.exit_status() })) }");
    #[cfg(portable_sdk)]
    return options.build(lib, output, &sources, &libraries, |library, target, staged| {
        link(library, staged, input, &libraries, &code, partition, false, target)
    });
    #[cfg(not(portable_sdk))]
    link(lib, output, input, &libraries, &code, partition, shared,
        #[cfg(bundled_driver)] key)
}

#[allow(clippy::too_many_arguments)]
fn link(
    lib: &Path,
    output: &Path,
    input: &Path,
    libraries: &Libraries,
    code: &str,
    partition: bool,
    shared: bool,
    #[cfg(portable_sdk)] target: &str,
    #[cfg(bundled_driver)] key: Option<build_reuse::BuildKey>,
) -> Result<()> {
    let bundled = lib.join("backend");
    let use_bundle = !cfg!(portable_sdk) && !libraries.external && bundled.is_dir();
    // The builder may stage a package before its deployment SDK is installed.
    let mut runtime_lib = lib.to_owned();
    if use_bundle {
        if let Some(path) = env::var_os("RUSTV_RUNTIME_SDK") {
            runtime_lib = path.into();
            if !runtime_lib.is_absolute() {
                return Err("RUSTV_RUNTIME_SDK must be an absolute deployment path".into());
            }
        }
    }
    let runtime_backend = runtime_lib.join("backend");
    #[cfg(portable_sdk)]
    let mut backend = targets::backend()?;
    #[cfg(not(portable_sdk))]
    let mut backend = if use_bundle {
        bundled_backend(&bundled, &runtime_backend)?
    } else {
        Command::new("rustc")
    };
    #[cfg(portable_sdk)]
    {
        // Keep the driver native, even when the SDK's libraries are for another target.
        backend.arg("--target").arg(target);
        let name = target.replace('-', "_").to_ascii_uppercase();
        let linker = env::var_os(format!("CARGO_TARGET_{name}_LINKER")).or_else(|| {
            let local = lib.join(format!("{target}-cc{}", env::consts::EXE_SUFFIX));
            local.is_file().then(|| local.into_os_string())
        });
        if let Some(linker) = linker {
            let mut option = std::ffi::OsString::from("linker=");
            option.push(linker);
            backend.arg("-C").arg(option);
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
    if shared {
        let mut library = std::ffi::OsString::from("rustv_sdk=");
        library.push(bundled.join("lib/librustv_sdk.so"));
        backend.arg("--extern").arg(library).arg("-Cprefer-dynamic");
        for path in [
            runtime_backend.join("lib"),
            runtime_backend.join("lib/rustlib/x86_64-unknown-linux-gnu/lib"),
        ] {
            let mut flag = std::ffi::OsString::from("link-arg=-rpath=");
            flag.push(path);
            backend.arg("-C").arg(flag);
        }
    } else {
        for name in [
            "rustv_std",
            "rustv_modules",
            "rustv_audio",
            "rustv_parquet",
            "rustv_lantern",
        ] {
            if name == "rustv_parquet" && !libraries.standard.contains("parquet") {
                continue;
            }
            if name == "rustv_audio" && !libraries.standard.contains("audio") {
                continue;
            }
            if name == "rustv_modules"
                && !libraries
                    .standard
                    .iter()
                    .any(|module| module != "audio" && module != "parquet")
            {
                continue;
            }
            if name == "rustv_lantern" && !libraries.lantern {
                continue;
            }
            let mut arg = std::ffi::OsString::from(format!("{name}="));
            arg.push(lib.join(format!("lib{name}.rlib")));
            backend.arg("--extern").arg(arg);
        }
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
    if !libraries.external {
        if let Some(directory) = env::var_os("RUSTV_INCREMENTAL_DIR").filter(|s| !s.is_empty()) {
            let mut option = std::ffi::OsString::from("incremental=");
            #[cfg(portable_sdk)]
            let directory = Path::new(&directory).join(target);
            option.push(directory);
            backend.arg("-C").arg(option);
        }
    }
    backend
        .arg("-L")
        .arg(lib)
        .arg("-L")
        .arg(lib.join("stdlib-deps"));
    // A partial linker write must not replace a working executable. The staged
    // basename stays stable so rustc can reuse its target-local incremental data.
    #[cfg(bundled_driver)]
    let incremental_output = env::var_os("RUSTV_INCREMENTAL_DIR").is_some_and(|dir| !dir.is_empty())
        && build_reuse::replaceable_output(output);
    #[cfg(bundled_driver)]
    let stage = if use_bundle && (key.is_some() || incremental_output) {
        use std::os::unix::fs::PermissionsExt;
        let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        Some(tempfile::Builder::new().prefix(".rustv-build-")
            .permissions(fs::Permissions::from_mode(0o700)).tempdir_in(parent).map_err(|e| e.to_string())?)
    } else { None };
    #[cfg(bundled_driver)]
    let staged_output = stage.as_ref().and_then(|dir| output.file_name().map(|name| dir.path().join(name)));
    #[cfg(bundled_driver)]
    let backend_output = staged_output.as_deref().unwrap_or(output);
    #[cfg(not(bundled_driver))]
    let backend_output = output;
    if libraries.external {
        let mut cargo = Command::new("python3");
        cargo.arg(lib.join("cargo_build.py")).arg(input).arg(output);
        cargo.args(backend.get_args());
        backend = cargo;
    } else {
        backend
            .args([
                "--edition=2021",
                "--crate-name",
                "rustv_app",
                "-A",
                "unused",
                "-A",
                "nonstandard_style",
                "-",
            ])
            .arg("-o")
            .arg(backend_output);
    }
    backend.env("RUSTV_BUILD_SDK", runtime_lib);
    let mut child = backend
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let sent = child.stdin.take().unwrap().write_all(code.as_bytes());
    let status = child.wait().map_err(|e| e.to_string())?;
    sent.map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("native compilation failed".into());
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
    include!("runtime.rs");
    include!(env!("RUSTV_SCANNER_RS"));

    include!(env!("RUSTV_RECORDS_RS"));

    include!(env!("RUSTV_EXPRESSIONS_RS"));

    include!(env!("RUSTV_TYPES_RS"));

    async fn rv_identifier_token(word: String) -> bool {
        word.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
    }

    pub fn parse_type(
        words: Arc<Vec<String>>,
        start: usize,
        standard: &std::collections::HashSet<String>,
        external: &std::collections::HashSet<String>,
    ) -> (usize, super::Result<String>) {
        let names =
            |set: &std::collections::HashSet<String>| RvList::new(set.iter().cloned().collect());
        let parsed = block_on(rv_parse_type(
            RvList(words),
            start as u64,
            names(standard),
            names(external),
        ));
        let result = if parsed.p_error.is_empty() {
            Ok(parsed.p_code)
        } else {
            Err(parsed.p_error)
        };
        (parsed.p_next as usize, result)
    }

    pub fn precedence(op: &str) -> u8 {
        block_on(rv_precedence(op.into())) as u8
    }

    pub fn binary_expression(values: Vec<String>, ops: Vec<String>) -> String {
        block_on(rv_binary_expression(
            RvList::new(values),
            RvList::new(ops),
            0,
            1,
        ))
        .p_code
    }

    pub fn record_fields(tokens: Vec<String>) -> Option<Vec<usize>> {
        let fields = block_on(rv_record_layout(RvList::new(tokens)))?;
        Some(fields.elements().map(|index| index as usize).collect())
    }

    pub fn render_record(
        name: String,
        attrs: String,
        fields: Vec<String>,
        args: Vec<String>,
        names: Vec<String>,
    ) -> String {
        block_on(rv_render_record(
            name,
            attrs,
            RvList::new(fields),
            RvList::new(args),
            RvList::new(names),
        ))
    }

    async fn rv_text_join(parts: RvList<String>, separator: String) -> String {
        parts.0.join(&separator)
    }
    pub fn tokens(source: &str, starts: &mut Vec<usize>) -> super::Result<Vec<String>> {
        let bytes: Arc<[u8]> = Arc::from(source.as_bytes());
        let spans = block_on(rv_scan_tokens(bytes));
        let mut tokens = Vec::with_capacity(spans.0.len());
        for span in spans.elements() {
            starts.push(usize::try_from(span.p_start).map_err(|_| "invalid span")?);
            if !span.p_valid {
                return Err(format!("invalid token at byte {}", span.p_end));
            }
            let start = usize::try_from(span.p_start).map_err(|_| "invalid span")?;
            let end = usize::try_from(span.p_end).map_err(|_| "invalid span")?;
            let raw = source.get(start..end).ok_or("invalid token boundary")?;
            let c = raw.chars().next().ok_or("empty token")?;
            if c == '"' {
                let mut chars = raw[1..raw.len() - 1].chars();
                let mut value = String::new();
                while let Some(ch) = chars.next() {
                    value.push(if ch == '\\' {
                        match chars.next() {
                            Some('n') => '\n',
                            Some('r') => '\r',
                            Some('t') => '\t',
                            Some('"') => '"',
                            Some('\\') => '\\',
                            _ => return Err("invalid escape".into()),
                        }
                    } else {
                        ch
                    });
                }
                tokens.push(format!("{value:?}"));
            } else if c.is_ascii_alphanumeric() || c == '_' || "()[]{},;:.=+-*/%<>!&|?".contains(c) {
                tokens.push(raw.to_owned());
            } else {
                return Err(format!("unexpected character {c:?}"));
            }
        }
        Ok(tokens)
    }
}

#[cfg(rv_scanner)]
use scanner::tokens;
