// SPDX-License-Identifier: GPL-3.0-only
//! A stdio language server in the native driver. All operations use RustV's
//! own project resolver and scanner. Nothing is written into the workspace.
use super::{
    driver_path,
    json::{self, Value},
    sdk, tokens, workspace, Result, STANDARD_MODULES,
};
use protocol::quote;
#[cfg(not(rv_scanner))]
use protocol::{Lines, Position};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

mod catalog;
mod check;
mod documentation;
mod features;
mod fixes;
mod hints;
mod index;
mod lint;
mod project;
mod protocol;
mod reference;
mod rename;
mod search;

fn signatures(api: &catalog::Catalog) -> String {
    let entries = api.entries.iter()
        .map(|(name, call)| format!("{}:{}", quote(name), quote(&call.signature)))
        .collect::<Vec<_>>();
    format!("{{{}}}", entries.join(","))
}

pub(super) fn console_signatures() -> String {
    signatures(&catalog::builtins())
}

// Pass only the embedded public catalog to the RustV MCP process. Use
// the compiler's package registry so SDK imports stay in sync.
pub(super) fn mcp_catalog() -> Result<String> {
    let api = catalog::builtins();
    let types = api.types.keys()
        .map(|key| format!("{}:{}", quote(key), quote(&api.type_detail(key).unwrap())))
        .collect::<Vec<_>>();
    let fields = api.fields.iter().map(|(key, members)| {
        let rows = members.iter().map(|(field, ty)| quote(&format!("{ty} {field}"))).collect::<Vec<_>>();
        format!("{}:[{}]", quote(key), rows.join(","))
    }).collect::<Vec<_>>();
    // Supply public diagnostics, never kit paths or library manifests.
    let packages = api.modules().into_iter().filter(|group| super::semantic_types::sdk_package(group))
        .map(quote).collect::<Vec<_>>();
    let notes = api.restrictions(super::capabilities::Target::named("installed")?, true)
        .into_iter().map(|(key, note)| format!("{}:{}", quote(&key), quote(&note)))
        .collect::<Vec<_>>();
    Ok(format!(r#"{{"signatures":{},"types":{{{}}},"fields":{{{}}},"packages":[{}],"unavailable":{{{}}}}}"#,
        signatures(&api), types.join(","), fields.join(","), packages.join(","),
        notes.join(",")))
}

pub(super) fn document(args: &[OsString]) -> Result<()> {
    documentation::run(args)
}

pub(super) fn snapshot(paths: &[OsString]) -> Result<String> {
    documentation::snapshot(paths)
}

pub(super) fn inspect(args: &[OsString], fix: bool) -> Result<()> {
    lint::run(args, fix)
}

#[derive(Clone)]
struct Open {
    uri: String,
    text: String,
    version: usize,
}

type Buffers = BTreeMap<PathBuf, Open>;

const CAPABILITIES: &str = r#"{"capabilities":{
    "positionEncoding":"utf-16",
    "textDocumentSync":{"openClose":true,"change":1,"save":{"includeText":true}},
    "inlayHintProvider":true,"hoverProvider":true,"definitionProvider":true,"referencesProvider":true,
    "renameProvider":{"prepareProvider":true},"workspaceSymbolProvider":true,
    "documentHighlightProvider":true,
    "codeActionProvider":{"codeActionKinds":["quickfix"]},
    "documentSymbolProvider":true,"documentFormattingProvider":true,
    "completionProvider":{"triggerCharacters":[".",":"]},
    "experimental":{"rustvCaseInsensitiveCompletion":true,"rustvCheckEdit":true,"rustvSdkReferences":true},
    "signatureHelpProvider":{"triggerCharacters":["(",","]}
}}"#;

