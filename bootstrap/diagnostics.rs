// SPDX-License-Identifier: GPL-3.0-only
//! A side table for diagnostics from the native and WebAssembly backends.
//! Never annotate generated code. Emitted modules, cache keys and executable
//! contents must be independent of compiler diagnostics.
use super::json;
#[cfg(rv_scanner)]
use super::scanner::{rv_backend_output, rv_backend_report, rv_BackendFeedback, rv_BackendSite};
use std::io::{BufRead, BufReader, Write};
#[cfg(not(rv_scanner))]
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

#[cfg(rv_scanner)]
use super::scanner::{rv_TraceRange as Span, rv_TraceChunk as Fragment, RvList};

#[cfg(not(rv_scanner))]
struct Span {
    generated: Range<usize>,
    tokens: Range<usize>,
}

#[cfg(not(rv_scanner))]
struct Fragment {
    rendered: String,
    spans: Vec<Span>,
}

#[cfg(rv_scanner)]
#[path = "trace_binding.rs"]
mod trace_binding;
#[cfg(rv_scanner)]
pub(super) use trace_binding::Trace;

#[cfg(not(rv_scanner))]
#[derive(Default)]
pub(super) struct Trace {
    pending: Vec<Fragment>,
}

#[cfg(not(rv_scanner))]
impl Trace {
    fn finish(mut self) -> Option<Fragment> { self.pending.pop() }

    // Late callback types can resize parameter lists. Retain the original
    // source ranges for the callback body and every expression after it.
    pub(super) fn resolve_inputs(&mut self, inputs: &super::semantic_types::Inputs) {
        for fragment in &mut self.pending {
            let Some(adjust) = inputs.apply(&mut fragment.rendered) else { continue; };
            for span in &mut fragment.spans {
                span.generated = adjust(span.generated.start)..adjust(span.generated.end);
            }
        }
    }

    // A reordered call generates two pieces in different orders. Match
    // the initializers in source order and the actual call in parameter
    // order. Both a temporary and its use refer to the value the caller
    // wrote. Keep callback body spans with the inline callback.
    pub(super) fn named_arguments(
        &mut self, tokens: Range<usize>, order: &[usize], setup: &str, values: &[String],
    ) {
        let first = self.pending.partition_point(|part|
            part.spans.last().unwrap().tokens.start < tokens.start);
        if self.pending.len() - first != order.len() {
            return; // Fall back to the enclosing call if an argument was rewritten.
        }
        let mut initializers = Trace::default();
        let mut arguments = Trace::default();
        let mut sorted: Vec<_> = (0..values.len()).map(|_| None).collect();
        for (&position, part) in order.iter().zip(self.pending.drain(first..)) {
            let rendered = &values[position];
            let value = if *rendered == part.rendered {
                part
            } else {
                let tokens = part.spans.last().unwrap().tokens.clone();
                initializers.pending.push(part);
                Fragment {
                    rendered: rendered.clone(),
                    spans: vec![Span { generated: 0..rendered.len(), tokens }],
                }
            };
            sorted[position] = Some(value);
        }
        initializers.record(tokens.clone(), setup);
        arguments.pending.extend(sorted.into_iter().flatten());
        arguments.record(tokens, &values.join(","));
        self.pending.extend(initializers.pending);
        self.pending.extend(arguments.pending);
    }

    // A direct read replaces a simple argument's Clone::clone(&place)
    // with &place. Keep its source span so the enclosing call can locate
    // each argument separately, even when both refer to the same field.
    pub(super) fn borrow_arguments(&mut self, start: usize, output: &str) {
        for part in self.pending.iter_mut().rev() {
            let [span] = part.spans.as_mut_slice() else { break };
            if span.tokens.start < start {
                break;
            }
            // The index in a list or byte read still has value semantics.
            if output.contains(&part.rendered) { continue; }
            if let Some(reference) = part.rendered.strip_prefix("Clone::clone(")
                .and_then(|arg| arg.strip_suffix(')'))
            {
                span.generated = 0..reference.len();
                part.rendered = reference.to_owned();
            }
        }
    }

