// SPDX-License-Identifier: GPL-3.0-only
//! Fixed-column records for native streams and in-memory WebAssembly programs.
use crate::csv_format::{rv_dialect, Dialect};
use ::csv::{ByteRecord, DeserializeErrorKind, ErrorKind};
use rustv_std::{prelude::TaskFuture, RvList};
use serde::{de::DeserializeOwned, Serialize};
use std::collections::HashSet;
use std::sync::Arc;

/// A header name and whether its field is optional, in declaration order.
pub trait Record {
    const COLUMNS: &'static [(&'static str, bool)];
}

// Only a single scalar or optional scalar can occupy a column. In particular
// a variable length sequence must never shift the following fields.
pub trait Cell {
    const OPTIONAL: bool;
}

macro_rules! cells {
    ($($scalar:ty),*) => {$(
        impl Cell for $scalar { const OPTIONAL: bool = false; }
        impl Cell for Option<$scalar> { const OPTIONAL: bool = true; }
    )*};
}
cells!(String, bool, u64, i64, f32, f64);

pub async fn rv_columns<T: Record>() -> RvList<String> {
    RvList::new(
        T::COLUMNS
            .iter()
            .map(|(name, _)| (*name).to_owned())
            .collect(),
    )
}

pub(crate) fn check_header<T: Record>(header: &ByteRecord) -> Result<(), String> {
    let mut seen = HashSet::with_capacity(header.len());
    for (i, bytes) in header.iter().enumerate() {
        let name = std::str::from_utf8(bytes)
            .map_err(|_| format!("CSV header column {}: expected UTF-8 text", i + 1))?;
        if !seen.insert(name) {
            return Err(format!("CSV header: duplicate column {name:?}"));
        }
    }
    for &(name, optional) in T::COLUMNS {
        if !optional && !seen.contains(name) {
            return Err(format!("CSV header: missing column {name:?}"));
        }
    }
    Ok(())
}

pub(crate) fn decode_record<T: Record + DeserializeOwned>(
    record: &ByteRecord,
    header: Option<&ByteRecord>,
) -> Result<T, String> {
    // The CSV parser tracks record numbers across quoted newlines. Count
    // the header as record 1, independently of physical line numbers.
    let number = record
        .position()
        .map_or(1, |pos| pos.record().saturating_add(1));
    let expected = header.map_or(T::COLUMNS.len(), ByteRecord::len);
    if record.len() != expected {
        return Err(format!(
            "CSV record {number}: expected {expected} columns, found {}",
            record.len()
        ));
    }
    record.deserialize(header).map_err(|error| {
        let ErrorKind::Deserialize { err, .. } = error.kind() else {
            return format!("CSV record {number}: {error}");
        };
        let mut field = String::new();
        if let Some(index) = err.field().and_then(|i| usize::try_from(i).ok()) {
            let name = match header {
                Some(labels) => labels.get(index).and_then(|b| std::str::from_utf8(b).ok()),
                None => T::COLUMNS.get(index).map(|&(name, _)| name),
            };
            field = name.map_or_else(
                || format!(" column {}", index + 1),
                |key| format!(" field {key:?}"),
            );
        }
        let reason = match err.kind() {
            DeserializeErrorKind::ParseInt(_) => "expected an integer".to_owned(),
            DeserializeErrorKind::ParseBool(_) => "expected true or false".to_owned(),
            DeserializeErrorKind::ParseFloat(_) => "expected a number".to_owned(),
            DeserializeErrorKind::InvalidUtf8(_) => "expected UTF-8 text".to_owned(),
            other => other.to_string(),
        };
        format!("CSV record {number}{field}: {reason}")
    })
}

fn decode<T: Record + DeserializeOwned + Clone>(
    bytes: &[u8],
    dialect: Dialect,
) -> Result<RvList<T>, String> {
    // Check width after reading so diagnostics are consistent across
    // delimiters, including a flexible reader used with a fixed record.
    let mut reader = dialect.reader()?.flexible(true).from_reader(bytes);
    let header = if dialect.p_headers {
        let labels = reader.byte_headers().map_err(|e| e.to_string())?;
        check_header::<T>(labels)?;
        Some(labels.clone())
    } else {
        None
    };
    let mut row = ByteRecord::new();
    let mut rows = Vec::new();
    while reader
        .read_byte_record(&mut row)
        .map_err(|e| e.to_string())?
    {
        rows.push(decode_record(&row, header.as_ref())?);
    }
    Ok(RvList::new(rows))
}

pub async fn rv_decode<T: Record + DeserializeOwned + Clone>(
    text: String,
) -> Result<RvList<T>, String> {
    decode(text.as_bytes(), rv_dialect().await)
}

pub async fn rv_decode_with<T: Record + DeserializeOwned + Clone>(
    data: Arc<[u8]>,
    dialect: Dialect,
) -> Result<RvList<T>, String> {
    decode(&data, dialect)
}

pub(crate) fn write_header<T: Record, W: std::io::Write>(
    writer: &mut ::csv::Writer<W>,
) -> Result<(), String> {
    writer
        .write_record(T::COLUMNS.iter().map(|&(name, _)| name))
        .map_err(|e| e.to_string())
}

fn encode<T: Record + Serialize>(records: RvList<T>, dialect: Dialect) -> Result<Vec<u8>, String> {
    let mut writer = dialect.writer()?.has_headers(false).from_writer(Vec::new());
    if dialect.p_headers {
        write_header::<T, _>(&mut writer)?;
    }
    for record in records.as_slice() {
        writer.serialize(record).map_err(|e| e.to_string())?;
    }
    writer.into_inner().map_err(|e| e.to_string())
}

pub async fn rv_encode<T: Record + Serialize>(records: RvList<T>) -> Result<String, String> {
    String::from_utf8(encode(records, rv_dialect().await)?).map_err(|e| e.to_string())
}

pub async fn rv_encode_with<T: Record + Serialize>(
    records: RvList<T>,
    dialect: Dialect,
) -> Result<Arc<[u8]>, String> {
    encode(records, dialect).map(Arc::from)
}

pub fn rv_parse(input: String) -> TaskFuture<Result<RvList<RvList<String>>, String>> {
    Box::pin(async move {
        let mut rows = Vec::new();
        for row in ::csv::ReaderBuilder::new()
            .has_headers(false)
            .from_reader(input.as_bytes())
            .records()
        {
            rows.push(RvList::new(
                row.map_err(|e| e.to_string())?
                    .iter()
                    .map(str::to_owned)
                    .collect(),
            ));
        }
        Ok(RvList::new(rows))
    })
}
