// SPDX-License-Identifier: GPL-3.0-only
//! A source-only check for applications, libraries and editor snapshots.
//! Only watch and editor processes retain a last successful interface.
use super::{
    compile_tokens, compile_with_report, constants::Source, source_diagnostics::Report,
    tokenize_file, Libraries, Result,
};
use std::collections::BTreeMap;
use std::ffi::OsString;
use std::ops::Range;
use std::path::{Path, PathBuf};

pub(super) type Buffers = BTreeMap<PathBuf, String>;

pub(super) fn load<'a>(
    args: &'a [OsString],
    buffers: Option<&Buffers>,
    assets: &mut super::assets::Assets,
    project: Option<&super::workspace::Project>,
) -> Result<Vec<(&'a Path, String)>> {
    let mut paths: Vec<_> = args.iter().map(Path::new).collect();
    paths.sort_by(|a, b| a.file_name().cmp(&b.file_name()).then_with(|| a.cmp(b)));
    if paths.is_empty() {
        return Err("check --fast needs a RustV project or source file".into());
    }
    paths
        .into_iter()
        .map(|file| {
            if file.extension().is_none_or(|ext| ext != "rv") {
                return Err(format!(
                    "{}: check --fast requires RustV sources. Use rustv check for native inputs",
                    file.display()
                ));
            }
            let source = match buffers {
                Some(files) => {
                    let text = files.get(file).cloned()
                        .ok_or_else(|| format!("missing editor buffer for {}", file.display()))?;
                    if text.contains("embed_") { assets.bind_buffer(file, project)?; }
                    text
                }
                None => assets.read_source(file, project)?,
            };
            Ok((file, source))
        })
        .collect()
}

pub(super) fn options(library: bool) -> Libraries {
    Libraries {
        frontend_only: true,
        host_declarations: library,
        complete_types: true,
        sdk_only: true,
        ..Libraries::default()
    }
}

fn entry_point(library: bool, libraries: &Libraries) -> Result<()> {
    if !library && !libraries.has_main {
        return Err("expected fn main(). Use rustv check --fast --lib to check functions without an entry point.".into());
    }
    Ok(())
}

pub(super) fn source_check(
    args: &[OsString],
    library: bool,
    buffers: Option<&Buffers>,
    report: Option<&Report>,
    ownership: &super::package_scope::Packages,
    target: Option<super::capabilities::Target>,
    project: Option<&super::workspace::Project>,
) -> Result<()> {
    let mut libraries = options(library);
    libraries.target = target;
    libraries.synchronous = target.is_some_and(|t| t.sync());
    libraries.ownership = ownership.clone();
    let sources = load(args, buffers, &mut libraries.assets, project)?;
    compile_with_report(&sources, &mut libraries, report)?;
    entry_point(library, &libraries)?;
    if libraries.has_host_functions {
        if let Some(report) = report {
            report.host.set(true);
        } else if buffers.is_none() {
            eprintln!("note: checked RustV host declarations. Compile the host to verify their implementations.");
        }
    }
    Ok(())
}

#[path = "recovery.rs"]
pub(super) mod recovery;

#[path = "dependencies.rs"]
mod dependencies;

#[cfg(not(rv_scanner))]
struct Header {
    start: usize,
    name: usize,
    open: usize,
    owner: Option<Box<str>>,
}

#[cfg(not(rv_scanner))]
pub(super) struct Body {
    pub open: usize,
    pub close: usize,
    pub external: bool,
}

#[cfg(not(rv_scanner))]
fn function_bodies(words: &mut Vec<String>, openings: Vec<usize>) -> Vec<Body> {
    let mut result = vec![];
    for open in openings {
        if words.get(open).map(String::as_str) != Some("{") {
            return vec![];
        }
        let mut depth = 1;
        let mut external = false;
        let mut close = open + 1;
        while let Some(word) = words.get(close) {
            match word.as_str() {
                "{" => depth += 1,
                "}" => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                "embed_text" | "embed_bytes" => external = true,
                _ => (),
            }
            close += 1;
        }
        if depth != 0 {
            return vec![];
        }
        result.push(Body {
            open,
            close,
            external,
        });
    }
    result
}

