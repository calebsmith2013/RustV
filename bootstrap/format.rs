// SPDX-License-Identifier: GPL-3.0-only
//! Whitespace-only formatting. Keep literal spellings and comments intact.
//! The compiler checks the token stream again before any edited file is saved.
use super::{launch::Work, tokens, workspace, Result};
#[cfg(not(rv_scanner))]
use super::lex;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(not(rv_scanner))]
#[derive(Default)]
struct Writer {
    text: String,
    indent: usize,
    line_indent: usize,
    line: String,
}

#[cfg(not(rv_scanner))]
impl Writer {
    fn newline(&mut self) {
        if !self.line.is_empty() {
            self.text.push_str(&"    ".repeat(self.line_indent));
            self.text.push_str(self.line.trim_end());
            self.text.push('\n');
            self.line.clear();
        }
    }

    fn trivia(&mut self, mut input: &str) {
        // A gap contains only scanner trivia. Retain a comment's line
        // association and collapse runs of empty lines.
        while !input.is_empty() {
            let trimmed = input.trim_start_matches(|c: char| c.is_whitespace() && c != '\n');
            if let Some(rest) = trimmed.strip_prefix('\n') {
                let empty = self.line.is_empty();
                self.newline();
                if empty && !self.text.is_empty() && !self.text.ends_with("\n\n") {
                    self.text.push('\n');
                }
                input = rest;
            } else {
                if !trimmed.is_empty() {
                    let end = trimmed.find('\n').unwrap_or(trimmed.len());
                    if !self.line.is_empty() {
                        self.line.push_str("  ");
                    } else {
                        self.line_indent = self.indent;
                    }
                    self.line.push_str(&trimmed[..end]);
                    input = &trimmed[end..];
                } else {
                    break;
                }
            }
        }
    }
}

#[cfg(not(rv_scanner))]
fn end(raw: &str) -> usize {
    // The next start offset includes the intervening whitespace. A quoted
    // literal can contain // or spaces that must never be interpreted here.
    if raw.starts_with('"') {
        let mut escape = false;
        for (i, b) in raw.bytes().enumerate().skip(1) {
            if escape {
                escape = false;
            } else if b == b'\\' {
                escape = true;
            } else if b == b'"' {
                return i + 1;
            }
        }
    }
    raw.split_once("//")
        .map_or(
            raw,
            |(code, _)| if code.is_empty() { &raw[..1] } else { code },
        )
        .trim_end()
        .len()
}

#[cfg(not(rv_scanner))]
fn opening_generic(words: &[String], index: usize, adjacent: bool) -> bool {
    if index == 0 {
        return false;
    }
    let prev = words[index - 1].as_str();
    matches!(prev, "array" | "list" | "map" | "set" | "box" | "option" | "result" | "task" | "impl")
        || index >= 2 && prev == ":" && words[index - 2] == ":"
        || (index >= 2 && matches!(words[index - 2].as_str(), "fn" | "struct" | "enum" | "type"))
        || (adjacent && prev.as_bytes().first().is_some_and(u8::is_ascii_uppercase))
}

#[cfg(not(rv_scanner))]
fn space(prev: &str, word: &str, adjacent: bool) -> bool {
    if prev == "," && word == ".." {
        return true;
    }
    if matches!(word, ")" | "]" | "," | ";" | "?" | "." | ".." | "..=" | ":")
        || matches!(prev, "(" | "[" | "." | ".." | "..=" | "!" | "~")
        || word == "{" && prev == ":"
        || word.starts_with('"') && matches!(prev, "f" | "hex" | "b") && adjacent
    {
        return false;
    }
    if matches!(word, "(" | "[") {
        return matches!(
            prev,
            "if" | "while"
                | "for"
                | "return"
                | "break"
                | "in"
                | "match"
                | "let"
                | "mut"
                | "="
                | "+"
                | "-"
                | "*"
                | "/"
                | "%"
                | "=="
                | "!="
                | "<"
                | ">"
                | ">="
                | "<="
                | "<<" | ">>" | "&=" | "|=" | "^=" | "<<=" | ">>="
                | "&&"
                | "||"
                | ","
                | ":"
                | "=>"
                | "->"
                | "else"
                | "spawn"
                | "|"
        );
    }
    true
}

pub(super) fn format(source: &str) -> Result<String> {
    let mut offsets = Vec::new();
    let masked = super::interpolation::outer(source);
    #[cfg(not(rv_scanner))]
    let words = lex(&masked, &mut offsets)?;
    #[cfg(rv_scanner)]
    let mut ends = Vec::new();
    #[cfg(rv_scanner)]
    super::scanner::scanned(&masked, &mut offsets, |end| ends.push(end))?;
    offsets.push(source.len());
    #[cfg(rv_scanner)]
    let formatted = super::scanner::rv_format_document(
        source.into(), ends.len() as u64, |i| offsets[i as usize] as u64,
        |i| source[offsets[i as usize]..ends[i as usize]].to_owned(),
        |i| ends[i as usize] as u64,
    )?;
    #[cfg(not(rv_scanner))]
    let formatted = layout(source, &masked, &words, &offsets)?;
    if tokens(source, &mut vec![])? != tokens(&formatted, &mut vec![])? {
        return Err("formatting would change the RustV tokens. Source left untouched".into());
    }
    Ok(formatted)
}

