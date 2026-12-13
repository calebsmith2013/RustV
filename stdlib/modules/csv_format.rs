// SPDX-License-Identifier: GPL-3.0-only
//! Shared by native streams and the in-memory browser SDK. Rows preserve
//! arbitrary bytes. Decoding a field as text is an explicit client decision.
use ::csv::{ByteRecord, QuoteStyle, ReaderBuilder, Terminator, WriterBuilder};
use rustv_std::RvList;
use std::io::{self, Write};
use std::sync::Arc;

pub(crate) type Row = RvList<Arc<[u8]>>;
pub(crate) type Rows = RvList<Row>;

#[derive(Clone)]
#[cfg_attr(target_arch = "wasm32", derive(serde::Deserialize, serde::Serialize))]
pub struct Dialect {
    pub p_delimiter: u64,
    pub p_headers: bool,
    pub p_flexible: bool,
    pub p_quote: u64,
    pub p_quoting: bool,
    pub p_double_quote: bool,
    pub p_escape: Option<u64>,
    pub p_quote_style: String,
    pub p_record_end: Option<u64>,
    pub p_crlf: bool,
}

pub async fn rv_dialect() -> Dialect {
    Dialect {
        p_delimiter: 44,
        p_headers: true,
        p_flexible: false,
        p_quote: 34,
        p_quoting: true,
        p_double_quote: true,
        p_escape: None,
        p_quote_style: "necessary".into(),
        p_record_end: None,
        p_crlf: false,
    }
}

fn byte(value: u64) -> Result<u8, String> {
    value
        .try_into()
        .map_err(|_| format!("CSV control byte {value} exceeds 255"))
}

impl Dialect {
    pub(crate) fn reader(&self) -> Result<ReaderBuilder, String> {
        let mut builder = ReaderBuilder::new();
        builder
            .has_headers(self.p_headers)
            .flexible(self.p_flexible)
            .delimiter(byte(self.p_delimiter)?)
            .quote(byte(self.p_quote)?)
            .quoting(self.p_quoting)
            .double_quote(self.p_double_quote)
            .escape(self.p_escape.map(byte).transpose()?);
        if let Some(end) = self.p_record_end {
            builder.terminator(Terminator::Any(byte(end)?));
        }
        Ok(builder)
    }

    pub(crate) fn writer(&self) -> Result<WriterBuilder, String> {
        let style = match self.p_quote_style.as_str() {
            "necessary" => QuoteStyle::Necessary,
            "always" => QuoteStyle::Always,
            "never" => QuoteStyle::Never,
            "non_numeric" => QuoteStyle::NonNumeric,
            _ => return Err("unknown CSV quote style".into()),
        };
        let terminator = match self.p_record_end {
            Some(end) => Terminator::Any(byte(end)?),
            None if self.p_crlf => Terminator::CRLF,
            None => Terminator::Any(b'\n'),
        };
        let mut builder = WriterBuilder::new();
        builder
            .buffer_capacity(32768)
            .flexible(self.p_flexible)
            .delimiter(byte(self.p_delimiter)?)
            .quote(byte(self.p_quote)?)
            .quote_style(if self.p_quoting {
                style
            } else {
                QuoteStyle::Never
            })
            .double_quote(self.p_double_quote)
            .escape(byte(self.p_escape.unwrap_or(92))?)
            .terminator(terminator);
        Ok(builder)
    }
}

pub(crate) fn fields(record: &ByteRecord) -> Row {
    RvList::new(record.iter().map(Arc::from).collect())
}

pub async fn rv_decode_rows(data: Arc<[u8]>, dialect: Dialect) -> Result<Rows, String> {
    let mut input = dialect.reader()?.from_reader(&*data);
    let mut row = ByteRecord::new();
    let mut rows = Vec::new();
    while input
        .read_byte_record(&mut row)
        .map_err(|e| e.to_string())?
    {
        rows.push(fields(&row));
    }
    Ok(RvList::new(rows))
}

pub async fn rv_encode_rows(rows: Rows, dialect: Dialect) -> Result<Arc<[u8]>, String> {
    let mut writer = dialect.writer()?.from_writer(Vec::new());
    for row in rows.elements() {
        writer
            .write_record(row.elements())
            .map_err(|e| e.to_string())?;
    }
    Ok(writer.into_inner().map_err(|e| e.to_string())?.into())
}

// Turn elastic tab stops into a byte string while limiting expansion.
// A single wide column must not be able to allocate gigabytes of padding.
struct Limited(Vec<u8>);
impl Write for Limited {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if bytes.len() > 64 * 1024 * 1024 - self.0.len() {
            return Err(io::Error::other("aligned output exceeds 64 MiB"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

pub async fn rv_align_tabs(data: Arc<[u8]>, width: u64, padding: u64) -> Result<Arc<[u8]>, String> {
    if width > 65536 || padding > 65536 {
        return Err("column width or padding exceeds 65536".into());
    }
    let mut writer = tabwriter::TabWriter::new(Limited(Vec::new()))
        .minwidth(width as usize)
        .padding(padding as usize);
    writer.write_all(&data).map_err(|e| e.to_string())?;
    Ok(writer.into_inner().map_err(|e| e.to_string())?.0.into())
}