// Store exact source and byte ranges instead of trusting hashes or mtimes.
// The interface is a token list with the original source offsets. It retains
// constants, types, imports, defaults and the braces delimiting each function.
struct Snapshot {
    text: String,
    interface: Source,
    bodies: Vec<Range<usize>>,
    #[cfg(rv_scanner)]
    index: super::scanner::rv_EditIndex,
    #[cfg(not(rv_scanner))]
    headers: Vec<Header>,
    #[cfg(not(rv_scanner))]
    references: dependencies::References,
    external: bool,
}

struct Edit {
    file: Source,
    #[cfg(rv_scanner)]
    bodies: super::scanner::RvList<super::scanner::rv_FunctionBody>,
    #[cfg(not(rv_scanner))]
    bodies: Vec<Body>,
    snapshot: Snapshot,
}

impl Edit {
    #[cfg(rv_scanner)]
    fn read(path: &Path, text: &str, report: Option<&Report>) -> Result<Self> {
        use super::scanner::{rv_edit_snapshot, with_words};
        let mut file = tokenize_file(path, text, report)?;
        let (index, items) = with_words(&mut file.words, rv_edit_snapshot);
        let mut interface = Source::default();
        let mut ranges = Vec::with_capacity(items.len());
        let mut external = false;
        let mut first = 0;
        for item in items.elements() {
            let open = item.p_opening as usize;
            let close = item.p_closing as usize;
            interface.words.extend_from_slice(&file.words[first..=open]);
            interface.starts.extend_from_slice(&file.starts[first..=open]);
            interface.words.push("@elided".into());
            interface.starts.push(file.starts[open]);
            ranges.push(file.starts[open]..file.starts[close]);
            external |= item.p_external_input;
            first = close;
        }
        interface.words.extend_from_slice(&file.words[first..]);
        interface.starts.extend_from_slice(&file.starts[first..]);
        let snapshot = Snapshot {
            text: text.to_owned(),
            interface,
            bodies: ranges,
            index,
            external,
        };
        Ok(Self { file, bodies: items, snapshot })
    }

    #[cfg(not(rv_scanner))]
    fn read(path: &Path, text: &str, report: Option<&Report>) -> Result<Self> {
        let mut file = tokenize_file(path, text, report)?;
        let symbols: Vec<_> = super::symbols::source_symbols(&mut file.words)
            .into_iter()
            .filter(|item| {
                file.words[item.first] == "fn"
                    && file.words.get(item.end).is_some_and(|word| word == "{")
            })
            .collect();
        let openings = symbols.iter().map(|item| item.end).collect();
        let bodies = function_bodies(&mut file.words, openings);
        let mut interface = Source::default();
        let mut ranges = Vec::with_capacity(bodies.len());
        let mut headers = Vec::with_capacity(bodies.len());
        let mut uses = BTreeMap::<&str, Vec<usize>>::new();
        let mut first = 0;
        for (body, symbol) in bodies.iter().zip(symbols) {
            let start = if symbol.first > first && file.words[symbol.first - 1] == "pub" {
                symbol.first - 1
            } else {
                symbol.first
            };
            // Keep the spelling even when there is no matching declaration
            // yet. A later edit can introduce one in a different file.
            let index = headers.len();
            for word in &file.words[symbol.first + 2..body.close] {
                if super::modules::ident(word) {
                    let users = uses.entry(word).or_default();
                    if users.last() != Some(&index) {
                        users.push(index);
                    }
                }
            }
            let offset = interface.words.len();
            headers.push(Header {
                start: offset + (start - first),
                name: offset + (symbol.first - first) + 1,
                open: offset + (body.open - first),
                owner: (symbol.owner != 0).then(|| file.words[symbol.owner].as_str().into()),
            });
            interface
                .words
                .extend_from_slice(&file.words[first..=body.open]);
            interface
                .starts
                .extend_from_slice(&file.starts[first..=body.open]);
            // A reusable body is distinct from an actually empty source
            // block, which can be missing its declared return value.
            interface.words.push("@elided".into());
            interface.starts.push(file.starts[body.open]);
            ranges.push(file.starts[body.open]..file.starts[body.close]);
            first = body.close;
        }
        interface.words.extend_from_slice(&file.words[first..]);
        interface.starts.extend_from_slice(&file.starts[first..]);
        let snapshot = Snapshot {
            text: text.to_owned(),
            interface,
            bodies: ranges,
            headers,
            references: uses
                .into_iter()
                .map(|(name, users)| (name.into(), users.into_boxed_slice()))
                .collect(),
            external: bodies.iter().any(|body| body.external),
        };
        Ok(Self {
            file,
            bodies,
            snapshot,
        })
    }