    // The parser finishes expressions from the inside out. Relocate each
    // child once inside the string its parent actually produced. Match in
    // source order, so identical arguments refer to different occurrences.
    // If lowering rewrites a child, retain the enclosing range as fallback.
    pub(super) fn record(&mut self, tokens: Range<usize>, text: &str) {
        if text.is_empty() || tokens.is_empty() {
            return;
        }
        let first = self
            .pending
            .partition_point(|part| part.spans.last().unwrap().tokens.start < tokens.start);
        let mut spans = Vec::new();
        let mut cursor = 0;
        for part in self.pending.drain(first..) {
            if let Some(offset) = text[cursor..].find(&part.rendered) {
                let base = cursor + offset;
                for mut span in part.spans {
                    span.generated = base + span.generated.start..base + span.generated.end;
                    spans.push(span);
                }
                cursor = base + part.rendered.len();
            }
        }
        spans.push(Span {
            generated: 0..text.len(),
            tokens,
        });
        self.pending.push(Fragment {
            rendered: text.to_owned(),
            spans,
        });
    }
}

struct File {
    path: PathBuf,
    source: String,
    starts: Vec<usize>,
    unit: Fragment,
    #[cfg(not(rv_scanner))]
    offset: OnceLock<Option<usize>>,
    excerpts: Excerpts,
}

#[derive(Default)]
pub(super) struct Sources {
    files: Vec<File>,
    #[cfg(rv_scanner)]
    locations: OnceLock<RvList<Option<u64>>>,
}

impl Sources {
    pub(super) fn enabled() -> Option<Self> {
        (std::env::var_os("RUSTV_RAW_ERRORS").as_deref() != Some(std::ffi::OsStr::new("1")))
            .then(Self::default)
    }

    pub(super) fn add(
        &mut self,
        path: &Path,
        source: &str,
        starts: Vec<usize>,
        mut trace: Trace,
        code: &str,
    ) {
        trace.record(0..starts.len(), code);
        if let Some(unit) = trace.finish() {
            #[cfg(rv_scanner)]
            self.locations.take();
            self.files.push(File {
                path: path.to_owned(),
                source: source.into(),
                starts,
                unit,
                #[cfg(not(rv_scanner))]
                offset: OnceLock::new(),
                excerpts: Excerpts::default(),
            });
        }
    }

    #[cfg(not(rv_scanner))]
    // Locate the complete translation units after the driver has wrapped
    // them in the selected runtime and appended assets. Only needed on errors.
    // Portable backends share the exact same translation. Cache the offsets
    // on first use, even when several targets emit diagnostics concurrently.
    fn locate(&self, code: &str) {
        let mut cursor = 0;
        for file in &self.files {
            let unit = &file.unit.rendered;
            let offset = file.offset.get_or_init(|| code[cursor..].find(unit).map(|n| cursor + n));
            if let Some(base) = *offset {
                cursor = base + unit.len();
            }
        }
    }

    #[cfg(not(rv_scanner))]
    fn origin(&self, start: usize, end: usize) -> Option<(&File, &Span, &str)> {
        self.files.iter().find_map(|file| {
            let offset = (*file.offset.get()?)?;
            let start = start.checked_sub(offset)?;
            let end = end.checked_sub(offset)?;
            let token = file.unit.rendered.get(start..end)?;
            let span = file
                .unit
                .spans
                .iter()
                .find(|span| span.generated.contains(&start) && span.generated.end >= end)?;
            Some((file, span, token))
        })
    }

