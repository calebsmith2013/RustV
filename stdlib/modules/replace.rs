// SPDX-License-Identifier: GPL-3.0-only
//! Byte regexes preserve non-UTF-8 data, including unmatched bytes.
use super::io::{Reader, Writer};
use regex::bytes::{NoExpand, Regex, RegexBuilder};
use rustv_std::{prelude::TaskFuture, worker};
use std::{
    borrow::Cow,
    io::{BufWriter, Write},
    sync::Arc,
};

pub type BytePattern = Arc<Regex>;

pub async fn rv_matches_bytes(pattern: BytePattern, input: Arc<[u8]>) -> bool {
    pattern.is_match(&input)
}

pub async fn rv_escape(text: String) -> String {
    regex::escape(&text)
}

pub async fn rv_compile_bytes(
    pattern: String,
    ignore_case: bool,
    multiline: bool,
    dot_all: bool,
) -> Result<BytePattern, String> {
    RegexBuilder::new(&pattern)
        .case_insensitive(ignore_case)
        .multi_line(multiline)
        .dot_matches_new_line(dot_all)
        .build()
        .map(Arc::new)
        .map_err(|e| e.to_string())
}

pub async fn rv_replace(
    pattern: super::regex::Pattern,
    input: String,
    replacement: String,
    limit: u64,
    literal: bool,
) -> String {
    let count = usize::try_from(limit).unwrap_or(usize::MAX);
    let result = if literal {
        pattern.replacen(&input, count, regex::NoExpand(&replacement))
    } else {
        pattern.replacen(&input, count, replacement.as_str())
    };
    match result {
        Cow::Borrowed(_) => input,
        Cow::Owned(value) => value,
    }
}

fn replace<'a>(
    pattern: &Regex,
    input: &'a [u8],
    replacement: &[u8],
    limit: u64,
    literal: bool,
) -> Cow<'a, [u8]> {
    let count = usize::try_from(limit).unwrap_or(usize::MAX);
    if literal {
        pattern.replacen(input, count, NoExpand(replacement))
    } else {
        pattern.replacen(input, count, replacement)
    }
}

pub fn rv_replace_bytes(
    pattern: BytePattern,
    input: Arc<[u8]>,
    replacement: Arc<[u8]>,
    limit: u64,
    literal: bool,
) -> TaskFuture<Arc<[u8]>> {
    Box::pin(worker(move || {
        match replace(&pattern, &input, &replacement, limit, literal) {
            Cow::Borrowed(_) => input,
            Cow::Owned(value) => value.into(),
        }
    }))
}

/// Preserve every delimiter and a final unterminated record. There is no
/// extra empty record after a trailing delimiter. The limit is per record.
pub fn rv_replace_records(
    pattern: BytePattern,
    input: Reader,
    output: Writer,
    separator: u64,
    replacement: Arc<[u8]>,
    limit: u64,
    literal: bool,
) -> TaskFuture<Result<u64, String>> {
    Box::pin(worker(move || {
        output.with_writer(|sink| {
            let separator = u8::try_from(separator).map_err(|_| "expected a byte delimiter")?;
            input.with_reader(|source| {
                let mut writer = BufWriter::new(sink);
                let mut record = Vec::new();
                let mut count = 0u64;
                loop {
                    record.clear();
                    if source.read_until(separator, &mut record)? == 0 {
                        break;
                    }
                    let terminated = record.last() == Some(&separator);
                    if terminated {
                        record.pop();
                    }
                    let result = replace(&pattern, &record, &replacement, limit, literal);
                    writer.write_all(&result)?;
                    if terminated {
                        writer.write_all(&[separator])?;
                    }
                    count = count.saturating_add(1);
                }
                writer.flush()?;
                Ok(count)
            })
        })
    }))
}
