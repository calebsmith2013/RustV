// SPDX-License-Identifier: GPL-3.0-only
//! Discover project migrations and stage them as separate RustV modules.
//! Database settings, plans and driver sessions belong to the RustV worker.
use super::{capabilities::Target, launch, project_tools, scanner, sdk_digest::Sha256, Result};
use std::{
    env,
    ffi::OsString,
    fs,
    io::{ErrorKind, Read, Write},
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

const USAGE: &str = "\
rustv db new NAME [FIELD...] [--project DIRECTORY]
rustv db migrate [--from VERSION] [--to VERSION] [--dry-run] [--expect-plan SHA256] [--project DIRECTORY]
rustv db rollback [--from VERSION] [--steps N | --to VERSION] [--dry-run] [--expect-plan SHA256] [--project DIRECTORY]
rustv db status [--json] [--project DIRECTORY]
rustv db version [--project DIRECTORY]
rustv db check [--to VERSION | --only VERSION] [--require-reversible] [--project DIRECTORY]
rustv db plan [--adapter NAME] [--to VERSION | --only VERSION] [--reverse] [--project DIRECTORY]";

const HELP: &str = r#"Run native RustV migrations from db/migrate/VERSION_name.rv in numeric order.
Start with rustv db new create_users email:string:unique. This generates
an editable change function. If db/.gitignore is missing, new creates it
to exclude the generator lock and the default SQLite files.

    use std db as s;

    fn change() -> list<s.Change> {
        [
            s.table("users", [s.string("email")]),
            s.unique_index("users", ["email"])
        ]
    }

Pass name:type fields with optional :nullable and :index or :unique.
Types include string, integer, bigint, boolean, date, datetime, long_text
and binary. Use code:varchar:12, price:decimal:12:2 or user_id:references:users
for types with additional arguments. create_TABLE includes id, created_at
and updated_at through s.table. Use s.create_table to list every column
explicitly. To add fields to an existing table, use add_NAME_to_TABLE.

    rustv db new add_profile_to_users nickname:string:nullable active:boolean:default=true

Without fields, add_COLUMN_to_TABLE generates one nullable string.
For a populated table, make additions nullable or supply a default.
Use :default=VALUE with boolean, integer, bigint, decimal, string or varchar.
For example, price:decimal:12:2:default=0.00 generates
s.default_decimal(s.decimal("price", 12, 2), "0.00"). Values must fit
without rounding. SQLite uses numeric affinity and does not enforce scale.
Generated values are part of the migration source. Keep secrets out of them.

In RustV, columns are required by default. Use s.nullable(s.string("nickname")),
s.default_bool(s.boolean("active"), true) or s.references("user_id", "users").
Use s.varchar("code", 12) or s.decimal("price", 12, 2) for explicit sizes.
To change a table, return operations such as
s.add_column("users", s.nullable(s.date("birthday"))),
s.rename_column("users", "email", "address") or s.index("users", ["address"]).

Set DB_ADAPTER in .env or the process environment. Choose sqlite, postgres,
mysql, mariadb or mssql. SQLite uses DB_NAME (default db/development.sqlite3)
and an optional nonzero DB_APPLICATION_ID. Server connections use DB_HOST,
DB_NAME, DB_USER, DB_PASSWORD and optional DB_PORT, DB_CA_FILE (DER) and
DB_TIMEOUT_MS. TLS is verified. Only trusted PostgreSQL or MySQL on 127.0.0.1
can opt into plaintext with DB_TLS=off.
For client authentication on PostgreSQL, MySQL or MariaDB set both
DB_CLIENT_CERT_FILE and DB_CLIENT_KEY_FILE to DER files. DB_CLIENT_CHAIN_FILES
can list intermediate DER certificates in order, separated by commas.
Keep private keys outside the project.

check evaluates each change() once and checks the selected migrations for
PostgreSQL, MySQL/MariaDB, SQL Server and SQLite without connecting or
loading .env. plan shows SQL for one adapter. Both accept --only VERSION
for one migration or --to VERSION for the complete prefix. plan --reverse
prints undo statements in reverse application order. Offline commands
cannot check the actual database schema or applied hashes.
check --require-reversible fails if any selected file lacks an inverse.
status lists applied and pending files without running migration code.
status --json reports adapter, consistent, current_version, pending and
migrations. Versions are decimal strings. Inconsistent history makes
current_version and pending null and returns a nonzero exit status.
version prints the current version, or 0 for an empty database.
--from requires this exact current version before a write and limits
compilation to the selected range. Use rollback --from VERSION when a
newer pending file cannot compile. All applied checksums are still checked.
--to names the last version to keep applied. migrate only moves forward.
rollback --to 0 undoes every applied migration and may delete all your data.
--dry-run reads history and prints the selected SQL and a plan-sha256 comment.
To apply a reviewed plan, repeat the command with --expect-plan SHA256
in place of --dry-run. This checks the adapter, direction, applied history,
selected sources, SQL and rollback checksums before the first write.
Verify the destination separately. The checksum excludes connection settings
and application data. Migrations are trusted RustV code, including during
a preview. Keep change() deterministic.
Never edit an applied file. Add a migration instead. rollback undoes the
last version by default. Use s.revert(s.index("users", ["email"])) to undo
a known operation in a new migration or s.revert_all(changes) to undo a list
in reverse order. Use s.reversible(forward, backward) for a custom inverse.
Recreating a table or column cannot recover its data.
Rollback SQL must match the checksum recorded at migration time.
MySQL DDL can commit before an error. An incomplete entry such as
applying 2/3 identifies the last statement attempted. It may have committed.
Inspect the schema and rustv_schema_migrations before retrying."#;

const MAX_MIGRATIONS: usize = 1024;
const MAX_SOURCE: u64 = 256 * 1024;
const MAX_TOTAL_SOURCE: u64 = 16 * 1024 * 1024;

struct Migration {
    version: u64,
    name: String,
    path: PathBuf,
    size: u64,
}

fn source_room(remaining: u64, size: u64) -> Result<u64> {
    if size > MAX_SOURCE || size > remaining {
        return Err("migration sources exceed 256 KiB per file or 16 MiB total".into());
    }
    Ok(remaining - size)
}

fn source_budget(files: &[Migration]) -> Result<u64> {
    files.iter().try_fold(MAX_TOTAL_SOURCE, |room, file| source_room(room, file.size))
}

// History commands must still report all missing files if the migration
// directory itself was removed. Only the generator may create directories.
fn directory(root: &Path, create: bool) -> Result<Option<PathBuf>> {
    let mut path = root.to_owned();
    for child in ["db", "migrate"] {
        path.push(child);
        if create {
            if let Err(e) = fs::create_dir(&path) {
                if e.kind() != ErrorKind::AlreadyExists {
                    return Err(format!("cannot create {}: {e}", path.display()));
                }
            }
        }
        match path.symlink_metadata() {
            Ok(info) if info.is_dir() => (),
            Ok(_) => return Err(format!("expected a real directory at {}", path.display())),
            Err(e) if !create && e.kind() == ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("cannot inspect {}: {e}", path.display())),
        }
    }
    Ok(Some(path))
}