    #[cfg(not(rv_scanner))]
    // Single-source emit-sync. The Cargo adapter reads these half-open
    // byte ranges only on a diagnostic. Keep the most specific match first
    // and leave the emitted Rust bytes and Cargo fingerprints unchanged.
    pub(super) fn write_map(&mut self, code: &str) -> super::Result<()> {
        self.locate(code);
        let mut out = std::io::BufWriter::new(std::io::stdout().lock());
        for file in &self.files {
            let Some(&Some(base)) = file.offset.get() else { continue };
            for span in &file.unit.spans {
                let Some(start) = file.starts.get(span.tokens.start) else { continue };
                let end = file.starts.get(span.tokens.end).copied().unwrap_or(file.source.len());
                writeln!(out, "{} {} {start} {end}", base + span.generated.start,
                         base + span.generated.end).map_err(|e| e.to_string())?;
            }
        }
        out.flush().map_err(|e| e.to_string())
    }

    pub(super) fn compile(
        &self,
        backend: &mut Command,
        code: &str,
        file: Option<&Path>,
    ) -> super::Result<bool> {
        let mut child = backend
            .arg("--error-format=json")
            .stderr(Stdio::piped())
            .stdin(if file.is_none() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .spawn()
            .map_err(|e| e.to_string())?;
        let stderr = child.stderr.take().unwrap();
        let mut located = false;
        #[cfg(not(rv_scanner))]
        let mut mapped = false;
        let input = child.stdin.take();
        // Drain stderr while feeding stdin, including when a toolchain fails
        // before consuming all of a large generated program.
        std::thread::scope(|scope| {
            let writer = input.map(|mut data| scope.spawn(move || data.write_all(code.as_bytes())));
            let mut read_error = None;
            #[cfg(rv_scanner)]
            let mut feedback = rv_BackendFeedback { p_mapped: false, p_previous: None };
            #[cfg(not(rv_scanner))]
            let mut previous = None;
            for line in BufReader::new(stderr).split(b'\n') {
                let line = match line {
                    Ok(line) => line,
                    Err(error) => {
                        read_error = Some(error);
                        break;
                    }
                };
                if !located {
                    self.locate(code);
                    located = true;
                }
                let Ok(message) = json::parse(&line) else {
                    eprintln!("{}", String::from_utf8_lossy(&line));
                    continue;
                };
                #[cfg(rv_scanner)]
                {
                    let report = self.render(&message, file);
                    let (next, output) = rv_backend_output(feedback, message, report);
                    feedback = next;
                    match output {
                        Some(text) => eprint!("{text}"),
                        None => eprintln!("{}", String::from_utf8_lossy(&line)),
                    }
                }
                #[cfg(not(rv_scanner))]
                if let Some(text) = self.render(&message, file) {
                    mapped = true;
                    // A single operator can fail both a trait check and the
                    // resulting type projection at the same source location.
                    if previous.as_ref() != Some(&text) {
                        eprintln!("{text}");
                        previous = Some(text);
                    }
                } else if let Some(text) = field(&message, "rendered") {
                    // Preserve backend diagnostics for SDK files, host Rust,
                    // linker failures and other unattributed errors.
                    if !(mapped && (field(&message, "level") == Some("failure-note")
                        || field(&message, "message").is_some_and(|s| s.starts_with("aborting due to ")))) {
                        eprint!("{text}");
                        previous = None;
                    }
                } else {
                    eprintln!("{}", String::from_utf8_lossy(&line));
                }
            }
            let status = child.wait().map_err(|e| e.to_string())?;
            if let Some(error) = read_error {
                return Err(error.to_string());
            }
            if let Some(writer) = writer {
                let sent = writer.join().map_err(|_| "backend input failed")?;
                if status.success() {
                    sent.map_err(|e| e.to_string())?;
                }
            }
            Ok(status.success())
        })
    }

    #[cfg(rv_scanner)]
    fn render(&self, message: &json::Value, web: Option<&Path>) -> super::Result<String> {
        rv_backend_report(message.clone(), REMOVE_SEMICOLON.into(), |path, start, end| {
            let ours = match web {
                None => matches!(path.as_str(), "<anon>" | "<stdin>"),
                Some(name) => path == "rustv/game.rs" || name == Path::new(&path),
            };
            if !ours { return None; }
            let (file, span, word) = self.origin(
                usize::try_from(start).ok()?, usize::try_from(end).ok()?,
            )?;
            Some(rv_BackendSite {
                p_word: word.into(),
                p_generated_exit: word == "exit" &&
                    file.unit.p_rendered[span.p_start as usize..span.p_end as usize].contains("break '__rv_try_"),
                p_excerpt: file.excerpt(span, word),
            })
        })
    }

    #[cfg(not(rv_scanner))]
    fn render(&self, message: &json::Value, web: Option<&Path>) -> Option<String> {
        let spans = message.field("spans").ok()?.list().ok()?;
        let lookup = |s: &json::Value| {
            let path = field(s, "file_name")?;
            let ours = match web {
                None => matches!(path, "<anon>" | "<stdin>"),
                Some(name) => path == "rustv/game.rs" || name == Path::new(path),
            };
            if !ours {
                return None;
            }
            self.origin(
                s.field("byte_start").ok()?.uint().ok()?,
                s.field("byte_end").ok()?.uint().ok()?,
            )
        };
        let (file, span, word, diagnostic) = spans.iter().find_map(|s| {
            if !matches!(s.field("is_primary"), Ok(json::Bool(true))) {
                return None;
            }
            let (f, span, word) = lookup(s)?;
            Some((f, span, word, s))
        })?;
        let label = field(diagnostic, "label").unwrap_or_default();
        let level = field(message, "level")?;
        let id = message.field("code").ok().and_then(|c| field(c, "code"));
        let description = field(message, "message")?;
        let children = message.field("children").ok()?.list().ok()?;
        let title = {
            let mut title = pretty(description.into());
            // The full engine and the check-only interface have different private
            // fields. Neither name is part of the RustV API.
            if id == Some("E0451") && title.contains("of struct `Window`") {
                title = "Window has private fields. Create a mutable window with lantern.window and assign its public fields".into();
            } else if id == Some("E0451") && title.contains("of struct `Input`") {
                title = "Input has private fields. Use the input supplied by lantern.run or lantern.sketch".into();
            } else if id == Some("E0308") && word == "(__key, __value)" {
                title = "a map comprehension needs a (key, value) pair".into();
            } else if id == Some("E0308") && word == "exit"
                && file.unit.rendered[span.generated.clone()].contains("break '__rv_try_")
            {
                title = if label.starts_with("expected `Result<") && label.contains("found `Option<") {
                    "try result needs a result before ?, found an option".into()
                } else if label.starts_with("expected `Option<") && label.contains("found `Result<") {
                    "try option needs an option before ?, found a result".into()
                } else {
                    pretty(label.into())
                };
            } else if let Some(ty) = title.strip_prefix("the trait bound `")
                .and_then(|s| s.strip_suffix(": Ord` is not satisfied"))
            {
                title = format!("expected a totally ordered type, received `{ty}`");
            } else if id == Some("E0277") &&
                (description.contains("json::Record") || description.contains("record::Pack") || description.contains("record::Unpack") || description.contains("Serialize") || description.contains("Deserialize")) {
                title = "expected a JSON-compatible type. Use `json struct` for a record or `T: json` for a type parameter".into();
            } else if id == Some("E0277") && description.contains("RvHash`") {
                title = "the `hash` bound requires a hashable type".into();
            } else if id == Some("E0277") && description.contains("RvInteger`") {
                title = "the `integer` bound requires an integer type".into();
            } else if id == Some("E0277") && description.contains("RvSigned`") {
                title = "the `signed` bound requires a signed integer or float".into();
            } else if id == Some("E0277") && description.contains("RvFloat`") {
                title = "the `float` bound requires f32 or f64".into();
            } else if id == Some("E0277") && description.contains("RvNumber") {
                title = "the `number` bound requires an integer or float".into();
            } else if id == Some("E0271") && description.contains("a future that resolves to")
                && label.starts_with("expected `") {
                title = pretty(label.into());
            } else if id == Some("E0599") && description.contains("`rv_plus`")
                || id == Some("E0277") && word == "RvAdd::rv_plus" {
                title = "`+` expects two text values or two numbers of the same type".into();
            } else if id == Some("E0277") && description.contains("RvAdd") {
                title = if children.iter().any(|child|
                    field(child, "message").is_some_and(|s|s.starts_with("required by a bound in `rv_")))
                {
                    "the `add` bound requires text or numbers".into()
                } else {
                    "`+=` expects two text values or two numbers of the same type".into()
                };
            } else if !label.is_empty() {
                if id == Some("E0308") {
                    title = pretty(label.into());
                } else if label != "unknown field" && label != title {
                    title.push_str(" (");
                    title.push_str(&pretty(label.into()));
                    title.push(')');
                }
            }
            title
        };
        let code = id.map(|id| format!("[{id}]")).unwrap_or_default();
        let (at, excerpt) = file.excerpt(span, word)?;
        let mut output = format!("{at}: {level}{code}: {title}\n{excerpt}");
        for other in spans {
            let Some(label) = field(other, "label") else {
                continue;
            };
            if std::ptr::eq(other, diagnostic) { continue; }
            let related = label.starts_with("expected `")
                || label.starts_with("argument #")
                || label.starts_with("unexpected argument")
                || label.starts_with("previous definition")
                || label.starts_with("previous import");
            if !related { continue; }
            if let Some((f, part, word)) = lookup(other) {
                if let Some((position, _)) = f.excerpt(part, word) {
                    output.push_str(&format!("\n  = {position}: {}", pretty(label.into())));
                }
            }
        }
        numeric_hint(&mut output, &title);
        for child in children {
            let text = field(child, "message").unwrap_or_default();
            if text == "function defined here" {
                if let Some((f, part, word)) = child
                    .field("spans")
                    .ok()?
                    .list()
                    .ok()?
                    .iter()
                    .find_map(lookup)
                {
                    if let Some((position, _)) = f.excerpt(part, word) {
                        output.push_str(&format!("\n  = function defined at {position}"));
                    }
                }
            }
            if let Some(names) = text.strip_prefix("available fields are: ") {
                output.push_str(&format!("\n  = available fields include {}", pretty(names.into())));
            }
            if field(child, "level") != Some("help") {
                continue;
            }
            for action in child.field("spans").ok()?.list().ok()? {
                let Some(fix) = field(action, "suggested_replacement") else {
                    continue;
                };
                if fix.is_empty() && id == Some("E0308") && text.contains("semicolon") {
                    if let Some((file, span, ";")) = lookup(action) {
                        if let Some((position, _)) = file.excerpt(span, ";") {
                            output.push_str(&format!(
                                "\n  = {position}: {REMOVE_SEMICOLON}"
                            ));
                        }
                    }
                    continue;
                }
                {
                    let subject = text.split('`').nth(1).unwrap_or_default();
                    if let Some((parameter, _)) = text.split_once("type parameter `rv_")
                        .filter(|_| fix.starts_with(" + "))
                        .and_then(|(_, value)| value.split_once('`'))
                    {
                        let bound = match fix {
                            " + std::cmp::PartialEq" | " + std::cmp::Eq" => "eq",
                            " + std::cmp::PartialOrd" | " + std::cmp::Ord" => "ord",
                            " + rustv_std::RvAdd" | " + RvAdd" => "add",
                            " + rustv_std::RvTextPart" | " + RvTextPart" => "show",
                            " + rustv_std::RvNumber" | " + RvNumber" => "number",
                            " + rustv_std::RvHash" | " + RvHash" => "hash",
                            " + rustv_std::RvInteger" | " + RvInteger" => "integer",
                            " + rustv_std::RvSigned" | " + RvSigned" => "signed",
                            " + rustv_std::RvFloat" | " + RvFloat" => "float",
                            " + std::marker::Send" | " + std::marker::Sync" => "send",
                            op if op.contains("json::Record") || op.contains("record::Pack") || op.contains("record::Unpack") || op.contains("Serialize") || op.contains("Deserialize") => "json",
                            op if ["Sub", "Mul", "Div", "Rem"].iter().any(|name|
                                op.starts_with(&format!(" + std::ops::{name}"))) => "number",
                            _ => continue,
                        };
                        output.push_str(&format!(
                            "\n  = declare `{parameter}: {bound}` in the function's type parameters"
                        ));
                    } else if let Some(name) = subject
                        .strip_prefix("p_")
                        .filter(|_| matches!(id, Some("E0282" | "E0283")) && fix.starts_with(": "))
                    {
                        output.push_str(&format!(
                            "\n  = give `{name}` a concrete type after the binding name"
                        ));
                    } else if fix.starts_with("#[derive(PartialEq)]") && subject.starts_with("rv_") {
                        output.push_str(&format!(
                            "\n  = add `eq` before the declaration of `{}` to enable equality",
                            spelling(subject.to_string())
                        ));
                    } else if fix == "?" && label.contains("Result<") {
                        output.push_str("\n  = add `?` after this expression to propagate an error, or handle both outcomes with `match`");
                    } else if let Some(name) =
                        fix.strip_prefix("rv_").or_else(|| fix.strip_prefix("p_"))
                    {
                        if !name.is_empty()
                            && name.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
                        {
                            output.push_str(&format!("\n  = did you mean `{name}`?"));
                        }
                    }
                }
            }
        }
        Some(output)
    }
}

impl File {
    fn excerpt(&self, span: &Span, word: &str) -> Option<(String, String)> {
        #[cfg(not(rv_scanner))]
        let starts = self.starts.get(span.tokens.clone())?;
        #[cfg(rv_scanner)]
        let starts = self.starts.get(span.p_first as usize..span.p_last as usize)?;
        #[cfg(rv_scanner)]
        let offset = super::scanner::rv_backend_offset(
            word.into(), starts.len() as u64, |i| starts[i as usize] as u64,
            super::source_diagnostics::source_bytes(&self.source),
        )? as usize;
        #[cfg(not(rv_scanner))]
        let offset = {
            let mut offset = *starts.first()?;
            if word == ";" {
                // Only suggest edits to a real source terminator. Generated
                // statements can have extra semicolons inside them.
                offset = *starts.last()?;
                self.source.get(offset..)?.strip_prefix(';')?;
            }
            // A field or function diagnostic can be narrower than its expression.
            // Point to the actual source identifier, including after a dot.
            let name = word.strip_prefix("p_").or_else(|| word.strip_prefix("rv_"));
            if let Some(name) = name.filter(|n| !n.is_empty()) {
                if let Some(found) = starts.iter().find(|&&at| {
                    self.source[at..].strip_prefix(name).is_some_and(|rest| {
                        !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
                    })
                }) {
                    offset = *found;
                }
            }
            offset
        };
        self.excerpts.at(&self.path, &self.source, offset)
    }
}

#[cfg(not(rv_scanner))]
fn numeric_hint(output: &mut String, title: &str) {
    if let Some(kind) = title
        .strip_prefix("expected `text`, found `")
        .and_then(|s| s.strip_suffix('`'))
    {
        if matches!(kind, "int" | "i64" | "f32") {
            output.push_str(&format!(
                "\n  = use `{kind}_text(value)` to format a number"
            ));
        }
    }
}

pub(super) const REMOVE_SEMICOLON: &str = "remove this semicolon to return the value";

#[cfg(rv_scanner)]
pub(super) fn problem(issue: &super::inference::Issue) -> super::scanner::rv_TypeProblem {
    use super::inference::Hint;
    use super::scanner::{rv_ConflictEdit as Edit, rv_ProblemCall, rv_TypeProblem};
    let call = issue.call.map(|(pos, def)| rv_ProblemCall {
        p_start: pos as u64,
        p_file: def.file as u64,
        p_definition: def.offset as u64,
        p_kind: def.kind.into(),
    });
    let edit = match issue.hint {
        Some(Hint::RemoveSemicolon(at)) => Edit::v_Remove(at as u64),
        Some(Hint::Propagate) => Edit::v_Propagate,
        None => Edit::v_Keep,
    };
    rv_TypeProblem {
        p_offset: issue.offset as u64,
        p_code: issue.code.into(),
        p_title: issue.title.clone(),
        p_call: call,
        p_edit: edit,
    }
}

#[cfg(not(rv_scanner))]
pub(super) fn suggest(output: &mut String, issue: &super::inference::Issue) {
    if issue.code == "E0308" {
        numeric_hint(output, &issue.title);
        if matches!(issue.hint, Some(super::inference::Hint::Propagate)) {
            output.push_str("\n  = add `?` to propagate the error if the caller permits it, or handle both outcomes with `match`");
        }
    }
}

#[cfg(rv_scanner)]
pub(super) fn conflicts<S: AsRef<str>>(
    errors: &mut Vec<String>, path: &Path, source: &str, issues: Vec<super::inference::Issue>,
    sources: &[(&Path, S)],
) {
    if issues.is_empty() || errors.len() >= 64 { return; }
    let context = Excerpts::default();
    let mut definitions = std::collections::BTreeMap::<usize, Excerpts>::new();
    let messages = super::scanner::rv_problem_messages(
        RvList::new(issues.iter().map(problem).collect()),
        (64 - errors.len()) as u64, REMOVE_SEMICOLON.into(),
        |pos| context.at(path, source, pos as usize),
        |i, pos| {
            let (file, text) = &sources[i as usize];
            definitions.entry(i as usize).or_default()
                .at(file, text.as_ref(), pos as usize).map(|p| p.0)
        },
    );
    errors.extend(messages.into_vec());
}

#[cfg(not(rv_scanner))]
pub(super) fn conflicts<S: AsRef<str>>(
    errors: &mut Vec<String>, path: &Path, source: &str, issues: Vec<super::inference::Issue>,
    sources: &[(&Path, S)],
) {
    let context = Excerpts::default();
    let excerpt = |offset| context.at(path, source, offset);
    let mut definitions = std::collections::BTreeMap::<usize, Excerpts>::new();
    let mut issues = issues.into_iter().peekable();
    while let Some(issue) = issues.next() {
        if errors.len() >= 64 { return; }
        let call = issue.call;
        let mut output = if let Some((pos, definition)) = call.filter(|_| issues.peek().is_some_and(|other| other.call == call)) {
            let Some((at, line)) = excerpt(pos) else { continue };
            let mut out = format!("{at}: error[E0308]: arguments to this {} are incorrect\n{line}", definition.kind);
            let mut current = Some(issue);
            while let Some(item) = current {
                if let Some((place, _)) = excerpt(item.offset) {
                    out.push_str(&format!("\n  = {place}: {}", item.title));
                }
                current = issues.next_if(|other| other.call == call);
            }
            out
        } else {
            let Some((at, line)) = excerpt(issue.offset) else { continue };
            let mut out = format!("{at}: error[{}]: {}\n{line}", issue.code, issue.title);
            suggest(&mut out, &issue);
            if let Some(super::inference::Hint::RemoveSemicolon(pos)) = issue.hint {
                if let Some((at, _)) = excerpt(pos) {
                    out.push_str(&format!("\n  = {at}: {REMOVE_SEMICOLON}"));
                }
            }
            out
        };
        if let Some((_, definition)) = call {
            let (file, text) = &sources[definition.file];
            let sites = definitions.entry(definition.file).or_default();
            if let Some((at, _)) = sites.at(file, text.as_ref(), definition.offset) {
                output.push_str(&format!("\n  = {} defined at {at}", definition.kind));
            }
        }
        errors.push(output);
    }
}

// Only files with a diagnostic acquire position checkpoints. Parallel
// backend targets share one original source and one checkpoint list.
#[derive(Default)]
struct Excerpts {
    #[cfg(rv_scanner)]
    points: std::sync::Mutex<Option<super::scanner::RvList<(u64, u64)>>>,
}

impl Excerpts {
    #[cfg(rv_scanner)]
    fn at(&self, path: &Path, source: &str, offset: usize) -> Option<(String, String)> {
        use super::source_diagnostics::source_bytes;
        source.get(..offset)?;
        let mut saved = self.points.lock().unwrap_or_else(|e| e.into_inner());
        let (points, line, col) = super::scanner::rv_diagnostic_position(
            saved.take(), offset as u64, source_bytes(source),
        );
        *saved = Some(points);
        drop(saved);
        let excerpt = super::scanner::rv_backend_excerpt(
            offset as u64, source_bytes(source), |a, b| source[a as usize..b as usize].to_owned(),
        );
        Some((format!("{}:{line}:{col}", path.display()), excerpt))
    }

