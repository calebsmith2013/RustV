// SPDX-License-Identifier: GPL-3.0-only
//! Keep original input and output paths intact across CLI option parsing.
use super::Result;
use std::ffi::OsString;

#[derive(Debug, PartialEq)]
pub(super) struct Options {
    pub sdk_module: Option<String>,
    pub source_map: bool,
    pub for_cargo: bool,
    pub inline: bool,
    pub slices: bool,
    pub export_runtime: bool,
    pub runtime_owner: Option<String>,
}

#[cfg(rv_scanner)]
pub(super) fn take(args: &mut Vec<OsString>) -> Result<Options> {
    let mode = args.first().and_then(|s| s.to_str()).unwrap_or_default();
    let plan = super::scanner::rv_emit_plan(
        mode.into(), args.len().saturating_sub(1) as u64,
        |i| args[i as usize + 1].to_str().unwrap_or_default().to_owned(),
    )?;
    if plan.p_consumed > 0 {
        args.drain(1..=plan.p_consumed as usize);
    }
    Ok(Options {
        sdk_module: plan.p_sdk_module,
        source_map: plan.p_source_map,
        for_cargo: plan.p_for_cargo,
        inline: plan.p_inline,
        slices: plan.p_slices,
        export_runtime: plan.p_export_runtime,
        runtime_owner: plan.p_runtime_owner,
    })
}

#[cfg(not(rv_scanner))]
// This path is inserted into two Rust use statements. Accept only
// crate-relative identifiers. The host compiler resolves the modules.
fn runtime_path(path: &str) -> Result<String> {
    fn identifier(part: &str) -> bool {
        !matches!(part,
            "_" | "as" | "break" | "const" | "continue" | "crate" | "else" |
            "enum" | "extern" | "false" | "fn" | "for" | "if" | "impl" |
            "in" | "let" | "loop" | "match" | "mod" | "move" | "mut" |
            "pub" | "ref" | "return" | "self" | "Self" | "static" | "struct" |
            "super" | "trait" | "true" | "type" | "unsafe" | "use" | "where" |
            "while" | "async" | "await" | "dyn" | "abstract" | "become" | "box" |
            "do" | "final" | "macro" | "override" | "priv" | "typeof" | "unsized" |
            "virtual" | "yield" | "try" | "gen")
            && part.starts_with(|c: char| c == '_' || c.is_ascii_alphabetic())
            && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    }
    if path.strip_prefix("crate::").is_some_and(|rest| rest.split("::").all(identifier)) {
        return Ok(path.to_owned());
    }
    Err("--use-runtime requires a crate path such as crate::model::rustv".into())
}

#[cfg(not(rv_scanner))]
pub(super) fn take(args: &mut Vec<OsString>) -> Result<Options> {
    let mut for_cargo = false;
    // Only the SDK build opts in to the public type names. A user module
    // with the same filename keeps its existing symbols and namespace.
    let sdk_module = if args.first().is_some_and(|arg| arg == "emit-module")
        && args.get(1).is_some_and(|arg| arg == "--sdk-module")
    {
        let name = args.get(2).and_then(|s| s.to_str()).unwrap_or_default();
        if name.is_empty() || !name.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_') {
            return Err("expected a standard module name after --sdk-module".into());
        }
        let name = name.to_owned();
        args.drain(1..=2);
        Some(name)
    } else {
        None
    };
    let (mut source_map, mut inline, mut slices) = (false, false, false);
    let mut export_runtime = false;
    let mut runtime_owner = None;
    if args.first().is_some_and(|arg| arg == "emit-sync") {
        while let Some(flag) = args.get(1) {
            if flag == "--use-root-runtime" || flag == "--use-runtime" {
                if runtime_owner.is_some() {
                    return Err("duplicate emit-sync runtime import".into());
                }
                let (owner, count) = if flag == "--use-root-runtime" {
                    ("crate::rustv".into(), 1)
                } else {
                    let path = args.get(2).and_then(|arg| arg.to_str()).unwrap_or_default();
                    (runtime_path(path)?, 2)
                };
                runtime_owner = Some(owner);
                args.drain(1..=count);
                continue;
            }
            let selected = match flag.to_str().unwrap_or_default() {
                "--source-map" => &mut source_map,
                "--for-cargo" => &mut for_cargo,
                "--inline" => &mut inline,
                "--slices" => &mut slices,
                "--export-runtime" => &mut export_runtime,
                _ => break,
            };
            if *selected { return Err(format!("duplicate emit-sync option {}", flag.to_string_lossy())); }
            *selected = true;
            args.remove(1);
        }
        if inline && slices { return Err("--inline and --slices cannot be combined".into()); }
        if (export_runtime || runtime_owner.is_some()) && (inline || slices) {
            return Err("sharing a runtime requires a wrapped emit-sync module, without --inline or --slices".into());
        }
        if export_runtime && runtime_owner.is_some() {
            return Err("choose either --export-runtime or a runtime import".into());
        }
    }
    Ok(Options {
        sdk_module, source_map, for_cargo, inline, slices, export_runtime, runtime_owner,
    })
}

