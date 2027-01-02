// SPDX-License-Identifier: GPL-3.0-only
//! Debounce diagnostics on a single worker. An isolated frontend process
//! retains the most recent successful check. Verification of edits still
//! uses a fresh full compiler. Neither process writes to the source tree.
#[cfg(rv_scanner)]
use super::super::scanner;
#[cfg(not(rv_scanner))]
use super::{index::Document, protocol::quote};
use super::super::{capabilities::Target, package_scope::Packages, EditorSnapshot};
use super::{
    driver_path,
    index::Index,
    json,
    protocol,
    Buffers, Result,
};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdout, Command, Stdio};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const LIMIT: usize = 64 * 1024 * 1024;

pub(super) fn snapshot(types: bool) -> Result<()> {
    let mut data = vec![];
    std::io::stdin()
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() > LIMIT {
        return Err("editor project exceeds 64 MiB".into());
    }
    let snapshot = decode(&data)?;
    if types {
        let args: Vec<_> = snapshot
            .files
            .keys()
            .map(|p| p.as_os_str().to_owned())
            .collect();
        let report = super::super::type_report::inspect(
            &args,
            Some(&snapshot.files),
            true,
            &snapshot.ownership,
            None,
        )?;
        print!("{report}");
        return Ok(());
    }
    let mut args = vec!["check".into(), "--lib".into()];
    args.extend(snapshot.files.keys().map(|p| p.as_os_str().to_owned()));
    super::super::run_compiler(args, None, Some(&snapshot))
}

