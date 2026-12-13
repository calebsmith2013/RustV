// SPDX-License-Identifier: GPL-3.0-only
#![forbid(unsafe_code)]
//! Bounded transactions for application-owned SQLite databases.
//! SQL comes from the application. Bind data separately.

use rusqlite::{
    config::DbConfig,
    fallible_iterator::FallibleIterator,
    hooks::{AuthAction, AuthContext, Authorization},
    params_from_iter,
    types::Value as SqlValue,
    Batch, Connection, OpenFlags,
};
use rustv_std::{prelude::TaskFuture, worker, RvList};
use serde_json::Value;
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};

type StoreResult<T> = Result<T, Box<dyn Error>>;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const MAX_OPERATIONS: usize = 512;
const MAX_CHANGES: u64 = 1_000_000;

#[derive(Clone)]
pub struct Change {
    sql: String,
    bindings: RvList<Value>,
    expected: u64,
}

#[derive(Clone)]
pub struct Receipt {
    pub p_changes: RvList<u64>,
    pub p_last_insert_ids: RvList<Value>,
    pub p_total_changes: u64,
}

/// Describe one parameterized change and its exact expected affected row count.
pub fn change(sql: String, parameters: RvList<Value>, expected: u64) -> Change {
    Change {
        sql,
        bindings: parameters,
        expected,
    }
}

fn consume(remaining: &mut usize, bytes: usize) -> StoreResult<()> {
    *remaining = remaining
        .checked_sub(bytes)
        .ok_or("SQLite input exceeds byte limit")?;
    Ok(())
}

fn parameter(value: Value, remaining: &mut usize) -> StoreResult<SqlValue> {
    consume(
        remaining,
        match &value {
            Value::String(s) => s.len(),
            _ => 8,
        },
    )?;
    Ok(match value {
        Value::Null => SqlValue::Null,
        Value::Bool(b) => SqlValue::Integer(i64::from(b)),
        Value::Number(n) if n.is_f64() => SqlValue::Real(n.as_f64().ok_or("invalid real")?),
        Value::Number(n) => SqlValue::Integer(n.as_i64().ok_or("integer outside SQLite range")?),
        Value::String(s) => SqlValue::Text(s),
        _ => return Err("expected a scalar SQL parameter".into()),
    })
}

fn authorize(ctx: AuthContext<'_>, creation: Option<&AtomicBool>) -> Authorization {
    let schema = creation.is_some();
    if ctx.accessor.is_some() || ctx.database_name.is_some_and(|name| name != "main") {
        return Authorization::Deny;
    }
    let allowed = match ctx.action {
        AuthAction::CreateTable { .. } | AuthAction::CreateIndex { .. } if schema => {
            if let Some(created) = creation {
                created.store(true, Ordering::Relaxed);
            }
            true
        }
        AuthAction::Reindex { .. } if schema => true,
        AuthAction::Insert { table_name } | AuthAction::Update { table_name, .. } if schema => {
            table_name == "sqlite_master"
        }
        AuthAction::Insert { .. } | AuthAction::Update { .. } | AuthAction::Delete { .. } => {
            !schema
        }
        AuthAction::Read { .. } | AuthAction::Select | AuthAction::Recursive => true,
        AuthAction::Function { function_name } => {
            !function_name.eq_ignore_ascii_case("load_extension")
        }
        _ => false,
    };
    if allowed {
        Authorization::Allow
    } else {
        Authorization::Deny
    }
}

fn statement<'a>(
    db: &'a Connection,
    sql: &str,
    remaining: &mut usize,
) -> StoreResult<rusqlite::Statement<'a>> {
    consume(remaining, sql.len())?;
    let mut batch = Batch::new(db, sql);
    let item = batch.next()?.ok_or("empty SQL statement")?;
    if item.readonly() || item.column_count() != 0 || batch.next()?.is_some() {
        return Err("expected one write without a result set".into());
    }
    Ok(item)
}

fn connect(path: &Path) -> StoreResult<Connection> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Err("expected a regular SQLite file".into());
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_NOFOLLOW
        | OpenFlags::SQLITE_OPEN_PRIVATE_CACHE;
    let mut db = Connection::open_with_flags(path, flags)?;
    db.busy_timeout(Duration::from_secs(1))?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
    db.pragma_update(None, "foreign_keys", true)?;
    db.pragma_update(None, "synchronous", "FULL")?;
    let start = Instant::now();
    db.progress_handler(
        10_000,
        Some(move || start.elapsed() >= Duration::from_secs(5)),
    )?;
    Ok(db)
}

