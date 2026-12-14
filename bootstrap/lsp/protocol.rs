// SPDX-License-Identifier: GPL-3.0-only
//! Language Server Protocol framing and UTF-16 document coordinates.
use super::{Result, Value};
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;

pub(super) fn quote(s: &str) -> String {
    use std::fmt::Write;
    let mut text = String::with_capacity(s.len() + 2);
    text.push('"');
    for c in s.chars() {
        match c {
            '"' => text.push_str("\\\""),
            '\\' => text.push_str("\\\\"),
            '\n' => text.push_str("\\n"),
            '\r' => text.push_str("\\r"),
            '\t' => text.push_str("\\t"),
            '\0'..='\u{1f}' => write!(text, "\\u{:04x}", c as u32).unwrap(),
            _ => text.push(c),
        }
    }
    text.push('"');
    text
}

pub(super) fn read(input: &mut impl BufRead) -> Result<Option<Vec<u8>>> {
    let mut length = None;
    let mut head = String::new();
    loop {
        if head.len() >= 8192 {
            return Err("oversized protocol header".into());
        }
        let pos = head.len();
        let n = input
            .by_ref()
            .take((8192 - pos) as u64)
            .read_line(&mut head)
            .map_err(|e| e.to_string())?;
        if n == 0 && pos == 0 {
            return Ok(None);
        }
        if n == 0 {
            return Err("unexpected end of protocol header".into());
        }
        let line = head[pos..].trim_end();
        if line.is_empty() {
            break;
        }
        let (key, value) = line.split_once(':').ok_or("invalid header")?;
        if key.eq_ignore_ascii_case("content-length") {
            if length.is_some() {
                return Err("duplicate Content-Length".into());
            }
            length = Some(
                value
                    .trim()
                    .parse::<usize>()
                    .map_err(|_| "invalid Content-Length")?,
            );
        }
    }
    let size = length
        .filter(|n| *n <= 16 * 1024 * 1024)
        .ok_or("missing or oversized Content-Length")?;
    let mut data = vec![0; size];
    input.read_exact(&mut data).map_err(|e| e.to_string())?;
    Ok(Some(data))
}

pub(super) fn send(data: &str) -> Result<()> {
    let mut out = std::io::stdout().lock();
    write!(out, "Content-Length: {}\r\n\r\n{data}", data.len())
        .and_then(|_| out.flush())
        .map_err(|e| e.to_string())
}

pub(super) fn path(uri: &str) -> Result<PathBuf> {
    let raw = uri.strip_prefix("file://").ok_or("expected a file URI")?;
    let raw = raw
        .strip_prefix("localhost/")
        .map(|s| format!("/{s}"))
        .unwrap_or_else(|| raw.to_owned());
    if !raw.starts_with('/') || raw.starts_with("//") || raw.contains(['?', '#']) {
        return Err("expected a local file URI".into());
    }
    let mut b = Vec::new();
    let mut chars = raw.bytes();
    while let Some(c) = chars.next() {
        if c == b'%' {
            let mut digit = || {
                chars
                    .next()
                    .and_then(|c| (c as char).to_digit(16))
                    .ok_or("invalid URI escape")
            };
            b.push((digit()? * 16 + digit()?) as u8);
        } else {
            b.push(c);
        }
    }
    let s = String::from_utf8(b).map_err(|_| "expected UTF-8 file name")?;
    if s.contains('\0') {
        return Err("invalid file name".into());
    }
    #[cfg(windows)]
    let s = s.trim_start_matches('/');
    let path = PathBuf::from(s);
    if !path.is_absolute() {
        return Err("expected an absolute file URI".into());
    }
    Ok(normalize(path))
}

pub(super) fn normalize(path: PathBuf) -> PathBuf {
    path.canonicalize().unwrap_or(path)
}

#[derive(Clone, Copy, Default)]
pub(super) struct Position {
    pub line: usize,
    pub character: usize,
}
impl Position {
    pub fn read(value: &Value) -> Result<Self> {
        Ok(Self {
            line: value.field("line")?.uint()?,
            character: value.field("character")?.uint()?,
        })
    }
    pub fn json(self) -> String {
        format!(
            "{{\"line\":{},\"character\":{}}}",
            self.line, self.character
        )
    }
}

pub(super) struct Lines(Vec<usize>);
impl Lines {
    pub fn new(source: &str) -> Self {
        let mut starts = vec![0];
        starts.extend(source.match_indices('\n').map(|(n, _)| n + 1));
        Self(starts)
    }
    fn row<'a>(&self, src: &'a str, line: usize) -> (usize, &'a str) {
        let start = self.0.get(line).copied().unwrap_or(src.len());
        let end = self
            .0
            .get(line.saturating_add(1))
            .copied()
            .unwrap_or(src.len());
        (start, src[start..end].trim_end_matches(['\r', '\n']))
    }
    pub fn offset(&self, src: &str, pos: Position) -> usize {
        let (start, row) = self.row(src, pos.line);
        let mut units = 0;
        for (i, c) in row.char_indices() {
            units += c.len_utf16();
            if units > pos.character {
                return start + i;
            }
        }
        start + row.len()
    }
    pub fn scalar(&self, src: &str, line: usize, col: usize) -> usize {
        let (start, row) = self.row(src, line.saturating_sub(1));
        start
            + row
                .char_indices()
                .nth(col.saturating_sub(1))
                .map_or(row.len(), |(i, _)| i)
    }
    pub fn at(&self, src: &str, offset: usize) -> Position {
        let offset = src.floor_char_boundary(offset.min(src.len()));
        let line = self.0.partition_point(|&n| n <= offset) - 1;
        let character = src[self.0[line]..offset].encode_utf16().count();
        Position { line, character }
    }
    pub fn range(&self, src: &str, start: usize, end: usize) -> String {
        format!(
            "{{\"start\":{},\"end\":{}}}",
            self.at(src, start).json(),
            self.at(src, end).json()
        )
    }
}
