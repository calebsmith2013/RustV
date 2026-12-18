// SPDX-License-Identifier: GPL-3.0-only
//! Translate Cargo's short diagnostics for editors without changing Cargo's
//! JSON interface, stdout, or the generated files.
use super::{read, synchronous, syntax};
use std::{
    collections::HashMap,
    ffi::OsString,
    io::{self, BufRead, BufReader, Write},
    path::{Component, Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
};

enum Origins {
    Native(syntax::NativeMap),
    Synchronous(Vec<[usize; 4]>),
}

struct Module {
    input: String,
    output: String,
    origins: Origins,
}

fn byte_offset(text: &str, row: usize, column: usize) -> Option<usize> {
    let line = text.split_inclusive('\n').nth(row.checked_sub(1)?)?;
    let start = line.as_ptr() as usize - text.as_ptr() as usize;
    let index = column.checked_sub(1)?;
    let offset = line
        .char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(line.len()))
        .nth(index)?;
    Some(start + offset)
}

fn identifier(text: &str) -> &str {
    let end = text
        .find(|c: char| c != '_' && !c.is_alphanumeric())
        .unwrap_or(text.len());
    &text[..end]
}

impl Module {
    fn load(project: &Path, work: &Path, relative: &Path) -> Option<Self> {
        let source = project
            .join(relative.with_extension("rv"))
            .canonicalize()
            .ok()?;
        let generated = work.join(relative).canonicalize().ok()?;
        if !source.starts_with(project)
            || !generated.starts_with(work)
            || !source.is_file()
            || !generated.is_file()
        {
            return None;
        }
        let input = read(&source).ok()?;
        let output = read(&generated).ok()?;
        // Only diagnosed modules pay for a map. If the editor has already
        // changed the file, leave the backend's location intact.
        let (rendered, origins) = if input.starts_with(syntax::HEADER) {
            let mut map = syntax::NativeMap::default();
            let text = syntax::lower_mapped(&input, Some(&mut map)).ok()?;
            (text, Origins::Native(map))
        } else {
            let mut bytes = Vec::new();
            let text = synchronous(&source, &input, true, Some(&mut bytes)).ok()?;
            let mut spans = Vec::new();
            for line in std::str::from_utf8(&bytes).ok()?.lines() {
                let mut fields = line.split_ascii_whitespace();
                let mut span = [0; 4];
                for n in &mut span {
                    *n = fields.next()?.parse().ok()?;
                }
                if fields.next().is_some() {
                    return None;
                }
                spans.push(span);
            }
            (text, Origins::Synchronous(spans))
        };
        (rendered == output).then_some(Self {
            input,
            output,
            origins,
        })
    }

    fn position(&self, line: usize, column: usize) -> Option<(usize, usize)> {
        let pos = byte_offset(&self.output, line, column)?;
        let word = identifier(self.output.get(pos..)?);
        let origin = match &self.origins {
            Origins::Native(map) => map.original(pos),
            Origins::Synchronous(spans) => {
                let [_, _, start, end] =
                    *spans.iter().find(|span| span[0] <= pos && pos < span[1])?;
                let text = self.input.get(start..end)?;
                let name = word.strip_prefix("rv_").or_else(|| word.strip_prefix("p_"));
                let inner = name.and_then(|needle| {
                    text.match_indices(needle).find_map(|(i, _)| {
                        let before = text[..i].chars().next_back();
                        let after = text[i + needle.len()..].chars().next();
                        let part = |c: char| c == '_' || c.is_alphanumeric();
                        (!before.is_some_and(part) && !after.is_some_and(part)).then_some(i)
                    })
                });
                start + inner.unwrap_or_default()
            }
        };
        let prefix = self.input.get(..origin)?;
        Some((
            1 + prefix.bytes().filter(|&c| c == b'\n').count(),
            1 + prefix.rsplit('\n').next()?.chars().count(),
        ))
    }
}

struct Reporter<'a> {
    project: &'a Path,
    work: &'a Path,
    modules: HashMap<PathBuf, Option<Module>>,
}

impl Reporter<'_> {
    fn remap(&mut self, line: &str) -> Option<String> {
        let (site, message) = line.split_once(": ")?;
        if !["error", "warning", "note", "help"]
            .iter()
            .any(|name| message.starts_with(name))
        {
            return None;
        }
        let mut fields = site.rsplitn(3, ':');
        let column = fields.next()?.parse().ok()?;
        let row = fields.next()?.parse().ok()?;
        let name = Path::new(fields.next()?);
        let path = name.strip_prefix(self.work).unwrap_or(name);
        if path.extension()?.to_str()? != "rs"
            || !path
                .components()
                .all(|part| matches!(part, Component::Normal(_)))
        {
            return None;
        }
        let module = self
            .modules
            .entry(path.to_path_buf())
            .or_insert_with(|| Module::load(self.project, self.work, path))
            .as_ref()?;
        let (r, c) = module.position(row, column)?;
        Some(format!(
            "{}:{r}:{c}: {message}",
            path.with_extension("rv").display()
        ))
    }
}

pub(super) fn run(
    command: &mut Command,
    args: &[OsString],
    project: &Path,
    work: &Path,
) -> io::Result<ExitStatus> {
    let mut options = args.iter().take_while(|arg| *arg != "--");
    let short = options.any(|arg| arg == "--message-format=short")
        || args
            .iter()
            .take_while(|arg| *arg != "--")
            .zip(args.iter().skip(1))
            .any(|(flag, value)| flag == "--message-format" && value == "short");
    if !short || std::env::var_os("RUSTV_RAW_ERRORS").is_some_and(|n| n == "1") {
        return command.status();
    }
    // Module::load compares canonical paths. A temporary tree can be
    // reached through an alias, such as /var -> /private/var on macOS.
    let work = work.canonicalize()?;
    let mut child = command.stderr(Stdio::piped()).spawn()?;
    let mut reporter = Reporter {
        project,
        work: &work,
        modules: HashMap::new(),
    };
    let mut stream = BufReader::new(child.stderr.take().expect("piped Cargo stderr"));
    let mut bytes = Vec::new();
    let result = (|| -> io::Result<()> {
        let mut stderr = io::stderr().lock();
        loop {
            bytes.clear();
            if stream.read_until(b'\n', &mut bytes)? == 0 {
                return Ok(());
            }
            if let Some(mapped) = std::str::from_utf8(&bytes)
                .ok()
                .and_then(|s| reporter.remap(s))
            {
                stderr.write_all(mapped.as_bytes())?;
            } else {
                stderr.write_all(&bytes)?;
            }
        }
    })();
    drop(stream);
    let status = child.wait()?;
    result.map(|_| status)
}