#[cfg(not(rv_scanner))]
fn valid_key(key: &str) -> bool {
    (1..=96).contains(&key.len())
        && !key.starts_with('-')
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

#[cfg(not(rv_scanner))]
fn route(name: &str) -> Result<String> {
    if name.split('.').take(65).count() > 64 || !name.split('.').all(valid_key) {
        return Err("invalid editor package path".into());
    }
    Ok(name.into())
}

#[cfg(rv_scanner)]
fn decode(data: &[u8]) -> Result<EditorSnapshot> {
    let mut ownership = Packages::default();
    let mut files = BTreeMap::new();
    scanner::rv_editor_snapshot(
        json::parse(data)?,
        |name| {
            let path = std::path::Path::new(&name);
            path.is_absolute() && path.extension().is_some_and(|e| e == "rv") && !path.is_dir()
        },
        |owner, key, target| ownership.edges.entry(owner).or_default().insert(key, target).is_none(),
        |name, src, owner| {
            let path = PathBuf::from(name);
            if !owner.is_empty() { ownership.owners.insert(path.clone(), owner); }
            files.insert(path, src).is_none()
        },
    )?;
    Ok(EditorSnapshot { files, ownership })
}

#[cfg(not(rv_scanner))]
// Standalone clients can still send plain [file, text] pairs. Projects add
// an owner path and, once per package, its direct dependency bindings.
fn decode(data: &[u8]) -> Result<EditorSnapshot> {
    let mut ownership = Packages::default();
    let mut files = BTreeMap::new();
    for entry in json::parse(data)?.list()? {
        let [name, src, meta @ ..] = entry.list()? else {
            return Err("expected a file and its text".into());
        };
        let path = PathBuf::from(name.text()?);
        if !path.is_absolute() || path.extension().is_none_or(|e| e != "rv") || path.is_dir() {
            return Err("expected an absolute RustV filename".into());
        }
        match meta {
            [] => (),
            [owner, edges] => {
                let owner = owner.text()?;
                if !owner.is_empty() {
                    ownership.owners.insert(path.clone(), route(owner)?);
                }
                for pair in edges.list()? {
                    let [name, target] = pair.list()? else {
                        return Err("invalid editor dependency".into());
                    };
                    let name = name.text()?;
                    if !valid_key(name)
                        || ownership
                            .edges
                            .entry(owner.into())
                            .or_default()
                            .insert(name.into(), route(target.text()?)?)
                            .is_some()
                    {
                        return Err("invalid or repeated editor dependency".into());
                    }
                }
            }
            _ => return Err("expected an owner and dependency list".into()),
        }
        if files.insert(path, src.text()?.to_owned()).is_some() {
            return Err("duplicate editor file".into());
        }
    }
    if files.is_empty() {
        return Err("empty editor snapshot".into());
    }
    Ok(EditorSnapshot { files, ownership })
}

#[cfg(rv_scanner)]
pub(super) fn encode(index: &Index) -> Result<String> {
    let project = !index.ownership.edges.is_empty();
    scanner::rv_editor_encode(
        index.paths.len() as u64, LIMIT as u64, project,
        |i| {
            let path = &index.paths[i as usize];
            let file = index.files.get(path).ok_or("missing project file")?;
            let name = path.to_str().ok_or("expected UTF-8 file name")?;
            let owner = if project { index.ownership.owner(path) } else { "" };
            Ok((name.to_owned(), file.text.clone(), owner.to_owned()))
        },
        |owner| scanner::RvList::new(
            index.ownership.edges.get(&owner).into_iter().flatten()
                .map(|(k, v)| (k.clone(), v.clone())).collect()
        ),
    )
}

#[cfg(not(rv_scanner))]
pub(super) fn encode(index: &Index) -> Result<String> {
    let mut body = String::from("[");
    let mut sent = BTreeSet::new();
    for path in &index.paths {
        let file = index.files.get(path).ok_or("missing project file")?;
        if body.len() > 1 {
            body.push(',');
        }
        body.push_str(&format!(
            "[{},{}",
            quote(path.to_str().ok_or("expected UTF-8 file name")?),
            quote(&file.text)
        ));
        if !index.ownership.edges.is_empty() {
            let owner = index.ownership.owner(path);
            let mut bindings = vec![];
            if sent.insert(owner) {
                if let Some(edges) = index.ownership.edges.get(owner) {
                    for (key, target) in edges {
                        bindings.push(format!("[{},{}]", quote(key), quote(target)));
                    }
                }
            }
            body.push_str(&format!(",{},[{}]", quote(owner), bindings.join(",")));
        }
        body.push(']');
    }
    body.push(']');
    if body.len() > LIMIT {
        return Err("editor project exceeds 64 MiB".into());
    }
    Ok(body)
}

pub(super) fn compiler(index: &Index) -> Result<std::process::Output> {
    run_snapshot(&encode(index)?, false)
}

pub(super) fn run_snapshot(body: &str, types: bool) -> Result<std::process::Output> {
    let command = if types {
        "--types-snapshot"
    } else {
        "--check-snapshot"
    };
    let mut compiler = Command::new(driver_path()?)
        .args(["lsp", command])
        .stdin(Stdio::piped())
        .stdout(if types { Stdio::piped() } else { Stdio::null() })
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let sent = compiler.stdin.take().unwrap().write_all(body.as_bytes());
    let output = compiler.wait_with_output().map_err(|e| e.to_string())?;
    sent.map_err(|e| e.to_string())?;
    Ok(output)
}

pub(super) fn stream(target: Option<Target>) -> Result<()> {
    let mut input = std::io::stdin().lock();
    let mut session = super::super::frontend::Session::default();
    session.target = target;
    while let Some(data) = protocol::read_limit(&mut input, LIMIT)? {
        let snapshot = decode(&data)?;
        let args: Vec<_> = snapshot
            .files
            .keys()
            .map(|path| path.as_os_str().to_owned())
            .collect();
        let report = super::super::source_diagnostics::Report::default();
        let errors = session
            .check(
                &args,
                true,
                Some(&snapshot.files),
                Some(&report),
                &snapshot.ownership,
                None,
            )
            .err()
            .unwrap_or_default();
        let diagnostics = report.take((!errors.is_empty()).then_some(errors.as_str()));
        #[cfg(rv_scanner)]
        protocol::send(&scanner::rv_editor_report(errors, session.reused as u64, diagnostics))?;
        #[cfg(not(rv_scanner))]
        protocol::send(&format!(
            r#"{{"errors":{},"reused":{},"diagnostics":[{diagnostics}]}}"#,
            quote(&errors),
            session.reused
        ))?;
    }
    Ok(())
}

struct Frontend {
    child: Child,
    output: BufReader<ChildStdout>,
}

impl Frontend {
    fn start(target: Option<Target>) -> Result<Self> {
        let mut child = Command::new(driver_path()?)
            .args(["lsp", "--check-stream"])
            .args(target.into_iter().flat_map(|t| ["--for", t.name()]))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        let output = BufReader::new(child.stdout.take().unwrap());
        Ok(Self { child, output })
    }

    fn request(&mut self, body: &str) -> Result<json::Value> {
        protocol::write_message(self.child.stdin.as_mut().unwrap(), body)?;
        let reply = protocol::read_limit(&mut self.output, LIMIT)?.ok_or("frontend stopped")?;
        json::parse(&reply)
    }
}

impl Drop for Frontend {
    fn drop(&mut self) {
        self.child.stdin.take();
        let _ = self.child.wait();
    }
}

fn needs_full_check(index: &Index, target: Option<Target>) -> bool {
    // Standard packages travel in the same catalog as the editor. Keep
    // custom packages on the full check path and never start Cargo here.
    #[cfg(rv_scanner)]
    let separate = index.files.values().any(|doc| {
        scanner::rv_editor_separate(
            target.is_some(), doc.names.len() as u64,
            |i| doc.word(i as usize) == "use", |i| doc.word(i as usize).to_owned(),
            |package| super::super::semantic_types::sdk_package(&package),
        )
    });
    #[cfg(not(rv_scanner))]
    let separate = target.is_none() && index.files.values().any(|doc| {
        doc.names.windows(3).any(|words| {
            words[0] == "use"
                && (words[1] == "rust"
                    || words[1] == "sdk" && !super::super::semantic_types::sdk_package(&words[2]))
        })
    });
    separate
}

fn check(index: &mut Index, frontend: &mut Option<Frontend>, reports: &mut Reports,
         target: Option<Target>) -> Result<()> {
    if needs_full_check(index, target) {
        // Errors can be in any other file in the same project.
        for doc in index.files.values_mut() { doc.scan(); }
        collect(
            index,
            &String::from_utf8_lossy(&compiler(index)?.stderr),
            reports,
        );
        return Ok(());
    }
    let body = encode(index)?;
    if frontend.is_none() {
        *frontend = Some(Frontend::start(target)?);
    }
    let reply = frontend.as_mut().unwrap().request(&body);
    if reply.is_err() {
        // A rejected frame can leave a writer blocked in a full pipe.
        let _ = frontend.as_mut().unwrap().child.kill();
        *frontend = None;
    }
    collect_source(index, &reply?, reports)
}

#[cfg(rv_scanner)]
fn collect_source(index: &Index, result: &json::Value, reports: &mut Reports) -> Result<()> {
    scanner::rv_editor_source_reports(
        result.clone(), usize::MAX as u64,
        |path| index.files.contains_key(std::path::Path::new(&path)),
        |path, start, end| {
            let doc = index.files.get(std::path::Path::new(&path))?;
            doc.text.get(start as usize..end as usize)?;
            Some((doc.uri.clone(), doc.lines.range(&doc.text, start as usize, end as usize)))
        },
        |uri, item| { reports.entry(uri).or_default().1.insert(item); },
    )
}

#[cfg(not(rv_scanner))]
// Convert offsets only at the protocol boundary. A filename (or the source
// line in a diagnostic) may itself contain colons, spaces or Unicode.
fn source_location<'a>(
    index: &'a Index,
    location: &json::Value,
) -> Result<Option<(&'a Document, String)>> {
    if matches!(location, json::Null) {
        return Ok(None);
    }
    let path = std::path::Path::new(location.field("path")?.text()?);
    let Some(doc) = index.files.get(path) else {
        return Ok(None);
    };
    let start = location.field("start")?.uint()?;
    let end = location.field("end")?.uint()?;
    if doc.text.get(start..end).is_none() {
        return Ok(None);
    }
    Ok(Some((doc, doc.lines.range(&doc.text, start, end))))
}

