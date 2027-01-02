// SPDX-License-Identifier: GPL-3.0-only
//! Independent command, source and link planning before the RustV driver is available.
#![allow(non_camel_case_types)]

pub(super) enum Entry { v_Image, v_Diagnostics, v_Command }

pub(super) fn entry(name: String, count: u64, output: bool, json: bool) -> Entry {
    match name.as_str() {
        "--emit-embedded-sdk" if count == 3 && output => Entry::v_Image,
        "check" if json => Entry::v_Diagnostics,
        _ => Entry::v_Command,
    }
}

pub(super) enum Action {
    v_Targets, v_Crates, v_Programs, v_RustHost, v_Help, v_New, v_Sources, v_Format, v_Types,
    v_Tree, v_Test(bool), v_Api, v_Console, v_ProjectTools(bool), v_Database, v_Bundle, v_Document,
    v_Inspect(bool), v_Lock, v_Library, v_Server, v_Ide, v_Components, v_Doctor, v_Docs,
    v_Update, v_Watch, v_Play(bool), v_ProjectTarget, v_Project, v_Tasks, v_Launch, v_Web,
    v_Capabilities, v_Modules, v_Compile
}

pub(super) fn select(
    name: String, count: u64, portable: bool, programs: bool, host: bool, pack: bool,
) -> Action {
    match name.as_str() {
        "targets" if portable => Action::v_Targets,
        "sdk-crates" if portable => Action::v_Crates,
        _ if portable && programs => Action::v_Programs,
        _ if portable && host => Action::v_RustHost,
        "sdk" if portable => Action::v_Components,
        "project" if portable && count == 4 && pack => Action::v_ProjectTarget,
        "--help" | "-h" if count == 1 => Action::v_Help,
        "new" => Action::v_New,
        "sources" => Action::v_Sources,
        "fmt" => Action::v_Format,
        "types" => Action::v_Types,
        "tree" => Action::v_Tree,
        "test" => Action::v_Test(false),
        "bench" => Action::v_Test(true),
        "api" => Action::v_Api,
        "console" => Action::v_Console,
        "env" => Action::v_ProjectTools(false),
        "mcp" => Action::v_ProjectTools(true),
        "db" => Action::v_Database,
        "bundle" => Action::v_Bundle,
        "doc" => Action::v_Document,
        "lint" => Action::v_Inspect(false),
        "fix" => Action::v_Inspect(true),
        "lock" => Action::v_Lock,
        "library" => Action::v_Library,
        "lsp" => Action::v_Server,
        "ide" => Action::v_Ide,
        "doctor" => Action::v_Doctor,
        "docs" => Action::v_Docs,
        "update" => Action::v_Update,
        "watch" => Action::v_Watch,
        "play" => Action::v_Play(false),
        "package" => Action::v_Play(true),
        "project" => Action::v_Project,
        "tasks" => Action::v_Tasks,
        "run" | "preview" => Action::v_Launch,
        "web" => Action::v_Web,
        "capabilities" => Action::v_Capabilities,
        "--modules" => Action::v_Modules,
        _ => Action::v_Compile,
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(super) enum Mode { v_Version, v_Sdl, v_Lantern, v_Check, v_Build, v_BuildLib, v_EmitModule, v_EmitSync, v_EmitHeader, v_Other }
pub(super) enum Cache { v_Off, v_Explicit, v_Configured }
pub(super) enum Host { v_Default, v_Standalone(bool, bool), v_Linked(bool) }

pub(super) fn mode(name: String, count: u64) -> Mode {
    match name.as_str() {
        "--version" if count == 1 => Mode::v_Version,
        "--sdl" if count == 1 => Mode::v_Sdl,
        "--lantern" if count == 1 => Mode::v_Lantern,
        "check" => Mode::v_Check,
        "build" => Mode::v_Build,
        "build-lib" => Mode::v_BuildLib,
        "emit-module" => Mode::v_EmitModule,
        "emit-sync" => Mode::v_EmitSync,
        "emit-header" => Mode::v_EmitHeader,
        _ => Mode::v_Other,
    }
}

pub(super) fn cache(
    mode: Mode, portable: bool, browser: bool, force: bool,
    directory: impl FnOnce() -> super::Result<Option<bool>>,
) -> super::Result<Cache> {
    let value = if !browser && (mode == Mode::v_Check || !portable && mode == Mode::v_Build) {
        directory()?
    } else {
        None
    };
    match value {
        Some(false) => Err("expected a directory after --incremental-dir".into()),
        _ if force && mode != Mode::v_Check => Ok(Cache::v_Off),
        Some(true) => Ok(Cache::v_Explicit),
        None if mode == Mode::v_Check => Ok(Cache::v_Off),
        None => Ok(Cache::v_Configured),
    }
}

pub(super) fn host(
    mode: Mode, flag: String, count: u64, tests: bool, output: bool,
    browser: bool, buffered: bool, local: impl FnOnce() -> bool,
) -> super::Result<Host> {
    if mode != Mode::v_Build || !matches!(flag.as_str(), "--native-host" | "--lantern-host" | "--sdl-host") {
        return Ok(Host::v_Default);
    }
    if !browser {
        let engine = if count == 5 + u64::from(tests) && output {
            Some(flag != "--native-host")
        } else if flag == "--lantern-host" {
            None
        } else {
            return Err(format!("expected {flag} FILE.rv|DIRECTORY [--test] -o OUTPUT"));
        };
        if flag != "--native-host" && !local() {
            return Err("native game hosts require the installed host target".into());
        }
        if buffered {
            return Err("native hosts require an explicit build".into());
        }
        if let Some(engine) = engine { return Ok(Host::v_Standalone(engine, tests)); }
    }
    if flag != "--lantern-host" { return Ok(Host::v_Default); }
    if count < 6 {
        return Err("expected --lantern-host HOST.rv|DIRECTORY|HOST.rs SOURCE.rv ... -o OUTPUT".into());
    }
    Ok(Host::v_Linked(tests))
}

pub(super) struct Sources {
    pub p_runtime_sites: bool,
    pub p_check_output: bool,
    pub p_diagnostics: bool,
    pub p_complete_types: bool,
}

pub(super) fn sources(
    mode: Mode, portable: bool, synchronous: bool, web: bool, host: bool, native: bool,
    source_map: bool, count: u64, rustv: impl Fn(u64) -> bool,
) -> super::Result<Sources> {
    if source_map && (count != 1 || !rustv(0)) {
        return Err("emit-sync --source-map expects one .rv source".into());
    }
    let application = matches!(mode, Mode::v_Build | Mode::v_Check);
    let diagnostics = (application || mode == Mode::v_BuildLib) && (0..count).all(rustv);
    Ok(Sources {
        p_runtime_sites: mode == Mode::v_Build && !synchronous && !web,
        p_check_output: !portable || !application,
        p_diagnostics: diagnostics,
        p_complete_types: diagnostics && !host && !native,
    })
}

pub(super) fn entry_point(mode: Mode, library: bool, main: bool) -> super::Result<()> {
    if mode == Mode::v_Check && !library && !main {
        return Err("expected fn main(). Use rustv1 check --lib to check functions without an entry point.".into());
    }
    Ok(())
}

#[derive(PartialEq)]
pub(super) enum Translation { v_Ordinary, v_Synchronous, v_Slices, v_Header, v_Library }

pub(super) fn translation(mode: Mode, native: bool, slices: bool, synchronous: bool) -> Translation {
    match mode {
        _ if native && slices => Translation::v_Slices,
        Mode::v_EmitHeader if native => Translation::v_Header,
        _ if native => Translation::v_Library,
        _ if synchronous => Translation::v_Synchronous,
        _ => Translation::v_Ordinary,
    }
}

pub(super) fn emit(mode: Mode, external: bool, packages: bool) -> super::Result<bool> {
    let emit = matches!(mode, Mode::v_EmitModule | Mode::v_EmitSync | Mode::v_EmitHeader);
    if emit && (external || packages) {
        return Err("emitted modules support standard and Lantern imports only".into());
    }
    Ok(emit)
}

#[derive(PartialEq, Eq)]
pub(super) enum Backend { v_System, v_Bundled, v_Relocatable }

pub(super) fn backend(
    portable: bool, external: bool, distribute: bool, bundled: impl FnOnce() -> bool,
) -> Backend {
    if portable || external || !bundled() { return Backend::v_System; }
    if distribute { Backend::v_Relocatable } else { Backend::v_Bundled }
}

pub(super) enum Library { v_Native, v_Synchronous, v_Shared, v_Archives }

pub(super) struct Link {
    pub p_library: Library,
    pub p_flags: Vec<String>,
    pub p_paths: Vec<String>,
}

pub(super) fn link(
    native: bool, host: bool, game: bool, lantern: bool, shared: bool, tests: bool, distribute: bool,
) -> Link {
    let mut flags = Vec::new();
    let mut paths = Vec::new();
    let library = if native {
        flags.extend(["--crate-type=staticlib", "-Cpanic=abort", "-Ccodegen-units=1",
                      "-Clto=fat", "-Crelocation-model=pic"].map(String::from));
        Library::v_Native
    } else if host && (!game || lantern) {
        Library::v_Synchronous
    } else if shared {
        flags.push("-Cprefer-dynamic".into());
        if !distribute {
            paths.push("lib".into());
            paths.push("lib/rustlib/x86_64-unknown-linux-gnu/lib".into());
        }
        Library::v_Shared
    } else {
        if host {
            flags.extend(["--cfg", "rustv_host"].map(String::from));
            if tests { flags.push("--test".into()); }
        }
        Library::v_Archives
    };
    Link { p_library: library, p_flags: flags, p_paths: paths }
}

pub(super) enum Incremental { v_Disabled, v_Application, v_Host }

pub(super) fn incremental(native: bool, external: bool, enabled: bool, host: bool) -> Incremental {
    if native || external || !enabled { return Incremental::v_Disabled; }
    if host { Incremental::v_Host } else { Incremental::v_Application }
}

pub(super) fn package(name: String, present: impl FnOnce(String) -> bool) -> super::Result<String> {
    let file = format!("lib{name}.rlib");
    if present(file.clone()) { Ok(file) } else { Err(format!("package {name} is missing from the installed SDK")) }
}