    #[cfg(rv_scanner)]
    fn omit_unchanged(&mut self, old: &Snapshot, plan: Option<super::scanner::RvList<Option<u64>>>) -> usize {
        let mut first = 0;
        let mut out = Source::default();
        let reuse = super::scanner::rv_edit_omissions(
            self.bodies.clone(), plan,
            |before, after| {
                old.text[old.bodies[before as usize].clone()]
                    == self.snapshot.text[self.snapshot.bodies[after as usize].clone()]
            },
            |open, close| {
                let open = open as usize;
                out.words.extend(self.file.words[first..=open].iter_mut().map(std::mem::take));
                out.starts.extend_from_slice(&self.file.starts[first..=open]);
                out.words.push("@elided".into());
                out.starts.push(self.file.starts[open]);
                first = close as usize;
            },
        );
        if reuse > 0 {
            out.words.extend(self.file.words.drain(first..));
            out.starts.extend_from_slice(&self.file.starts[first..]);
            self.file = out;
        }
        reuse as usize
    }

    #[cfg(not(rv_scanner))]
    fn omit_unchanged(&mut self, old: &Snapshot, plan: Option<&[Option<usize>]>) -> usize {
        let mut reuse = 0;
        let mut first = 0;
        let mut out = Source::default();
        for (i, (body, after)) in self.bodies.iter().zip(&self.snapshot.bodies).enumerate() {
            let Some(index) = plan.map_or(Some(i), |row| row[i]) else {
                continue;
            };
            let before = &old.bodies[index];
            if !body.external && old.text[before.clone()] == self.snapshot.text[after.clone()] {
                out.words.extend(
                    self.file.words[first..=body.open]
                        .iter_mut()
                        .map(std::mem::take),
                );
                out.starts
                    .extend_from_slice(&self.file.starts[first..=body.open]);
                out.words.push("@elided".into());
                out.starts.push(after.start);
                first = body.close;
                reuse += 1;
            }
        }
        if reuse > 0 {
            out.words.extend(self.file.words.drain(first..));
            out.starts.extend_from_slice(&self.file.starts[first..]);
            self.file = out;
        }
        reuse
    }
}

#[derive(Default)]
pub(super) struct Session {
    pub target: Option<super::capabilities::Target>,
    clean: BTreeMap<PathBuf, Snapshot>,
    ownership: super::package_scope::Packages,
    pub reused: usize,
}

impl Session {
    // Keep source handles in the host. RustV selects which snapshots
    // need fresh tokens and pairs reusable bodies with prior slots.
    #[cfg(rv_scanner)]
    fn session_tokens(
        &mut self, files: &[(&Path, String)], report: Option<&Report>,
    ) -> Result<(Vec<Source>, Vec<Option<Edit>>)> {
        use super::scanner::{rv_edit_session, rv_edit_state, rv_EditAction as Action, RvList};
        let mut edits = Vec::with_capacity(files.len());
        let mut states = Vec::with_capacity(files.len());
        for (path, text) in files {
            let old = self.clean.get(*path);
            let mut change = None;
            let state = rv_edit_state(
                old.map(|o| o.external), || old.is_some_and(|o| o.text == *text),
                || {
                    let edit = Edit::read(path, text, report)?;
                    let same = old.is_some_and(|o| {
                        o.interface.words == edit.snapshot.interface.words && o.bodies.len() == edit.bodies.len()
                    });
                    change = Some(edit);
                    Ok(same)
                },
            )?;
            states.push(state);
            edits.push(change);
        }
        let actions = rv_edit_session(RvList::new(states), self.clean.len() as u64, || {
            let pairs = files.iter().zip(&edits).map(|((path, _), edit)| {
                let old = self.clean.get(*path)?;
                Some((old, edit.as_ref().map_or(old, |e| &e.snapshot)))
            }).collect::<Option<Vec<_>>>()?;
            dependencies::reuse(&pairs)
        });
        let mut tokens = Vec::with_capacity(files.len());
        for (((path, text), change), action) in files.iter().zip(&mut edits).zip(actions.into_vec()) {
            let file = match action {
                Action::v_Full => match change {
                    Some(edit) => std::mem::take(&mut edit.file),
                    None => tokenize_file(path, text, report)?,
                },
                Action::v_Saved => {
                    let old = &self.clean[*path];
                    self.reused += old.bodies.len();
                    old.interface.clone()
                }
                Action::v_Compare(refresh, plan) => {
                    if refresh { *change = Some(Edit::read(path, text, report)?); }
                    let edit = change.as_mut().expect("refreshed source");
                    self.reused += edit.omit_unchanged(&self.clean[*path], plan);
                    std::mem::take(&mut edit.file)
                }
            };
            tokens.push(file);
        }
        Ok((tokens, edits))
    }

