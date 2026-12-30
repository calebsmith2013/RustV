// SPDX-License-Identifier: GPL-3.0-only
//! Independent command selection until the seed can compile driver_commands.rv.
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
    v_Tree, v_Test(bool), v_Api, v_Console, v_ProjectTools(bool), v_Bundle, v_Document,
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