fn discover(folder: &Path) -> Result<Vec<Migration>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).map_err(|e| format!("cannot list {}: {e}", folder.display()))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.extension().is_none_or(|s| s != "rv") || entry.file_name().as_encoded_bytes().starts_with(b".") {
            continue;
        }
        let metadata = entry.metadata().map_err(|e| format!("cannot inspect {}: {e}", path.display()))?;
        if !metadata.is_file() {
            return Err(format!("expected a regular migration file at {}", path.display()));
        }
        let invalid = || format!("expected a positive VERSION_name.rv in db/migrate, found {}", path.display());
        let (number, name) = path.file_stem().and_then(|s| s.to_str())
            .and_then(|stem| stem.split_once('_')).ok_or_else(invalid)?;
        if !scanner::rv_database_name(name.to_owned(), 120) { return Err(invalid()); }
        let version = scanner::rv_database_version(number.to_owned()).filter(|&i| i > 0).ok_or_else(invalid)?;
        if files.len() == MAX_MIGRATIONS {
            return Err(format!("expected at most {MAX_MIGRATIONS} migrations"));
        }
        files.push(Migration { version, name: name.to_owned(), path, size: metadata.len() });
    }
    files.sort_by_key(|f| f.version);
    for pair in files.windows(2) {
        if pair[0].version == pair[1].version {
            return Err(format!("duplicate migration version {} in {} and {}",
                pair[0].version, pair[0].path.display(), pair[1].path.display()));
        }
    }
    Ok(files)
}

