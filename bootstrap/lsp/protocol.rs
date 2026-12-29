// SPDX-License-Identifier: GPL-3.0-only
//! Language Server Protocol framing and UTF-16 document coordinates.
use super::{Result, Value};
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;

#[cfg(rv_scanner)]
use super::super::scanner;

pub(super) use super::json::quote;

pub(super) fn read(input: &mut impl BufRead) -> Result<Option<Vec<u8>>> {
    read_limit(input, 16 * 1024 * 1024)
}

#[cfg(rv_scanner)]
pub(super) fn read_limit(input: &mut impl BufRead, limit: usize) -> Result<Option<Vec<u8>>> {
    let size = scanner::rv_editor_message(limit as u64, usize::MAX as u64, |room| {
        let mut line = String::new();
        input.by_ref().take(room).read_line(&mut line).map_err(|e| e.to_string())?;
        Ok(line)
    })?;
    let Some(size) = size else { return Ok(None) };
    let mut data = vec![0; size as usize];
    input.read_exact(&mut data).map_err(|e| e.to_string())?;
    Ok(Some(data))
}

#[cfg(not(rv_scanner))]
pub(super) fn read_limit(input: &mut impl BufRead, limit: usize) -> Result<Option<Vec<u8>>> {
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
        .filter(|n| *n <= limit)
        .ok_or("missing or oversized Content-Length")?;
    let mut data = vec![0; size];
    input.read_exact(&mut data).map_err(|e| e.to_string())?;
    Ok(Some(data))
}

pub(super) fn send(data: &str) -> Result<()> {
    write_message(&mut std::io::stdout().lock(), data)
}

pub(super) fn write_message(out: &mut impl Write, data: &str) -> Result<()> {
    #[cfg(rv_scanner)]
    let sent = out.write_all(scanner::rv_editor_frame(data.len() as u64).as_bytes())
        .and_then(|_| out.write_all(data.as_bytes()));
    #[cfg(not(rv_scanner))]
    let sent = write!(out, "Content-Length: {}\r\n\r\n{data}", data.len());
    sent.and_then(|_| out.flush())
        .map_err(|e| e.to_string())
}

pub(super) fn path(uri: &str) -> Result<PathBuf> {
    #[cfg(rv_scanner)]
    let b = {
        let mut bytes = Vec::with_capacity(uri.len());
        scanner::rv_editor_uri(uri.to_owned(), |c| bytes.push(c as u8))?;
        bytes
    };
    #[cfg(not(rv_scanner))]
    let b = {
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
        b
    };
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
    #[cfg(rv_scanner)]
    pub fn read(value: &Value) -> Result<Self> {
        let (line, character) = scanner::rv_editor_location(value.clone(), usize::MAX as u64)?;
        Ok(Self { line: line as usize, character: character as usize })
    }

    #[cfg(not(rv_scanner))]
    pub fn read(value: &Value) -> Result<Self> {
        Ok(Self {
            line: value.field("line")?.uint()?,
            character: value.field("character")?.uint()?,
        })
    }
    pub fn json(self) -> String {
        #[cfg(rv_scanner)]
        { scanner::rv_editor_point(self.line as u64, self.character as u64) }
        #[cfg(not(rv_scanner))]
        format!(
            "{{\"line\":{},\"character\":{}}}",
            self.line, self.character
        )
    }
}

#[cfg(rv_scanner)]
pub(super) struct Lines(scanner::RvList<u64>);

#[cfg(rv_scanner)]
impl Lines {
    pub fn new(source: &str) -> Self {
        Self(scanner::rv_editor_lines(source.len() as u64, |i| source.as_bytes()[i as usize] as u64))
    }

    pub fn offset(&self, src: &str, pos: Position) -> usize {
        scanner::rv_editor_offset(self.0.clone(), src.len() as u64, pos.line as u64, pos.character as u64,
            false, |i| src.as_bytes()[i as usize] as u64) as usize
    }

    pub fn scalar(&self, src: &str, line: usize, col: usize) -> usize {
        scanner::rv_editor_offset(self.0.clone(), src.len() as u64, line as u64, col as u64,
            true, |i| src.as_bytes()[i as usize] as u64) as usize
    }

    pub fn human(&self, src: &str, offset: usize) -> (usize, usize) {
        let (line, col) = scanner::rv_editor_position(self.0.clone(), src.len() as u64, offset as u64,
            true, |i| src.as_bytes()[i as usize] as u64);
        (line as usize, col as usize)
    }

    pub fn at(&self, src: &str, offset: usize) -> Position {
        let (line, column) = scanner::rv_editor_position(self.0.clone(), src.len() as u64, offset as u64,
            false, |i| src.as_bytes()[i as usize] as u64);
        Position { line: line as usize, character: column as usize }
    }

    pub fn range(&self, src: &str, start: usize, end: usize) -> String {
        let point = |offset: usize| scanner::rv_editor_position(self.0.clone(), src.len() as u64,
            offset as u64, false, |i| src.as_bytes()[i as usize] as u64);
        scanner::rv_editor_range(point(start), point(end))
    }
}

#[cfg(not(rv_scanner))]
pub(super) struct Lines(Vec<usize>);
#[cfg(not(rv_scanner))]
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
    pub fn human(&self, src: &str, offset: usize) -> (usize, usize) {
        let offset = src.floor_char_boundary(offset.min(src.len()));
        let line = self.0.partition_point(|&n| n <= offset) - 1;
        (line + 1, src[self.0[line]..offset].chars().count() + 1)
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
