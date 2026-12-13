// SPDX-License-Identifier: GPL-3.0-only
//! Metadata and paged reads for interactive Parquet browsers.
use super::{worker, Failure, ParquetRecordBatchReaderBuilder, ProjectionMask, RvList, TaskFuture};
use arrow_json::writer::{LineDelimited, WriterBuilder};
use std::{
    collections::BTreeSet,
    fs::File,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct Column {
    pub p_name: String,
    pub p_data_type: String,
    pub p_nullable: bool,
}

#[derive(Clone)]
pub struct RowGroup {
    pub p_start: u64,
    pub p_rows: u64,
    pub p_compressed_bytes: u64,
    pub p_uncompressed_bytes: u64,
}

#[derive(Clone)]
pub struct FileInfo {
    pub p_rows: u64,
    pub p_columns: RvList<Column>,
    pub p_groups: RvList<RowGroup>,
}

#[derive(Clone)]
pub struct Page {
    pub p_offset: u64,
    pub p_total: u64,
    pub p_rows: RvList<String>,
    pub p_previous: Option<u64>,
    pub p_next: Option<u64>,
}

fn reader(path: &Path) -> Result<ParquetRecordBatchReaderBuilder<File>, Failure> {
    if !std::fs::symlink_metadata(path)?.file_type().is_file() {
        return Err("expected a regular Parquet file".into());
    }
    Ok(ParquetRecordBatchReaderBuilder::try_new(File::open(path)?)?)
}

pub fn rv_inspect(path: PathBuf) -> TaskFuture<Result<FileInfo, String>> {
    Box::pin(worker(move || {
        inspect(&path).map_err(|e| format!("cannot inspect {}: {e}", path.display()))
    }))
}

fn inspect(path: &Path) -> Result<FileInfo, Failure> {
    let builder = reader(path)?;
    let rows = u64::try_from(builder.metadata().file_metadata().num_rows())?;
    let columns = builder
        .schema()
        .fields()
        .iter()
        .map(|field| Column {
            p_name: field.name().clone(),
            p_data_type: field.data_type().to_string(),
            p_nullable: field.is_nullable(),
        })
        .collect();
    let mut groups = Vec::new();
    let mut start = 0u64;
    for group in builder.metadata().row_groups() {
        let count = u64::try_from(group.num_rows())?;
        groups.push(RowGroup {
            p_start: start,
            p_rows: count,
            p_compressed_bytes: group.compressed_size().try_into()?,
            p_uncompressed_bytes: group.total_byte_size().try_into()?,
        });
        start = start.checked_add(count).ok_or("row group size overflow")?;
    }
    if start != rows {
        return Err("row group counts disagree with file metadata".into());
    }
    Ok(FileInfo {
        p_rows: rows,
        p_columns: RvList::from_vec(columns),
        p_groups: RvList::from_vec(groups),
    })
}

pub fn rv_read_page(
    path: PathBuf,
    offset: u64,
    limit: u64,
    columns: RvList<String>,
) -> TaskFuture<Result<Page, String>> {
    Box::pin(worker(move || {
        read_page(&path, offset, limit, columns)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))
    }))
}

fn read_page(
    path: &Path,
    offset: u64,
    limit: u64,
    columns: RvList<String>,
) -> Result<Page, Failure> {
    if limit == 0 {
        return Err("page size must be positive".into());
    }
    let builder = reader(path)?;
    let total = u64::try_from(builder.metadata().file_metadata().num_rows())?;
    let offset = offset.min(total);
    let expected = usize::try_from(limit.min(total - offset))?;
    let names: Vec<_> = columns.elements().collect();
    let mut requested = BTreeSet::new();
    for name in &names {
        if !requested.insert(name) {
            return Err(format!("duplicate column {name}").into());
        }
    }
    let mut seen = BTreeSet::new();
    let mut indices = Vec::new();
    for (index, field) in builder.schema().fields().iter().enumerate() {
        if requested.is_empty() || requested.contains(field.name()) {
            if !seen.insert(field.name()) {
                return Err(format!("ambiguous column {}", field.name()).into());
            }
            indices.push(index);
        }
    }
    if let Some(name) = requested.difference(&seen).next() {
        return Err(format!("missing column {name}").into());
    }
    let mut rows = Vec::new();
    if expected > 0 {
        let mask = ProjectionMask::roots(builder.parquet_schema(), indices);
        let batches = builder
            .with_projection(mask)
            .with_offset(usize::try_from(offset)?)
            .with_limit(expected)
            .with_batch_size(expected.min(1024))
            .build()?;
        for batch in batches {
            let batch = batch?;
            let mut writer = WriterBuilder::new()
                .with_explicit_nulls(true)
                .build::<_, LineDelimited>(Vec::new());
            writer.write(&batch)?;
            writer.finish()?;
            let lines = String::from_utf8(writer.into_inner())?;
            rows.extend(lines.lines().map(str::to_owned));
        }
    }
    if rows.len() != expected {
        return Err("page length disagrees with file metadata".into());
    }
    let end = offset + expected as u64;
    Ok(Page {
        p_offset: offset,
        p_total: total,
        p_rows: RvList::from_vec(rows),
        p_previous: (offset > 0).then_some(offset.saturating_sub(limit)),
        p_next: (end < total).then_some(end),
    })
}
