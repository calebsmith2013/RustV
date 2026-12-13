//! Precompiled Arrow schema and Parquet operations for RustV.
#[path = "../output_file.rs"]
mod output_file;
use arrow_array::{Array, StringArray};
use arrow_schema::{DataType, Schema};
use parquet::{
    arrow::{arrow_reader::ParquetRecordBatchReaderBuilder, ArrowWriter, ProjectionMask},
    basic::{Compression, ZstdLevel},
    file::properties::WriterProperties,
};
use rustv_std::{prelude::TaskFuture, worker, RvList};
use std::{
    fs::File,
    io::Cursor,
    path::{Path, PathBuf},
    sync::Arc,
};
mod browser;
pub use browser::{rv_inspect, rv_read_page, Column, FileInfo, Page, RowGroup};

pub type Field = Arc<arrow_schema::Field>;
type Failure = Box<dyn std::error::Error>;

fn field(name: String, kind: DataType, nullable: bool) -> Field {
    Arc::new(arrow_schema::Field::new(name, kind, nullable))
}
pub async fn rv_utf8(name: String, nullable: bool) -> Field {
    field(name, DataType::Utf8, nullable)
}
pub async fn rv_large_utf8(name: String, nullable: bool) -> Field {
    field(name, DataType::LargeUtf8, nullable)
}
pub async fn rv_boolean(name: String, nullable: bool) -> Field {
    field(name, DataType::Boolean, nullable)
}
pub async fn rv_int64(name: String, nullable: bool) -> Field {
    field(name, DataType::Int64, nullable)
}
pub async fn rv_record(name: String, children: RvList<Field>, nullable: bool) -> Field {
    field(
        name,
        DataType::Struct(children.elements().collect()),
        nullable,
    )
}
pub async fn rv_large_list(name: String, item: Field, nullable: bool) -> Field {
    field(name, DataType::LargeList(item), nullable)
}
pub fn rv_write(
    path: PathBuf,
    fields: RvList<Field>,
    rows: RvList<String>,
) -> TaskFuture<Result<(), String>> {
    rv_write_with_mode(path, fields, rows, 0o600)
}
pub fn rv_write_with_mode(
    path: PathBuf,
    fields: RvList<Field>,
    rows: RvList<String>,
    mode: u64,
) -> TaskFuture<Result<(), String>> {
    Box::pin(worker(move || {
        write(&path, fields, rows, mode)
            .map_err(|e| format!("cannot write {}: {e}", path.display()))
    }))
}
fn write(
    path: &Path,
    fields: RvList<Field>,
    rows: RvList<String>,
    mode: u64,
) -> Result<(), Failure> {
    let schema = Arc::new(Schema::new(fields.elements().collect::<Vec<_>>()));
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent)?;
    let mut file = output_file::temporary(parent, mode)?;
    let properties = WriterProperties::builder()
        .set_compression(Compression::ZSTD(ZstdLevel::try_new(3)?))
        .set_dictionary_enabled(false)
        .build();
    let mut writer = ArrowWriter::try_new(file.as_file_mut(), schema.clone(), Some(properties))?;
    for row in rows.elements() {
        let mut reader = arrow_json::ReaderBuilder::new(schema.clone())
            .with_strict_mode(true)
            .build(Cursor::new(row))?;
        let batch = reader.next().ok_or("expected one JSON row")??;
        if batch.num_rows() != 1 || reader.next().is_some() {
            return Err("expected one JSON row".into());
        }
        writer.write(&batch)?;
    }
    writer.close()?;
    file.as_file().sync_all()?;
    file.persist(path)?;
    #[cfg(unix)]
    File::open(parent)?.sync_all()?;
    Ok(())
}
pub fn rv_required_text_row(
    path: PathBuf,
    names: RvList<String>,
) -> TaskFuture<Result<RvList<String>, String>> {
    Box::pin(worker(move || {
        project(&path, names).map_err(|e| format!("cannot read {}: {e}", path.display()))
    }))
}
fn project(path: &Path, names: RvList<String>) -> Result<RvList<String>, Failure> {
    if !std::fs::symlink_metadata(path)?.file_type().is_file() {
        return Err("expected a regular Parquet file".into());
    }
    let builder = ParquetRecordBatchReaderBuilder::try_new(File::open(path)?)?;
    if builder.metadata().file_metadata().num_rows() != 1 {
        return Err("expected one Parquet row".into());
    }
    let mut indices = Vec::new();
    for name in names.elements() {
        let mut found = builder
            .schema()
            .fields()
            .iter()
            .enumerate()
            .filter(|(_, f)| f.name() == &name);
        let (i, field) = found
            .next()
            .ok_or_else(|| format!("missing column {name}"))?;
        if found.next().is_some() || field.is_nullable() || field.data_type() != &DataType::Utf8 {
            return Err(format!("expected unique required UTF-8 column {name}").into());
        }
        indices.push(i);
    }
    let mask = ProjectionMask::roots(builder.parquet_schema(), indices);
    let mut reader = builder.with_projection(mask).with_batch_size(1).build()?;
    let batch = reader.next().ok_or("expected one readable row")??;
    if batch.num_rows() != 1 || reader.next().is_some() {
        return Err("expected one readable row".into());
    }
    let mut result = Vec::new();
    for name in names.elements() {
        let col = batch
            .column_by_name(&name)
            .and_then(|v| v.as_any().downcast_ref::<StringArray>())
            .ok_or("missing projected string")?;
        if col.is_null(0) {
            return Err(format!("null {name}").into());
        }
        result.push(col.value(0).into());
    }
    Ok(RvList::new(result))
}
