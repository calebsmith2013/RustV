// SPDX-License-Identifier: GPL-3.0-only
//! Debounce diagnostics on a single worker. Each check happens in a short-lived
//! compiler process with the actual paths, so relative embeds and source maps
//! work for edited buffers without saving a copy of the project.
use super::{
    driver_path,
    index::{Document, Index},
    json,
    protocol::{self, quote},
    Buffers, Result,
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

pub(super) fn snapshot() -> Result<()> {
    let mut data = vec![];
    std::io::stdin()
        .take(64 * 1024 * 1024 + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > 64 * 1024 * 1024 {
        return Err("editor project exceeds 64 MiB".into());
    }
    let mut files = BTreeMap::new();
    for entry in json::parse(&data)?.list()? {
        let [name, src] = entry.list()? else {
            return Err("expected a file and its text".into());
        };
        let path = PathBuf::from(name.text()?);
        if !path.is_absolute() || path.extension().is_none_or(|e| e != "rv") || path.is_dir() {
            return Err("expected an absolute RustV filename".into());
        }
        files.insert(path, src.text()?.to_owned());
    }
    if files.is_empty() {
        return Err("empty editor snapshot".into());
    }
    let mut args = vec!["check".into(), "--lib".into()];
    args.extend(files.keys().map(|p| p.as_os_str().to_owned()));
    super::super::run_compiler(args, None, Some(&files))
}

pub(super) fn compiler(index: &Index) -> Result<std::process::Output> {
    let mut body = String::from("[");
    for path in &index.paths {
        let file = index.files.get(path).ok_or("missing project file")?;
        if body.len() > 1 {
            body.push(',');
        }
        body.push_str(&format!(
            "[{},{}]",
            quote(path.to_str().ok_or("expected UTF-8 file name")?),
            quote(&file.text)
        ));
    }
    body.push(']');
    let mut compiler = Command::new(driver_path()?)
        .args(["lsp", "--check-snapshot"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let sent = compiler.stdin.take().unwrap().write_all(body.as_bytes());
    let output = compiler.wait_with_output().map_err(|e| e.to_string())?;
    sent.map_err(|e| e.to_string())?;
    Ok(output)
}

fn check(index: &Index) -> Result<String> {
    Ok(String::from_utf8_lossy(&compiler(index)?.stderr).into_owned())
}

fn diagnostic(doc: &Document, line: usize, col: usize, message: &str) -> String {
    let start = doc.lines.scalar(&doc.text, line, col);
    let end = doc
        .token(start)
        .map(|i| doc.end(i))
        .filter(|&e| e > start)
        .unwrap_or_else(|| start + doc.text[start..].chars().next().map_or(0, char::len_utf8));
    let range = doc.lines.range(&doc.text, start, end);
    format!(
        r#"{{"range":{range},"severity":1,"source":"RustV","message":{}}}"#,
        quote(message)
    )
}

type Reports = BTreeMap<String, (Option<usize>, BTreeSet<String>)>;

fn collect(index: &Index, output: &str, reports: &mut Reports) {
    let mut rows = output.lines().peekable();
    while let Some(row) = rows.next() {
        let row = row.strip_prefix("rustv: ").unwrap_or(row);
        let Some((doc, rest)) = index.files.iter().find_map(|(path, d)| {
            row.strip_prefix(path.to_str()?)?
                .strip_prefix(':')
                .map(|rest| (d, rest))
        }) else {
            continue;
        };
        let Some((line, rest)) = rest.split_once(':') else {
            continue;
        };
        let Some((column, title)) = rest.split_once(": ") else {
            continue;
        };
        let (Ok(line), Ok(col)) = (line.parse(), column.parse()) else {
            continue;
        };
        // Projects that opted into Cargo still get navigation. Checking them
        // requires an explicit CLI action, never an editor background task.
        if title.contains("requires Cargo, which is disabled by --sdk-only") {
            continue;
        }
        let mut message = title.to_string();
        while let Some(hint) = rows.next_if(|s| s.starts_with("  |") || s.starts_with("  = ")) {
            if let Some(text) = hint.strip_prefix("  = ") {
                message.push('\n');
                message.push_str(text);
            }
        }
        reports
            .entry(doc.uri.clone())
            .or_default()
            .1
            .insert(diagnostic(doc, line, col, &message));
    }
}

fn publish(uri: &str, version: Option<usize>, errors: &BTreeSet<String>) -> Result<()> {
    let version = version
        .map(|v| format!(r#","version":{v}"#))
        .unwrap_or_default();
    let diagnostics = errors.iter().cloned().collect::<Vec<_>>().join(",");
    protocol::send(&format!(
        r#"{{"jsonrpc":"2.0","method":"textDocument/publishDiagnostics","params":{{"uri":{}{version},"diagnostics":[{diagnostics}]}}}}"#,
        quote(uri)
    ))
}

#[derive(Default)]
struct Latest {
    buffers: Buffers,
    generation: u64,
    stopped: bool,
}

pub(super) struct Checker {
    state: Arc<Mutex<Latest>>,
    changed: mpsc::SyncSender<()>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Checker {
    pub fn start() -> Result<Self> {
        let state = Arc::new(Mutex::new(Latest::default()));
        let shared = state.clone();
        let (changed, inbox) = mpsc::sync_channel(1);
        let worker = std::thread::Builder::new()
            .name("rustv-check".into())
            .spawn(move || {
                let mut previous = BTreeSet::<String>::new();
                while inbox.recv().is_ok() {
                    while inbox.recv_timeout(Duration::from_millis(140)).is_ok() {}
                    let (generation, open) = {
                        let now = shared.lock().unwrap();
                        if now.stopped {
                            break;
                        }
                        (now.generation, now.buffers.clone())
                    };
                    let mut reports = Reports::new();
                    let mut seen = BTreeSet::new();
                    for (path, doc) in &open {
                        reports.entry(doc.uri.clone()).or_default().0 = Some(doc.version);
                        if seen.contains(path) {
                            continue;
                        }
                        if shared.lock().unwrap().generation != generation {
                            break;
                        }
                        let index = Index::new(path, &open);
                        seen.extend(index.paths.iter().cloned());
                        match check(&index) {
                            Ok(output) => collect(&index, &output, &mut reports),
                            Err(e) => eprintln!("rustv lsp: {e}"),
                        }
                    }
                    let now = shared.lock().unwrap();
                    if now.stopped {
                        break;
                    }
                    if now.generation != generation {
                        continue;
                    }
                    for uri in &previous {
                        if !reports.contains_key(uri) {
                            let _ = publish(uri, None, &BTreeSet::new());
                        }
                    }
                    previous = reports.keys().cloned().collect();
                    for (uri, (version, errors)) in reports {
                        if publish(&uri, version, &errors).is_err() {
                            return;
                        }
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            state,
            changed,
            worker: Some(worker),
        })
    }
    pub fn update(&self, buffers: &Buffers) {
        let mut now = self.state.lock().unwrap();
        now.generation += 1;
        now.buffers.clone_from(buffers);
        let _ = self.changed.try_send(());
    }
    pub fn stop(&self) {
        self.state.lock().unwrap().stopped = true;
        let _ = self.changed.try_send(());
    }
}
impl Drop for Checker {
    fn drop(&mut self) {
        self.stop();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