// Publish complete files without replacing existing entries. Keep
// exclusive creation for filesystems without hard links.
fn publish(path: &Path, data: &[u8]) -> Result<bool> {
    let work = launch::Work::new(path.parent().ok_or("expected a migration directory")?)?;
    let temp = work.0.join("source");
    fs::write(&temp, data).map_err(|e| format!("cannot stage {}: {e}", path.display()))?;
    match fs::hard_link(&temp, path) {
        Ok(()) => return Ok(true),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Ok(false),
        Err(_) => (),
    }
    let mut file = match fs::File::create_new(path) {
        Ok(file) => file,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Ok(false),
        Err(e) => return Err(format!("cannot create {}: {e}", path.display())),
    };
    if let Err(e) = file.write_all(data) {
        drop(file);
        let _ = fs::remove_file(path);
        return Err(format!("cannot write {}: {e}", path.display()));
    }
    Ok(true)
}

// Lock before discovering the highest version, including when two
// generators request different filenames during the same millisecond.
fn create(root: &Path, name: &str, source: &str) -> Result<()> {
    if source.len() as u64 > MAX_SOURCE {
        return Err("generated migration exceeds 256 KiB. Split the fields into smaller migrations".into());
    }
    let folder = directory(root, true)?.ok_or("cannot create db/migrate")?;
    let db = root.join("db");
    let lock = db.join(".rustv-new.lock");
    if lock.symlink_metadata().is_ok_and(|m| !m.is_file()) {
        return Err(format!("expected a regular lock file at {}", lock.display()));
    }
    let guard = fs::File::options().write(true).create(true).truncate(false).open(&lock)
        .map_err(|e| format!("cannot open {}: {e}", lock.display()))?;
    guard.lock().map_err(|e| format!("cannot lock {}: {e}", lock.display()))?;
    let files = discover(&folder)?;
    if files.len() >= MAX_MIGRATIONS { return Err("too many migrations".into()); }
    source_room(source_budget(&files)?, source.len() as u64)?;
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_millis();
    let next = files.last().map_or(0, |f| f.version as u128) + 1;
    let version = i64::try_from(millis.max(next)).map_err(|_| "migration version overflow")?;
    let path = folder.join(format!("{version}_{name}.rv"));
    // Leave the project's own rules intact. Keep the lock between runs
    // so waiting generators always acquire the same file.
    let ignore = db.join(".gitignore");
    if ignore.symlink_metadata().is_err() {
        publish(&ignore, b"/.rustv-new.lock\n/development.sqlite3\n/development.sqlite3-*\n")?;
    }
    if !publish(&path, source.as_bytes())? {
        return Err(format!("{} already exists", path.display()));
    }
    super::write_info(format_args!("Created {}", path.display()))
}

fn migration_index(files: &[Migration], version: u64) -> Result<usize> {
    files.binary_search_by_key(&version, |m| m.version)
        .map_err(|_| format!("no migration with version {version} in db/migrate"))
}

fn prefix(files: &[Migration], version: Option<u64>) -> Result<Option<usize>> {
    match version {
        None => Ok(None),
        Some(0) => Ok(Some(0)),
        Some(v) => Ok(Some(migration_index(files, v)? + 1)),
    }
}