#[cfg(not(rv_scanner))]
fn layout(source: &str, masked: &str, words: &[String], offsets: &[usize]) -> Result<String> {
    let mut out = Writer::default();
    let mut previous_end = 0;
    let mut prev = "";
    let mut tight = false;
    let mut type_levels = Vec::new();
    let mut parameters = false;
    let mut after_type = false;
    let mut stack = Vec::new();
    let mut i = 0;
    while i < words.len() {
        let start = offsets[i];
        let adjacent = previous_end == start;
        out.trivia(&source[previous_end..start]);
        let mut stop = start + end(&masked[start..offsets[i + 1]]);
        let mut word = &source[start..stop];
        let before = i;
        // A parenthesized array length can contain shifts. Only join
        // operators when no type argument ends at this nesting level.
        let generic = type_levels.last() == Some(&stack.len());
        if !generic && !parameters {
            if let Some((assignment, width)) = super::parser::bit_assignment(&words[i..]) {
                let last = i + width - 1;
                let end_pos = offsets[last] + end(&masked[offsets[last]..offsets[last + 1]]);
                // Keep comments. A separated << = has three tokens, whereas
                // <<= has two. Preserve the gap before = in that case.
                let same_tokens = assignment != "<<=" || width == 2;
                if same_tokens && source[start..end_pos].chars()
                    .filter(|ch| !ch.is_whitespace()).eq(assignment.chars())
                {
                    word = assignment;
                    i = last;
                    stop = end_pos;
                }
            }
        }
        if i + 1 < words.len()
            && (matches!(
                (word, words[i + 1].as_str()),
                ("-", ">") | ("=", ">") | (":", ":")
            ) || !generic && matches!((word, words[i + 1].as_str()),
                (">", "=") | (">", ">") | ("<", "<")))
        {
            let gap = &source[stop..offsets[i + 1]];
            if gap.chars().all(char::is_whitespace) {
                word = match word {
                    "-" => "->",
                    "=" => "=>",
                    ">" if words[i + 1] == "=" => ">=",
                    ">" => ">>",
                    "<" => "<<",
                    _ => "::",
                };
                i += 1;
                stop = offsets[i] + 1;
            }
        }
        let closer = matches!(word, "}" | ")" | "]");
        let inline = word == "{"
            && prev == "::"
            && source[stop..]
                .bytes()
                .take(96)
                .find(|b| matches!(b, b'{' | b'}' | b'\n'))
                == Some(b'}');
        let mut end_fields = false;
        if closer {
            let (open, multiline, fields) = stack.pop().ok_or("unmatched closing delimiter")?;
            if !matches!((open, word), ("{", "}") | ("(", ")") | ("[", "]")) {
                return Err("mismatched delimiters".into());
            }
            if fields {
                end_fields = true;
            } else if open == "{" && prev != "{" || multiline {
                out.newline();
                out.indent -= 1;
            } else if open == "{" {
                out.indent -= 1;
            }
        } else if prev == ";" && !matches!(stack.last(), Some(("[", _, _)))
            || prev == "{" && !matches!(stack.last(), Some((_, _, true)))
            || prev == "}"
                && !(parameters && word == "|")
                && !matches!(
                    word,
                    "else" | "as" | "{" | ";" | "," | "." | "?" | ":" | "::" | "+" | "-" | "*" | "/"
                )
        {
            out.newline();
        }
        let open_generic = word == "<" && opening_generic(words, before, adjacent);
        let close_generic = word == ">" && prev != "-" && generic;
        if open_generic {
            type_levels.push(stack.len());
        }
        if close_generic {
            type_levels.pop();
        }
        let prefix = word == "-"
            && matches!(
                prev,
                "" | "="
                    | "("
                    | "["
                    | "{"
                    | ","
                    | "return"
                    | "=>"
                    | "+"
                    | "-"
                    | "*"
                    | "/"
                    | "=="
                    | "!="
                    | ">"
                    | "<"
                    | ">="
                    | "<="
                    | "<<" | ">>" | "&=" | "|=" | "^=" | "<<=" | ">>="
            );
        let close_pipe = parameters && word == "|";
        let open_pipe =
            !parameters && word == "|" && matches!(prev, "(" | "=" | "," | ":" | "return" | "[" | "{" | "|" | "||");
        if close_pipe || open_pipe {
            parameters = open_pipe;
        }
        if !out.line.is_empty()
            && !(tight
                || end_fields
                || open_generic
                || close_generic
                || close_pipe
                || word == "::"
                || prev == "::"
                || word == "}" && prev == "{"
                || matches!(word, "(" | "[") && after_type)
            && space(prev, word, adjacent)
        {
            out.line.push(' ');
        }
        if out.line.is_empty() {
            // A call that began beside its first argument still needs a
            // continuation indent when the remaining arguments wrap.
            let wrapped = matches!(stack.last(), Some(("(" | "[", false, _)))
                || matches!(word, "." | "&&" | "||")
                || matches!(prev, "=" | "+" | "-" | "*" | "/" | "%" | "&&" | "||" | "=>");
            out.line_indent = out.indent + usize::from(wrapped && !closer);
        }
        out.line.push_str(word);
        if matches!(word, "{" | "(" | "[") {
            let multiline = word != "{" && source[stop..offsets[i + 1]].contains('\n');
            stack.push((word, multiline, inline));
            if word == "{" && !inline || multiline {
                out.indent += 1;
            }
            if stack.len() > 256 {
                return Err("format nesting exceeds 256 levels".into());
            }
        }
        previous_end = stop;
        tight = prefix || open_generic || open_pipe || inline;
        after_type = close_generic;
        prev = word;
        i += 1;
    }
    if !stack.is_empty() {
        return Err("unclosed delimiter".into());
    }
    out.trivia(&source[previous_end..]);
    out.newline();
    while out.text.ends_with("\n\n") {
        out.text.pop();
    }
    if source.contains("\r\n") && !source.replace("\r\n", "").contains('\n') {
        out.text = out.text.replace('\n', "\r\n");
    }
    Ok(out.text)
}