#[cfg(not(rv_scanner))]
fn collect_source(index: &Index, result: &json::Value, reports: &mut Reports) -> Result<()> {
    for row in result.field("diagnostics")?.list()? {
        let Some((doc, range)) = source_location(index, row.field("location")?)? else {
            continue;
        };
        let mut message = row.field("message")?.text()?.to_owned();
        for hint in row.field("help")?.list()? {
            message.push('\n');
            message.push_str(hint.text()?);
        }
        let code = match row.field("code")? {
            json::Text(value) => format!(r#","code":{}"#, quote(value)),
            _ => String::new(),
        };
        let mut related = vec![];
        for note in row.field("related")?.list()? {
            let Some((file, site)) = source_location(index, note.field("location")?)? else {
                continue;
            };
            related.push(format!(
                r#"{{"location":{{"uri":{},"range":{site}}},"message":{}}}"#,
                quote(&file.uri),
                quote(note.field("message")?.text()?)
            ));
        }
        let item = format!(
            r#"{{"range":{range},"severity":1,"source":"RustV","message":{}{code},"relatedInformation":[{}]}}"#,
            quote(&message),
            related.join(",")
        );
        reports.entry(doc.uri.clone()).or_default().1.insert(item);
    }
    Ok(())
}

#[cfg(not(rv_scanner))]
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

#[cfg(rv_scanner)]
fn collect(index: &Index, output: &str, reports: &mut Reports) {
    let (paths, documents): (Vec<_>, Vec<_>) = index.files.iter()
        .filter_map(|(path, doc)| Some((path.to_str()?.to_owned(), doc))).unzip();
    scanner::rv_editor_output(
        output.to_owned(), scanner::RvList::new(paths), usize::MAX as u64,
        |i, line, column| {
            let doc = documents[i as usize];
            let start = doc.lines.scalar(&doc.text, line as usize, column as usize);
            let token = doc.token(start).map(|n| doc.end(n) as u64);
            let end = scanner::rv_editor_message_range(start as u64, token, || {
                doc.text[start..].chars().next().map_or(0, char::len_utf8) as u64
            });
            (doc.uri.clone(), doc.lines.range(&doc.text, start, end as usize))
        },
        |uri, item| { reports.entry(uri).or_default().1.insert(item); },
    )
}

#[cfg(not(rv_scanner))]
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

#[cfg(rv_scanner)]
fn publish(uri: &str, version: Option<usize>, errors: &BTreeSet<String>) -> Result<()> {
    protocol::send(&scanner::rv_editor_publish(
        uri.to_owned(), version.map(|v| v as u64), scanner::RvList::new(errors.iter().cloned().collect()),
    ))
}

#[cfg(not(rv_scanner))]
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
    reports: Reports,
    generation: u64,
    due: Option<Instant>,
    stopped: bool,
}