    #[cfg(not(rv_scanner))]
    fn at(&self, path: &Path, source: &str, offset: usize) -> Option<(String, String)> {
        let prefix = source.get(..offset)?;
        let line = 1 + prefix.bytes().filter(|&b| b == b'\n').count();
        let before = prefix.rsplit('\n').next()?;
        let col = 1 + before.chars().count();
        let after = source[offset..].split(['\n', '\r']).next()?;
        let skip = (col - 1).saturating_sub(78);
        let visible = |c: char| {
            if c != '\t' && c.is_control() {
                '�'
            } else {
                c
            }
        };
        let left: String = before.chars().skip(skip).map(visible).collect();
        let right: String = after.chars().take(100).map(visible).collect();
        let display = format!("{}:{line}:{col}", path.display());
        // A Unicode scalar is not necessarily one terminal column. Mark
        // the expression inline if there could be wide or combining text.
        if !left.is_ascii() {
            return Some((display, format!("  | {left}▶{right}")));
        }
        let indent: String = left
            .chars()
            .map(|c| if c == '\t' { '\t' } else { ' ' })
            .collect();
        Some((display, format!("  | {left}{right}\n  | {indent}^")))
    }
}

#[cfg(not(rv_scanner))]
fn field<'a>(obj: &'a json::Value, key: &str) -> Option<&'a str> {
    obj.field(key).ok()?.text().ok()
}