// Take the digest and the executable module from the same bounded read.
// Normalize checkout line endings so a cross-platform checkout is usable.
fn catalog(
    files: &[Migration],
    plan: &scanner::rv_DatabaseCommand,
    offline: bool,
    sources: &mut Vec<(String, String)>,
) -> Result<()> {
    let start = prefix(files, plan.p_origin)?;
    let stop = prefix(files, plan.p_target)?;
    let selected = match plan.p_action.as_str() {
        "status" | "version" => 0..0,
        "rollback" => {
            let first = stop.or_else(|| start.map(|n| n.saturating_sub(plan.p_steps as usize)));
            first.unwrap_or(0)..start.unwrap_or(files.len())
        }
        _ => start.unwrap_or(0)..stop.unwrap_or(files.len()),
    };
    let mut imports = String::from("use std db;\n");
    let mut body = String::from("fn migration_files() -> list<Migration> {\n    let mut files = list<Migration>();\n");
    // Offline commands have no history to reconcile beyond their endpoint.
    let files = if offline { &files[..selected.end] } else { files };
    // Reject an oversized inventory before hashing any files. Bound the
    // reads independently in case a file has grown since discovery.
    source_budget(files)?;
    let mut room = MAX_TOTAL_SOURCE;
    for (index, file) in files.iter().enumerate() {
        let mut source = Vec::new();
        fs::File::open(&file.path).and_then(|f| f.take(room.min(MAX_SOURCE) + 1).read_to_end(&mut source))
            .map_err(|e| format!("cannot read {}: {e}", file.path.display()))?;
        room = source_room(room, source.len() as u64)?;
        // A damaged source must still show up as changed in status.
        // Decode only files whose migration bodies will be compiled.
        if source.contains(&b'\r') {
            let mut end = 0;
            for i in 0..source.len() {
                if source[i] == b'\r' && source.get(i + 1) == Some(&b'\n') { continue; }
                source[end] = source[i];
                end += 1;
            }
            source.truncate(end);
        }
        let checksum = if offline {
            String::new()
        } else {
            let mut hash = Sha256::new();
            hash.update(&source);
            hash.finish()
        };
        let version = file.version;
        let callback = if !selected.contains(&index) {
            // Keep checksums for history but do not compile bodies outside
            // the requested range, or any project code for status/version.
            "empty_changes".to_owned()
        } else {
            let source = std::str::from_utf8(&source)
                .map_err(|_| format!("expected UTF-8 migration source in {}", file.path.display()))?;
            let module = format!("migration_{version}");
            imports.push_str(&format!("use local {module};\n"));
            // Keep diagnostics on the same line numbers as the editable file.
            let staged = format!("module {module}; {source}\n\npub fn rustv_changes() -> list<db.Change> {{ change() }}\n");
            let filename = file.path.file_name().and_then(|s| s.to_str()).ok_or("invalid migration name")?;
            sources.push((filename.into(), staged));
            format!("{module}.rustv_changes")
        };
        body.push_str(&format!("    push(files,Migration({version},\"{}\",\"{checksum}\",{callback}));\n", file.name));
    }
    let origin = plan.p_origin.map_or("none()".to_owned(), |n| format!("some({n})"));
    let target = stop.map_or("none()".to_owned(), |n| format!("some({n})"));
    sources.push(("catalog.rv".into(), format!(
        "{imports}\nfn migration_origin() -> option<int> {{ {origin} }}\n\
         fn migration_target() -> option<int> {{ {target} }}\n\n{body}    files\n}}\n"
    )));
    Ok(())
}