pub(super) fn save(path: &Path, original: &str, formatted: &str) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let work = Work::new(parent)?;
    let tmp = work.0.join("formatted.rv");
    let err = |e| format!("{}: {e}", path.display());
    let meta = path.symlink_metadata().map_err(err)?;
    if !meta.is_file() || meta.permissions().readonly() {
        return Err(format!(
            "{}: expected a writable regular file",
            path.display()
        ));
    }
    fs::write(&tmp, formatted).map_err(err)?;
    fs::set_permissions(&tmp, meta.permissions()).map_err(err)?;
    if fs::read_to_string(path).map_err(err)? != original {
        return Err(format!("{} changed during formatting", path.display()));
    }
    fs::rename(tmp, path).map_err(err)
}

pub(super) fn run(args: &[OsString]) -> Result<()> {
    #[cfg(rv_scanner)]
    let (check, stdout, paths) = {
        let (check, stdout, positions) = super::scanner::rv_format_options(
            args.len() as u64, |i| args[i as usize].to_str().map(str::to_owned),
        )?;
        let paths: Vec<_> = positions.into_vec().into_iter()
            .map(|i| args[i as usize].clone()).collect();
        (check, stdout, paths)
    };
    #[cfg(not(rv_scanner))]
    let (check, stdout, paths) = {
        let mut check = false;
        let mut stdout = false;
        let mut paths = vec![];
        for arg in args {
            match arg.to_str() {
                Some("--check") => check = true,
                Some("--stdout") => stdout = true,
                Some(flag) if flag.starts_with('-') => {
                    return Err("usage: rustv fmt [--check | --stdout] [PROJECT | SOURCE...]".into())
                }
                _ => paths.push(arg.clone()),
            }
        }
        (check, stdout, paths)
    };
    let files: Vec<_> = if let Some(p) = workspace::resolve(&paths)? {
        let mut own = p.files[..p.owned].to_vec();
        own.extend(p.tests()?);
        own
    } else {
        paths.into_iter().map(PathBuf::from).collect()
    };
    let prepare = |file: &Path| -> Result<(String, String)> {
        if file.extension().is_none_or(|s| s != "rv")
            || !file.symlink_metadata().is_ok_and(|m| m.is_file())
        {
            return Err(format!("expected a regular .rv source: {}", file.display()));
        }
        let before = fs::read_to_string(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let after = format(&before).map_err(|e| format!("{}: {e}", file.display()))?;
        Ok((before, after))
    };
    #[cfg(rv_scanner)]
    {
        use super::scanner::{rv_format_files, rv_FormatOutput as Output};
        rv_format_files(check, stdout, files.len() as u64, |i| prepare(&files[i as usize]), |action| {
            match action {
                Output::v_Preview(text) => print!("{text}"),
                Output::v_Difference(i) => println!("Would format {}", files[i as usize].display()),
                Output::v_Save(i, before, after) => {
                    let file = &files[i as usize];
                    save(file, &before, &after)?;
                    println!("Formatted {}", file.display());
                }
            }
            Ok(())
        })
    }
    #[cfg(not(rv_scanner))]
    {
        if stdout && (check || files.len() != 1) {
            return Err("fmt --stdout expects one source and no --check".into());
        }
        let mut edits = Vec::new();
        for file in files {
            let (before, after) = prepare(&file)?;
            if stdout {
                print!("{after}");
                return Ok(());
            }
            if before != after {
                edits.push((file, before, after));
            }
        }
        for (file, before, after) in &edits {
            if check {
                println!("Would format {}", file.display());
            } else {
                save(file, before, after)?;
                println!("Formatted {}", file.display());
            }
        }
        if check && !edits.is_empty() {
            return Err("run rustv fmt to apply formatting".into());
        }
        Ok(())
    }
}