#[derive(Default)]
struct Updates {
    latest: Mutex<Latest>,
    changed: Condvar,
}

impl Updates {
    fn next(&self) -> Option<(u64, Buffers)> {
        let mut now = self.latest.lock().unwrap();
        while !now.stopped {
            let Some(due) = now.due else {
                now = self.changed.wait(now).unwrap();
                continue;
            };
            // An edit can arrive during a slow check. Count time already
            // spent waiting for the worker toward the coalescing delay.
            let remaining = due.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                now.due = None;
                return Some((now.generation, now.buffers.clone()));
            }
            now = self.changed.wait_timeout(now, remaining).unwrap().0;
        }
        None
    }
}

pub(super) struct Checker {
    state: Arc<Updates>,
    worker: Option<std::thread::JoinHandle<()>>,
}

impl Checker {
    pub fn start(target: Option<Target>) -> Result<Self> {
        let state = Arc::new(Updates::default());
        let shared = state.clone();
        let worker = std::thread::Builder::new()
            .name("rustv-check".into())
            .spawn(move || {
                #[cfg(rv_scanner)]
                let mut previous = scanner::RvList::new(Vec::new());
                #[cfg(not(rv_scanner))]
                let mut previous = BTreeSet::<String>::new();
                let mut frontend = None;
                let mut documents = BTreeMap::new();
                while let Some((generation, open)) = shared.next() {
                    let mut reports = Reports::new();
                    let mut refreshed = BTreeMap::new();
                    #[cfg(rv_scanner)]
                    {
                        // A slot is stable only for this snapshot. Keep native
                        // paths in the host even when they are not Unicode.
                        let paths: Vec<_> = open.keys().collect();
                        for doc in open.values() {
                            reports.entry(doc.uri.clone()).or_default().0 = Some(doc.version);
                        }
                        let prepared = std::cell::Cell::new(None);
                        scanner::rv_editor_check_batch(
                            paths.len() as u64,
                            || {
                                let latest = shared.latest.lock().unwrap();
                                !latest.stopped && latest.generation == generation
                            },
                            |slot| {
                                let index = Index::for_check(paths[slot as usize], &open, &mut documents, target.is_some());
                                let covered = index.paths.iter().filter_map(|file| {
                                    paths.binary_search(&file).ok().map(|i| i as u64)
                                }).collect();
                                prepared.set(Some(index));
                                scanner::RvList::new(covered)
                            },
                            || {
                                let mut index = prepared.take().expect("prepared diagnostic index");
                                if let Err(e) = check(&mut index, &mut frontend, &mut reports, target) {
                                    eprintln!("rustv lsp: {e}");
                                }
                                refreshed.extend(index.files);
                            },
                        );
                    }
                    #[cfg(not(rv_scanner))]
                    {
                        let mut seen = BTreeSet::new();
                        for (path, doc) in &open {
                            reports.entry(doc.uri.clone()).or_default().0 = Some(doc.version);
                            if seen.contains(path) {
                                continue;
                            }
                            if shared.latest.lock().unwrap().generation != generation {
                                break;
                            }
                            let mut index = Index::for_check(path, &open, &mut documents, target.is_some());
                            if shared.latest.lock().unwrap().generation != generation { break; }
                            seen.extend(index.paths.iter().cloned());
                            if let Err(e) = check(&mut index, &mut frontend, &mut reports, target) {
                                eprintln!("rustv lsp: {e}");
                            }
                            refreshed.extend(index.files);
                        }
                    }
                    documents = refreshed;
                    if documents.is_empty() {
                        frontend = None;
                    }
                    let mut now = shared.latest.lock().unwrap();
                    if now.stopped {
                        break;
                    }
                    if now.generation != generation {
                        continue;
                    }
                    #[cfg(rv_scanner)]
                    {
                        let mut rows = reports.iter();
                        let Some(sent) = scanner::rv_editor_notifications(
                            previous, |uri| reports.contains_key(&uri),
                            |uri| { let _ = publish(&uri, None, &BTreeSet::new()); },
                            || rows.next().map(|(uri, (version, errors))| {
                                (uri.clone(), publish(uri, *version, errors).is_ok())
                            }),
                        ) else { return; };
                        previous = sent;
                    }
                    #[cfg(not(rv_scanner))]
                    {
                        for uri in &previous {
                            if !reports.contains_key(uri) {
                                let _ = publish(uri, None, &BTreeSet::new());
                            }
                        }
                        previous = reports.keys().cloned().collect();
                        for (uri, (version, errors)) in &reports {
                            if publish(uri, *version, errors).is_err() {
                                return;
                            }
                        }
                    }
                    now.reports = reports;
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self {
            state,
            worker: Some(worker),
        })
    }
    // A client can return only part of a diagnostic or keep it across
    // edits. Only the current check can supply a replacement.
    pub fn published(&self, uri: &str) -> BTreeSet<String> {
        let state = self.state.latest.lock().unwrap();
        match state.reports.get(uri) {
            Some((Some(_), reports)) => reports.clone(),
            _ => BTreeSet::new(),
        }
    }

    pub fn update(&self, buffers: &Buffers) {
        let mut now = self.state.latest.lock().unwrap();
        now.generation += 1;
        now.reports.clear();
        now.buffers.clone_from(buffers);
        // Respond promptly to a single edit. When updates pile up,
        // allow the burst to settle before starting the next check.
        #[cfg(rv_scanner)]
        let delay = scanner::rv_editor_check_delay(now.due.is_some());
        #[cfg(not(rv_scanner))]
        let delay = if now.due.is_some() { 18 } else { 2 };
        now.due = Some(Instant::now() + Duration::from_millis(delay));
        self.state.changed.notify_one();
    }
    pub fn stop(&self) {
        self.state.latest.lock().unwrap().stopped = true;
        self.state.changed.notify_one();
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

// Edit reviews run on demand, independently of the live diagnostics
// worker. The worker owns a single request and one bounded queue slot.
// It never updates published diagnostics, hints or open documents.
struct EditCheck {
    id: String,
    path: PathBuf,
    proposed: String,
    #[cfg(rv_scanner)]
    include_fix: bool,
    open: Buffers,
}

#[derive(Default)]
pub(super) struct EditChecks {
    worker: Option<(std::sync::mpsc::SyncSender<EditCheck>, std::thread::JoinHandle<()>)>,
}

impl EditChecks {
    pub(super) fn submit(&mut self, id: &str, params: &json::Value, open: &Buffers,
                         target: Option<Target>) -> Result<()> {
        let (doc, uri, path) = super::file(params)?;
        #[cfg(rv_scanner)]
        let (proposed, include_fix) = {
            let current = open.get(&path).filter(|b| b.uri == uri).map(|b| b.version as u64);
            let mut buffers = open.values();
            scanner::rv_editor_check_edit(
                doc.clone(), params.clone(), usize::MAX as u64, current, LIMIT as u64,
                || buffers.next().map(|buffer| buffer.text.len() as u64),
            )?
        };
        #[cfg(not(rv_scanner))]
        let proposed = {
            let version = doc.field("version")?.uint()?;
            let proposed = params.field("text")?.text()?;
            let Some(buffer) = open.get(&path).filter(|b| b.uri == uri) else {
                return Err("open the RustV document before checking an edit".into());
            };
            if buffer.version != version {
                return Err("the document changed before the edit check".into());
            }
            if open.values().map(|b| b.text.len()).sum::<usize>() > LIMIT {
                return Err("editor project exceeds 64 MiB".into());
            }
            proposed.to_owned()
        };
        if self.worker.is_none() {
            let (tx, rx) = std::sync::mpsc::sync_channel::<EditCheck>(1);
            let join = std::thread::Builder::new().name("rustv-edit-check".into()).spawn(move || {
                for task in rx {
                    let result = task.run(target);
                    #[cfg(rv_scanner)]
                    let sent = protocol::send(&scanner::rv_editor_reply(task.id, result));
                    #[cfg(not(rv_scanner))]
                    let sent = match result {
                        Ok(value) => super::answer(&task.id, &format!(r#""result":{value}"#)),
                        Err(e) => super::error(&task.id, -32602, &e),
                    };
                    if sent.is_err() { break; }
                }
            }).map_err(|e| e.to_string())?;
            self.worker = Some((tx, join));
        }
        self.worker.as_ref().unwrap().0.try_send(EditCheck {
            id: id.to_owned(), path, proposed, open: open.clone(),
            #[cfg(rv_scanner)]
            include_fix,
        }).map_err(|_| "an edit check is still pending, try again shortly".into())
    }

    pub(super) fn stop(&mut self) {
        if let Some((tx, worker)) = self.worker.take() {
            drop(tx);
            let _ = worker.join();
        }
    }
}

impl Drop for EditChecks {
    fn drop(&mut self) { self.stop(); }
}

impl EditCheck {
    fn run(&self, target: Option<Target>) -> Result<String> {
        // Discover packages and read disk once. A dependency cannot
        // change between the two checks. Only the selected overlay differs.
        let mut index = Index::for_check(&self.path, &self.open, &mut BTreeMap::new(), false);
        if !index.owned.contains(&self.path) || !index.paths.contains(&self.path) {
            return Err("the edit is outside a complete project snapshot".into());
        }
        let original = &self.open[&self.path];
        let version = original.version;
        let files = index.paths.len();
        let mut frontend = Frontend::start(target)?;
        let (before, _, _) = preview_report(&index, &mut frontend)?;
        let proposal = super::index::Document::check_imports(original.uri.clone(), self.proposed.clone());
        index.files.insert(self.path.clone(), proposal);
        let (after, _total, _reports) = preview_report(&index, &mut frontend)?;
        #[cfg(rv_scanner)]
        let fix = if self.include_fix && _total == 1 && self.proposed.len() <= 1024 * 1024 {
            self.correction(&mut index, &mut frontend, &original.uri, _reports).unwrap_or_default()
        } else { String::new() };
        #[cfg(not(rv_scanner))]
        let fix = "";
        Ok(format!(r#"{{"version":{version},"files":{files},"before":{before},"after":{after}{fix}}}"#))
    }

    #[cfg(rv_scanner)]
    fn correction(&self, index: &mut Index, frontend: &mut Frontend, uri: &str, reports: Reports) -> Option<String> {
        use super::{fixes, index::Document, protocol::Position};
        let error = reports.get(uri)?.1.first()?;
        let issue = json::parse(error.as_bytes()).ok()?;
        let doc = Document::new(uri.to_owned(), self.proposed.clone());
        let span = |(title, edit): (String, fixes::Edit)| {
            (title, edit.span.start as u64, edit.span.end as u64, edit.text)
        };
        scanner::rv_editor_proposal_fix(
            issue, self.proposed.clone(), usize::MAX as u64, doc.starts.len() as u64,
            |line, character| doc.lines.offset(&doc.text, Position {
                line: line as usize, character: character as usize,
            }) as u64,
            |i| doc.offset(i as usize) as u64, |i| doc.end(i as usize) as u64,
            |i, item| fixes::semicolon(&doc, i as usize, &item).map(span),
            |i, message| fixes::suggestion(&doc, i as usize, &message).map(span),
            |start, end| doc.lines.range(&doc.text, start as usize, end as usize),
            |corrected| {
                index.files.insert(self.path.clone(), Document::check_imports(uri.to_owned(), corrected));
                matches!(preview_report(index, frontend), Ok((_, 0, _)))
            },
        )
    }
}

fn preview_report(index: &Index, frontend: &mut Frontend) -> Result<(String, usize, Reports)> {
    // Preview is strictly a frontend operation, even for a proposal
    // that tries to introduce a new native package.
    if needs_full_check(index, None) {
        return Err("use the project check for custom native packages".into());
    }
    let result = match frontend.request(&encode(index)?) {
        Ok(value) => value,
        Err(e) => {
            let _ = frontend.child.kill();
            return Err(e);
        }
    };
    let mut reports = Reports::new();
    collect_source(index, &result, &mut reports)?;
    let total: usize = reports.values().map(|(_, errors)| errors.len()).sum();
    if total == 0 && !result.field("errors")?.text()?.is_empty() {
        return Err("the compiler reported an error without a source location".into());
    }
    let mut rows = reports.iter().flat_map(|(uri, (_, errors))| errors.iter().map(move |e| (uri, e)));
    #[cfg(rv_scanner)]
    let report = scanner::rv_editor_edit_report(total as u64,
        || rows.next().map(|(uri, error)| (uri.clone(), error.clone())));
    #[cfg(not(rv_scanner))]
    let report = {
        let mut items = String::new();
        for (uri, error) in rows.by_ref().take(64) {
            let comma = if items.is_empty() { "" } else { "," };
            let row = format!(r#"{comma}{{"uri":{},"diagnostic":{error}}}"#, protocol::quote(uri));
            if items.len() + row.len() > 256 * 1024 { break; }
            items.push_str(&row);
        }
        format!(r#"{{"total":{total},"items":[{items}]}}"#)
    };
    Ok((report, total, reports))
}