#[cfg(not(rv_scanner))]
fn answer(id: &str, body: &str) -> Result<()> {
    protocol::send(&format!(r#"{{"jsonrpc":"2.0","id":{id},{body}}}"#))
}

#[cfg(not(rv_scanner))]
fn error(id: &str, code: i32, message: &str) -> Result<()> {
    answer(
        id,
        &format!(r#""error":{{"code":{code},"message":{}}}"#, quote(message)),
    )
}

fn file(params: &Value) -> Result<(&Value, &str, PathBuf)> {
    let doc = params.field("textDocument")?;
    let uri = doc.field("uri")?.text()?;
    let path = protocol::path(uri)?;
    if path.extension().is_none_or(|s| s != "rv") {
        return Err("expected a .rv document".into());
    }
    Ok((doc, uri, path))
}

#[cfg(rv_scanner)]
fn change(open: &mut Buffers, method: &str, params: &Value) -> Result<bool> {
    use super::scanner::{rv_editor_buffer, rv_EditorBuffer as Edit};
    let (doc, uri, path) = file(params)?;
    let previous = open.get(&path);
    let update = rv_editor_buffer(
        method.to_owned(), doc.clone(), params.clone(),
        previous.map(|b| b.version as u64), usize::MAX as u64,
        || previous.map(|b| b.text.clone()).unwrap_or_default(),
    )?;
    match update {
        Edit::v_Ignore => return Ok(false),
        Edit::v_Refresh => (),
        Edit::v_Close => { open.remove(&path); }
        Edit::v_Open(text, version) => {
            open.insert(path, Open { uri: uri.into(), text, version: version as usize });
        }
        Edit::v_Write(text, version) => {
            let buffer = open.get_mut(&path).ok_or("document is not open")?;
            buffer.text = text;
            buffer.version = version as usize;
        }
    }
    Ok(true)
}

#[cfg(not(rv_scanner))]
fn change(open: &mut Buffers, method: &str, params: &Value) -> Result<bool> {
    let (doc, uri, path) = file(params)?;
    match method {
        "textDocument/didClose" => return Ok(open.remove(&path).is_some()),
        "textDocument/didOpen" => {
            let buffer = Open {
                uri: uri.into(),
                text: doc.field("text")?.text()?.into(),
                version: doc.field("version")?.uint()?,
            };
            open.insert(path, buffer);
        }
        "textDocument/didChange" => {
            let buffer = open.get_mut(&path).ok_or("document is not open")?;
            let version = doc.field("version")?.uint()?;
            if version <= buffer.version {
                return Ok(false);
            }
            let mut text = buffer.text.clone();
            for edit in params.field("contentChanges")?.list()? {
                let replacement = edit.field("text")?.text()?;
                if let Some(range) = edit.optional("range")? {
                    let lines = Lines::new(&text);
                    let start = lines.offset(&text, Position::read(range.field("start")?)?);
                    let end = lines.offset(&text, Position::read(range.field("end")?)?);
                    if end < start {
                        return Err("reversed edit range".into());
                    }
                    text.replace_range(start..end, replacement);
                } else {
                    text = replacement.into();
                }
            }
            buffer.text = text;
            buffer.version = version;
        }
        "textDocument/didSave" => {
            if let (Some(buffer), Some(text)) = (open.get_mut(&path), params.optional("text")?) {
                buffer.text = text.text()?.into();
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

fn feature(
    #[cfg(rv_scanner)] method: super::scanner::rv_EditorFeature,
    #[cfg(not(rv_scanner))] method: &str,
    params: &Value,
    open: &Buffers,
    api: &catalog::Catalog,
    hints: &mut hints::Hints,
    documents: &mut BTreeMap<PathBuf, index::Document>,
) -> Result<String> {
    let (_, _, path) = file(params)?;
    // Reuse only the last project's unchanged documents. Refresh checks
    // the current overlays and disk contents, then qualifies names again.
    let index = index::Index::refresh(&path, open, documents);
    let result = index.files.get(&path).ok_or_else(|| "cannot read source".to_owned())
        .and_then(|doc| features::request(method, params, doc, &index, api, hints));
    *documents = index.files;
    result
}

#[cfg(rv_scanner)]
fn serve(target: Option<super::capabilities::Target>) -> Result<()> {
    use super::scanner::{rv_editor_error, rv_editor_reply, rv_editor_request, rv_EditorAction as Action};
    let mut input = std::io::stdin().lock();
    let mut open = Buffers::new();
    let mut initialized = false;
    let mut roots = Default::default();
    let mut shutdown = false;
    let mut catalog = None;
    let mut hints = hints::Hints::default();
    let mut documents = BTreeMap::new();
    let checker = check::Checker::start(target)?;
    let mut previews = check::EditChecks::default();
    while let Some(data) = protocol::read(&mut input)? {
        let request = json::parse(&data).ok();
        let params = request.as_ref().and_then(|req| req.field("params").ok()).cloned().unwrap_or(json::Null);
        let (id, action) = rv_editor_request(request, initialized, shutdown);
        let result = match action {
            Action::v_Ignore => continue,
            Action::v_Exit(clean) => {
                return if clean { Ok(()) } else { Err("exit without shutdown".into()) };
            }
            Action::v_Reject(code, message) => {
                protocol::send(&rv_editor_error(id, code, message))?;
                continue;
            }
            Action::v_Notify(method) => {
                match change(&mut open, &method, &params) {
                    Ok(true) => {
                        if open.is_empty() {
                            hints = hints::Hints::default();
                            documents.clear();
                        }
                        checker.update(&open);
                    }
                    Ok(false) => (),
                    Err(e) => eprintln!("rustv lsp: {e}"),
                }
                continue;
            }
            Action::v_Initialize => {
                initialized = true;
                roots = search::roots(&params);
                Ok(CAPABILITIES.to_owned())
            }
            Action::v_Shutdown => {
                shutdown = true;
                previews.stop();
                checker.stop();
                Ok("null".into())
            }
            Action::v_CheckEdit => match previews.submit(&id, &params, &open, target) {
                Ok(()) => continue,
                Err(e) => Err(e),
            },
            Action::v_Workspace => search::symbols(&params, &roots, &open),
            Action::v_Actions => file(&params).and_then(|(_, uri, path)| {
                let Some(buffer) = open.get(&path).filter(|b| b.uri == uri) else {
                    return Ok("[]".into());
                };
                features::actions(buffer, &params, checker.published(uri))
            }),
            Action::v_Feature(method) => {
                let api = catalog.get_or_insert_with(|| catalog::load(target));
                feature(method, &params, &open, api, &mut hints, &mut documents)
            }
        };
        protocol::send(&rv_editor_reply(id, result))?;
    }
    Ok(())
}

#[cfg(not(rv_scanner))]
fn serve(target: Option<super::capabilities::Target>) -> Result<()> {
    let mut input = std::io::stdin().lock();
    let mut open = Buffers::new();
    let mut initialized = false;
    let mut roots = Default::default();
    let mut shutdown = false;
    let mut catalog = None;
    let mut hints = hints::Hints::default();
    let mut documents = BTreeMap::new();
    let checker = check::Checker::start(target)?;
    let mut previews = check::EditChecks::default();
    while let Some(data) = protocol::read(&mut input)? {
        let Ok(request) = json::parse(&data) else {
            error("null", -32700, "Parse error")?;
            continue;
        };
        let id = match request.optional("id") {
            Ok(Some(json::Number(n))) => Some(n.clone()),
            Ok(Some(json::Text(s))) => Some(quote(s)),
            Ok(None) => None,
            _ => {
                error("null", -32600, "Invalid request")?;
                continue;
            }
        };
        let Ok(method) = request.field("method").and_then(Value::text) else {
            error(id.as_deref().unwrap_or("null"), -32600, "Invalid request")?;
            continue;
        };
        let params = request.field("params").unwrap_or(&json::Null);
        let Some(id) = id else {
            if method == "exit" {
                return if shutdown {
                    Ok(())
                } else {
                    Err("exit without shutdown".into())
                };
            }
            if initialized
                && !shutdown
                && matches!(
                    method,
                    "textDocument/didOpen"
                        | "textDocument/didChange"
                        | "textDocument/didClose"
                        | "textDocument/didSave"
                )
            {
                match change(&mut open, method, params) {
                    Ok(true) => {
                        if open.is_empty() {
                            hints = hints::Hints::default();
                            documents.clear();
                        }
                        checker.update(&open);
                    }
                    Ok(false) => (),
                    Err(e) => eprintln!("rustv lsp: {e}"),
                }
            }
            continue;
        };
        let result = match method {
            "initialize" if !initialized => {
                initialized = true;
                roots = search::roots(params);
                Ok(CAPABILITIES.to_owned())
            }
            _ if !initialized => {
                error(&id, -32002, "Server not initialized")?;
                continue;
            }
            _ if shutdown || method == "initialize" => {
                error(&id, -32600, "Invalid request")?;
                continue;
            }
            "shutdown" => {
                shutdown = true;
                previews.stop();
                checker.stop();
                Ok("null".into())
            }
            "rustv/checkEdit" => match previews.submit(&id, params, &open, target) {
                Ok(()) => continue,
                Err(e) => Err(e),
            },
            "workspace/symbol" => search::symbols(params, &roots, &open),
            "textDocument/codeAction" => file(params).and_then(|(_, uri, path)| {
                let Some(buffer) = open.get(&path).filter(|b| b.uri == uri) else {
                    return Ok("[]".into());
                };
                features::actions(buffer, params, checker.published(uri))
            }),
            "textDocument/prepareRename"
            | "textDocument/rename"
            | "textDocument/documentHighlight"
            | "textDocument/inlayHint"
            | "rustv/sdkReferences"
            | "textDocument/hover"
            | "textDocument/definition"
            | "textDocument/references"
            | "textDocument/documentSymbol"
            | "textDocument/completion"
            | "textDocument/signatureHelp"
            | "textDocument/formatting" => {
                let api = catalog.get_or_insert_with(|| catalog::load(target));
                feature(method, params, &open, api, &mut hints, &mut documents)
            }
            _ => {
                error(&id, -32601, "Method not found")?;
                continue;
            }
        };
        match result {
            Ok(value) => answer(&id, &format!(r#""result":{value}"#))?,
            Err(message) => error(&id, -32602, &message)?,
        }
    }
    Ok(())
}

pub(super) fn run(args: &[OsString]) -> Result<()> {
    let mut args = args.to_vec();
    let target = super::capabilities::Target::take(&mut args)?;
    match args.as_slice() {
        [option] if option == "--check-stream" => check::stream(target),
        [option] if option == "--check-snapshot" => check::snapshot(false),
        [option] if option == "--types-snapshot" => check::snapshot(true),
        [option] if option == "--stdio" => serve(target),
        [] => serve(target),
        _ => Err("usage: rustv lsp [--stdio] [--for installed|full|portable|sync|web|playground]".into()),
    }
}