// This function owns the connection. Closing it rolls back an unfinished
// transaction, including on a failed commit. Only the wrapper may end it.
fn commit(
    mut db: Connection,
    app: u32,
    version: u32,
    schema: Option<RvList<String>>,
    changes: RvList<Change>,
) -> StoreResult<Receipt> {
    db.execute_batch("BEGIN IMMEDIATE")?;
    let header = |name| {
        db.pragma_query_value(None, name, |row| row.get::<_, i32>(0))
            .map(|n| n as u32)
    };
    let actual = (header("application_id")?, header("user_version")?);
    let mut remaining = MAX_BYTES;
    if let Some(schema) = schema {
        if actual != (0, 0) {
            return Err("expected a new SQLite file".into());
        }
        db.pragma_update(None, "application_id", app as i32)?;
        db.pragma_update(None, "user_version", version as i32)?;
        let created = Arc::new(AtomicBool::new(false));
        let check = Arc::clone(&created);
        db.authorizer(Some(move |ctx: AuthContext<'_>| {
            authorize(ctx, Some(&check))
        }))?;
        for sql in schema.elements() {
            created.store(false, Ordering::Relaxed);
            let mut ddl = statement(&db, &sql, &mut remaining)?;
            if !created.load(Ordering::Relaxed) {
                return Err("expected CREATE TABLE or CREATE INDEX".into());
            }
            ddl.execute([])?;
        }
    } else if actual != (app, version) {
        return Err("unexpected SQLite application ID or schema version".into());
    }
    db.authorizer(Some(|ctx: AuthContext<'_>| authorize(ctx, None)))?;
    let mut counts = Vec::with_capacity(changes.len());
    let mut ids = Vec::with_capacity(changes.len());
    let start = db.total_changes();
    for (index, item) in changes.elements().enumerate() {
        if item.bindings.len() > 128 {
            return Err("too many SQLite parameters".into());
        }
        let values = item
            .bindings
            .elements()
            .map(|v| parameter(v, &mut remaining))
            .collect::<StoreResult<Vec<_>>>()?;
        let mut stmt = statement(&db, &item.sql, &mut remaining)?;
        let count = stmt.execute(params_from_iter(values))? as u64;
        if count != item.expected {
            return Err(format!(
                "SQLite change {} affected {count} rows, expected {}",
                index + 1,
                item.expected
            )
            .into());
        }
        if db.total_changes() - start > MAX_CHANGES {
            return Err("SQLite transaction exceeds row limit".into());
        }
        counts.push(count);
        ids.push(Value::from(db.last_insert_rowid()));
    }
    let total = db.total_changes() - start;
    db.authorizer(None::<fn(AuthContext<'_>) -> Authorization>)?;
    db.execute_batch("COMMIT")?;
    Ok(Receipt {
        p_changes: RvList::new(counts),
        p_last_insert_ids: RvList::new(ids),
        p_total_changes: total,
    })
}

fn run(
    path: PathBuf,
    application_id: u64,
    user_version: u64,
    schema: Option<RvList<String>>,
    changes: RvList<Change>,
) -> StoreResult<Receipt> {
    let app = u32::try_from(application_id)?;
    let version = u32::try_from(user_version)?;
    if app == 0 {
        return Err("expected a nonzero SQLite application ID".into());
    }
    let operations = schema.as_ref().map_or(0, RvList::len) + changes.len();
    if operations == 0
        || operations > MAX_OPERATIONS
        || schema.as_ref().is_some_and(|s| s.len() == 0)
    {
        return Err("expected 1-512 SQLite operations and a nonempty schema at creation".into());
    }
    let path = std::path::absolute(path)?;
    let directory = path.parent().ok_or("missing database directory")?;
    // NOFOLLOW applies to every path component. Resolve parent aliases such
    // as macOS /var, keeping the final component subject to NOFOLLOW.
    #[cfg(unix)]
    let directory = directory.canonicalize()?;
    let path = directory.join(path.file_name().ok_or("missing database filename")?);
    if schema.is_some() {
        // A database that lost its main file may still have recovery data.
        // Refuse to publish the staged database on top of that name.
        for suffix in ["-journal", "-wal", "-shm"] {
            let mut sibling = path.as_os_str().to_owned();
            sibling.push(suffix);
            match fs::symlink_metadata(sibling) {
                Ok(_) => return Err("SQLite recovery files already exist".into()),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
        }
        let staged = tempfile::NamedTempFile::new_in(directory)?;
        let receipt = commit(connect(staged.path())?, app, version, schema, changes)?;
        staged.persist_noclobber(path)?;
        Ok(receipt)
    } else {
        commit(connect(&path)?, app, version, None, changes)
    }
}

/// Create a new database with tables, indexes and optional initial rows. Never replace a path.
pub fn create(
    path: PathBuf,
    application_id: u64,
    user_version: u64,
    schema: RvList<String>,
    changes: RvList<Change>,
) -> TaskFuture<Result<Receipt, String>> {
    Box::pin(worker(move || {
        run(path, application_id, user_version, Some(schema), changes).map_err(|e| e.to_string())
    }))
}

/// Check the database header and apply all changes inside one immediate transaction.
pub fn apply(
    path: PathBuf,
    application_id: u64,
    user_version: u64,
    changes: RvList<Change>,
) -> TaskFuture<Result<Receipt, String>> {
    Box::pin(worker(move || {
        run(path, application_id, user_version, None, changes).map_err(|e| e.to_string())
    }))
}