    #[cfg(not(rv_scanner))]
    fn session_tokens(
        &mut self, files: &[(&Path, String)], report: Option<&Report>,
    ) -> Result<(Vec<Source>, Vec<Option<Edit>>)> {
        let mut same = files.len() == self.clean.len();
        let mut edits = Vec::with_capacity(files.len());
        for (path, text) in files {
            let old = self.clean.get(*path);
            if old.is_some_and(|o| !o.external && o.text == *text) {
                edits.push(None);
                continue;
            }
            let edit = Edit::read(path, text, report)?;
            same &= old.is_some_and(|o| {
                o.interface.words == edit.snapshot.interface.words
                    && o.bodies.len() == edit.bodies.len()
            });
            edits.push(Some(edit));
        }
        // Build the reference graph only on a changed interface. Leave the
        // common single-body edit on its cheaper exact comparison path.
        let mut plans = None;
        if !same && self.clean.len() == files.len() {
            let pairs = files
                .iter()
                .zip(&edits)
                .map(|((path, _), edit)| {
                    let old = self.clean.get(*path)?;
                    Some((old, edit.as_ref().map_or(old, |e| &e.snapshot)))
                })
                .collect::<Option<Vec<_>>>();
            plans = pairs.as_deref().and_then(dependencies::reuse);
        }
        let mut tokens = Vec::with_capacity(files.len());
        for (i, ((path, text), change)) in files.iter().zip(&mut edits).enumerate() {
            let plan = plans.as_ref().map(|rows| rows[i].as_slice());
            if change.is_none() && plan.is_some_and(|row| row.iter().any(Option::is_none)) {
                *change = Some(Edit::read(path, text, report)?);
            }
            let file = match change {
                Some(edit) => {
                    if same || plan.is_some() {
                        self.reused += edit.omit_unchanged(&self.clean[*path], plan);
                    }
                    std::mem::take(&mut edit.file)
                }
                None if same || plan.is_some() => {
                    let old = &self.clean[*path];
                    self.reused += old.bodies.len();
                    old.interface.clone()
                }
                None => tokenize_file(path, text, report)?,
            };
            tokens.push(file);
        }
        Ok((tokens, edits))
    }

    pub fn check(
        &mut self,
        args: &[OsString],
        library: bool,
        buffers: Option<&Buffers>,
        report: Option<&Report>,
        ownership: &super::package_scope::Packages,
        project: Option<&super::workspace::Project>,
    ) -> Result<()> {
        self.reused = 0;
        if &self.ownership != ownership {
            self.clean.clear();
            self.ownership = ownership.clone();
        }
        let mut libraries = options(library);
        let files = load(args, buffers, &mut libraries.assets, project)?;
        let (tokens, edits) = self.session_tokens(&files, report)?;
        libraries.target = self.target;
        libraries.synchronous = self.target.is_some_and(|t| t.sync());
        libraries.ownership = ownership.clone();
        compile_tokens(&files, &mut libraries, tokens, report)?;
        entry_point(library, &libraries)?;
        // Failed edits never replace the last valid project.
        self.clean = files
            .into_iter()
            .zip(edits)
            .map(|((path, _), edit)| {
                let snapshot = edit
                    .map(|e| e.snapshot)
                    .unwrap_or_else(|| self.clean.remove(path).unwrap());
                (path.to_owned(), snapshot)
            })
            .collect();
        Ok(())
    }
}