#[cfg(not(rv_scanner))]
fn pretty(text: String) -> String {
    text.split('`')
        .enumerate()
        .map(|(i, piece)| {
            if i % 2 == 0 {
                piece.to_owned()
            } else {
                format!("`{}`", spelling(piece))
            }
        })
        .collect()
}

#[cfg(not(rv_scanner))]
fn spelling(value: impl AsRef<str>) -> String {
    let rust = value.as_ref();
    // Cloning a local introduces a reference only in generated Rust.
    let rust = rust.strip_prefix('&').unwrap_or(rust);
    if let Some(result) = rust
        .strip_prefix("Result<")
        .and_then(|s| s.strip_suffix(", String>"))
    {
        return format!("result<{}>", spelling(result));
    }
    if rust == "str" {
        return "text".into();
    }
    if rust == "()" {
        return "unit".into();
    }
    let mut out = String::new();
    let mut rest = rust;
    while !rest.is_empty() {
        if let Some(tail) = rest.strip_prefix("rustv_std::").or_else(|| rest.strip_prefix("rustv_modules::")) {
            rest = tail;
            continue;
        }
        let size = rest
            .find(|c: char| !c.is_ascii_alphanumeric() && c != '_')
            .unwrap_or(rest.len());
        if size == 0 {
            let c = rest.chars().next().unwrap();
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let (word, tail) = rest.split_at(size);
        out.push_str(match word {
            "String" => "text",
            "u64" => "int",
            "RvArray" => "array",
            "RvList" => "list",
            "RvBox" => "box",
            "RvMap" => "map",
            "RvSet" => "set",
            "Option" => "option",
            "Result" => "result",
            _ => word
                .strip_prefix("rv_")
                .or_else(|| word.strip_prefix("p_"))
                .unwrap_or(word),
        });
        rest = tail;
    }
    super::modules::display(out)
}