#[derive(Debug, PartialEq)]
pub(super) struct Mode {
    pub native: bool,
    pub synchronous: bool,
    pub host_declarations: bool,
}

// Editor snapshots never execute a project's Cargo scripts. Pass this
// initial --sdk-only state through, even when there is no build prefix.
pub(super) fn take_build(args: &mut Vec<OsString>, buffered: bool) -> (bool, bool) {
    if !args.first().is_some_and(|arg| arg == "build") {
        return (false, buffered);
    }
    #[cfg(rv_scanner)]
    {
        let prefix = super::scanner::rv_build_prefix((args.len() - 1) as u64, buffered,
            |i| args[i as usize + 1].to_str().unwrap_or_default().to_owned());
        // Keep the final consumed slot for the resolver's --locked.
        args.drain(1..1 + prefix.p_consumed as usize - usize::from(prefix.p_locked));
        if prefix.p_locked {
            args[1] = "--locked".into();
        }
        (prefix.p_optimized, prefix.p_sdk_only)
    }
    #[cfg(not(rv_scanner))]
    {
        let (mut optimize, mut sdk_only) = (false, buffered);
        let mut locked = false;
        while let Some(flag) = args.get(1).and_then(|arg| arg.to_str()) {
            match flag {
                "--locked" if !locked => locked = true,
                "-O" | "--optimize" if !optimize => optimize = true,
                "--sdk-only" if !sdk_only => sdk_only = true,
                _ => break,
            }
            args.remove(1);
        }
        if locked {
            args.insert(1, "--locked".into());
        }
        (optimize, sdk_only)
    }
}

#[cfg(rv_scanner)]
pub(super) fn input_mode(args: &[OsString], slices: bool, host: bool) -> Option<Mode> {
    let command = args.first().and_then(|s| s.to_str()).unwrap_or_default();
    let mode = super::scanner::rv_input_mode(command.into(), args.len() as u64, slices, host, |i| {
        let arg = &args[i as usize];
        if arg.as_encoded_bytes().starts_with(b"-") {
            arg.to_str().unwrap_or_default().to_owned()
        } else {
            String::new()
        }
    })?;
    Some(Mode {
        native: mode.p_native,
        synchronous: mode.p_synchronous,
        host_declarations: mode.p_host_declarations,
    })
}

#[cfg(not(rv_scanner))]
pub(super) fn input_mode(args: &[OsString], slices: bool, host: bool) -> Option<Mode> {
    let application = args.first().is_some_and(|arg| arg == "build" || arg == "check");
    let native = slices || args.first().is_some_and(|arg| arg == "build-lib" || arg == "emit-header");
    if args.len() < 4
        || args[args.len() - 2] != "-o"
        || args[1..args.len() - 2].iter().any(|arg| arg == "--sdk-only" || arg == "--optimize" || arg == "-O")
        || !(native || application || args[0] == "emit-sync" || args[0] == "emit-module")
    {
        return None;
    }
    Some(Mode {
        native,
        synchronous: native || host || args[0] == "emit-sync",
        host_declarations: !native && (host || args[0] == "emit-module" || args[0] == "emit-sync"),
    })
}
