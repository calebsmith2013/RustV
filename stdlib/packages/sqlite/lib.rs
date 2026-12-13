// SPDX-License-Identifier: GPL-3.0-only
#![forbid(unsafe_code)]
//! A single read transaction on an existing SQLite file, off the async executor.

use rusqlite::{
    config::DbConfig,
    fallible_iterator::FallibleIterator,
    hooks::{AuthAction, AuthContext, Authorization},
    params_from_iter,
    types::{Value as SqlValue, ValueRef},
    Batch, Connection, OpenFlags,
};
use rustv_std::{prelude::TaskFuture, worker, RvList};
use serde_json::{Map, Number, Value};
use std::{error::Error, fs, path::PathBuf, time::Duration};

type ReadResult<T> = Result<T, Box<dyn Error>>;

#[derive(Clone)]
pub struct Snapshot {
    pub p_application_id: u64,
    pub p_user_version: u64,
    pub p_rows: RvList<Value>,
}

fn parameter(value: Value) -> ReadResult<SqlValue> {
    Ok(match value {
        Value::Null => SqlValue::Null,
        Value::Bool(flag) => SqlValue::Integer(i64::from(flag)),
        Value::String(text) => SqlValue::Text(text),
        Value::Number(number) if number.is_f64() => {
            SqlValue::Real(number.as_f64().ok_or("invalid real parameter")?)
        }
        Value::Number(number) => {
            SqlValue::Integer(number.as_i64().ok_or("integer outside SQLite range")?)
        }
        _ => return Err("expected a scalar SQL parameter".into()),
    })
}

fn cell(value: ValueRef<'_>) -> ReadResult<Value> {
    Ok(match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(number) => Value::from(number),
        ValueRef::Real(number) => {
            Value::Number(Number::from_f64(number).ok_or("non-finite SQLite real")?)
        }
        ValueRef::Text(bytes) => Value::String(std::str::from_utf8(bytes)?.to_owned()),
        ValueRef::Blob(_) => return Err("use hex() to select a binary column as text".into()),
    })
}

fn authorize(context: AuthContext<'_>) -> Authorization {
    match context.action {
        AuthAction::Read { .. }
        | AuthAction::Select
        | AuthAction::Function { .. }
        | AuthAction::Recursive
        | AuthAction::Transaction { .. }
        | AuthAction::Pragma {
            pragma_name: "application_id" | "user_version",
            pragma_value: None,
        } => Authorization::Allow,
        _ => Authorization::Deny,
    }
}

fn read(
    path: PathBuf,
    sql: String,
    parameters: RvList<Value>,
    max_rows: u64,
    max_bytes: u64,
) -> ReadResult<Snapshot> {
    if !fs::symlink_metadata(&path)?.is_file() {
        return Err("expected a regular SQLite file".into());
    }
    // SQLite's NOFOLLOW applies to every component. Resolve only the parent
    // so Unix paths such as macOS /var/folders work without following a final link.
    let path = std::path::absolute(path)?;
    #[cfg(unix)]
    let path = path
        .parent()
        .ok_or("missing database directory")?
        .canonicalize()?
        .join(path.file_name().ok_or("missing database filename")?);
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_NOFOLLOW;
    let mut db = Connection::open_with_flags(path, flags)?;
    db.busy_timeout(Duration::from_secs(2))?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    db.pragma_update(None, "query_only", true)?;
    db.authorizer(Some(authorize))?;
    let transaction = db.transaction()?;
    let header = |field| {
        transaction
            .pragma_query_value(None, field, |row| row.get::<_, i32>(0))
            .map(|n| n as u32 as u64)
    };
    let application_id = header("application_id")?;
    let user_version = header("user_version")?;
    let mut batch = Batch::new(&transaction, &sql);
    let mut statement = batch.next()?.ok_or("expected one query")?;
    if !statement.readonly() || statement.column_count() == 0 || batch.next()?.is_some() {
        return Err("expected one read-only query".into());
    }
    let names: Vec<_> = statement.column_names().map(str::to_owned).collect();
    if names.iter().collect::<std::collections::HashSet<_>>().len() != names.len() {
        return Err("use unique column names".into());
    }
    let bindings = parameters
        .elements()
        .map(parameter)
        .collect::<ReadResult<Vec<_>>>()?;
    let mut cursor = statement.query(params_from_iter(bindings))?;
    let mut rows = Vec::new();
    // Count the encoded array, including brackets, commas and JSON escapes.
    let mut remaining = max_bytes
        .checked_sub(2)
        .ok_or("SQLite result exceeds byte limit")?;
    while let Some(row) = cursor.next()? {
        if rows.len() as u64 >= max_rows {
            return Err("SQLite result exceeds row limit".into());
        }
        let mut object = Map::new();
        for (index, key) in names.iter().enumerate() {
            let raw = row.get_ref(index)?;
            if let ValueRef::Text(bytes) = raw {
                if bytes.len() as u64 > remaining {
                    return Err("SQLite result exceeds byte limit".into());
                }
            }
            object.insert(key.clone(), cell(raw)?);
        }
        let value = Value::Object(object);
        let size = serde_json::to_vec(&value)?.len() as u64 + u64::from(!rows.is_empty());
        remaining = remaining
            .checked_sub(size)
            .ok_or("SQLite result exceeds byte limit")?;
        rows.push(value);
    }
    drop(cursor);
    drop(statement);
    transaction.commit()?;
    Ok(Snapshot {
        p_application_id: application_id,
        p_user_version: user_version,
        p_rows: RvList::new(rows),
    })
}

/// Read the file header and one parameterized result set from the same snapshot.
pub fn read_snapshot(
    path: PathBuf,
    sql: String,
    parameters: RvList<Value>,
    max_rows: u64,
    max_bytes: u64,
) -> TaskFuture<Result<Snapshot, String>> {
    Box::pin(worker(move || {
        read(path, sql, parameters, max_rows, max_bytes).map_err(|e| e.to_string())
    }))
}