// Select imports from the installed target, without reading .env in the
// compiler. A SQLite-only kit can plan SQL for all the other targets.
fn adapters(offline: bool, sources: &mut Vec<(String, String)>) -> Result<()> {
    if offline {
        sources.push(("adapters.rv".into(),
            "fn run_installed(DbRun run) -> result<unit> { err(\"offline command has no database driver\") }\n".into()));
        return Ok(());
    }
    let target = Target::named("installed")?;
    let mut imports = String::from("use std db;\n");
    let mut route = String::from("fn run_installed(DbRun run) -> result<unit> {\n");
    if target.check("sdk", "sqlite").is_none() && target.check("sdk", "sqlite_store").is_none() {
        sources.push(("db_sqlite.rv".into(), include_str!("../tools/project/db_sqlite.rv").into()));
        route.push_str("    if run.dialect == db.Dialect::SQLite { return run_sqlite(run); }\n");
    }
    let mut network = false;
    for (driver, dialect) in [("postgres", "Postgres"), ("mysql", "MySql"), ("mssql", "SqlServer")] {
        if target.check("std", driver).is_some() { continue; }
        network = true;
        imports.push_str(&format!("use std {driver};\n"));
        let (local, client) = if driver == "mssql" {
            ("none()".to_owned(), "none()".to_owned())
        } else {
            (format!("some({driver}.connect)"), format!("some({driver}.connect_mtls)"))
        };
        route.push_str(&format!(
            "    if run.dialect == db.Dialect::{dialect} {{\n        return run_server(run,Driver({local},{driver}.connect_tls,{client},{driver}.execute,{driver}.execute_checked_transaction));\n    }}\n"
        ));
    }
    if network {
        sources.push(("db_server.rv".into(), include_str!("../tools/project/db_server.rv").into()));
    }
    route.push_str("    err(\"database adapter unavailable in this SDK. Check rustv capabilities or install the full SDK\")\n}\n");
    sources.push(("adapters.rv".into(), imports + &route));
    Ok(())
}

// Preserve the native project path. Forward only validated execution
// options. No credentials or connection strings belong on the command line.
pub(super) fn run(options: &[OsString]) -> Result<()> {
    let words = options.iter().map(|w| w.to_string_lossy().into_owned()).collect();
    let Some(plan) = scanner::rv_database_command(scanner::RvList::new(words), USAGE.into(), MAX_MIGRATIONS as u64)?
    else {
        return super::write_info(format_args!("{USAGE}\n\n{HELP}"));
    };
    let project = plan.p_project.map(|i| &options[i as usize]);
    let root = project_tools::resolve(false, project)?.ok_or("expected a RustV project")?;
    let action = plan.p_action.as_str();
    if action == "new" {
        // A native project path can be non-UTF-8. A field default must
        // never acquire replacement characters on its way to source.
        if options.iter().enumerate().any(|(i, word)| plan.p_project != Some(i as u64) && word.to_str().is_none()) {
            return Err("expected UTF-8 migration names and fields".into());
        }
        return create(&root, &plan.p_name, &plan.p_source);
    }
    let migrations = match directory(&root, false)? {
        Some(folder) => discover(&folder)?,
        None => Vec::new(),
    };

    let mut sources = vec![
        ("db_main.rv".into(), include_str!("../tools/project/db_main.rv").into()),
        ("db_history.rv".into(), include_str!("../tools/project/db_history.rv").into()),
    ];
    // Only offline plans can omit the other files from the inventory.
    // Live commands always compare the full history to the local catalog.
    let files = match plan.p_only {
        Some(version) => std::slice::from_ref(&migrations[migration_index(&migrations, version)?]),
        None => migrations.as_slice(),
    };
    let offline = matches!(action, "plan" | "check");
    catalog(files, &plan, offline, &mut sources)?;
    adapters(offline, &mut sources)?;
    let work = launch::Work::new(&env::temp_dir())?;
    let program = work.0.join(format!("migrate{}", env::consts::EXE_SUFFIX));
    if let Err(reason) = launch::build_tool(&work, &program, sources.iter().map(|(n, s)| (n.as_str(), s.as_str()))) {
        if plan.p_origin.is_none() && matches!(action, "migrate" | "rollback") {
            return Err(format!("{reason}\nIf an unrelated migration cannot compile, read rustv db version and use --from VERSION to select the required files."));
        }
        return Err(reason);
    }
    let status = Command::new(program)
        .current_dir(root)
        .arg(action)
        .arg(plan.p_steps.to_string())
        .arg(plan.p_mode)
        .arg(plan.p_adapter)
        .arg(plan.p_expected_plan)
        .status().map_err(|e| format!("cannot start migration runner: {e}"))?;
    if status.success() { Ok(()) } else { Err(format!("migration runner exited with {status}")) }
}
