#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the installed db command in temporary projects, without a server."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
import hashlib
import json
import os
from pathlib import Path
import re
import sqlite3
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[3]


def exercise(driver, project):
    project.mkdir()
    (project / "main.rv").write_text("fn main() {}\n", encoding="utf-8")
    # Do not connect to a developer's database or depend on its credentials.
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("DB_")}
    directory = project / "db/migrate"
    database = project / "db/development.sqlite3"
    settings = project / ".env"

    def invoke(*args):
        command = [driver, "db", *args, "--project", project]
        return subprocess.run(command, cwd=project.parent, env=env, text=True,
                              encoding="utf-8", capture_output=True, timeout=600)

    def db(*args, error=None):
        result = invoke(*args)
        output = result.stdout + result.stderr
        if error is None and result.returncode or error is not None and (
                not result.returncode or error not in output):
            raise AssertionError(f"rustv db {args} returned {result.returncode}\n{output}")
        return result.stdout.strip()

    def query(sql, file=database):
        with closing(sqlite3.connect(file.as_uri() + "?mode=ro", uri=True)) as connection:
            return connection.execute(sql).fetchall()

    def status(error=None):
        return json.loads(db("status", "--json", error=error))

    def review(*args):
        preview = db(*args, "--dry-run")
        return re.search(r"^-- plan-sha256 ([a-f0-9]{64})$", preview, re.MULTILINE)[1]

    db("new", "create_authors", "id:string", error="automatic column")
    if os.name == "posix":
        db("new", "create_authors", b"name:string:default=\xff", error="expected UTF-8")
    assert not directory.exists()
    root_rules = project / ".gitignore"
    root_rules.write_bytes(b"/output/\n")
    db("new", "create_authors", "email:string:unique", "active:boolean:default=true")
    rules = project / "db/.gitignore"
    assert rules.read_bytes() == b"/.rustv-new.lock\n/development.sqlite3\n/development.sqlite3-*\n"
    local_rules = rules.read_bytes() + b"/archive.sqlite3\n"
    rules.write_bytes(local_rules)
    db("new", "create_books", "author_id:references:authors:index", 'title:string:default=O\'Brien "π"',
       "price:decimal:10:2:default=2.50", "label:varchar:2:default=😀", "subtitle:string:default=",
       "minimum:bigint:default=-9223372036854775808", "maximum:bigint:default=9223372036854775807")
    db("new", "add_notes_to_books", "notes:string:nullable", "code:integer:default=-1:index")
    # Deliberately conflict with lexical order and use a version beyond the
    # range of exact integers in clients that decode JSON as a double.
    first, second, last = sorted(directory.glob("*.rv"))
    first = first.rename(directory / "2_create_authors.rv")
    second = second.rename(directory / "010_create_books.rv")
    last = last.rename(directory / "9007199254740993_add_notes_to_books.rv")
    top = "9007199254740993"
    original = first.read_bytes()
    duplicate = directory / "10_other.rv"
    duplicate.write_bytes(original)
    db("status", error="duplicate migration version")
    duplicate.unlink()
    invalid = directory / "0_invalid.rv"
    invalid.touch()
    db("status", error="expected a positive VERSION_name.rv")
    invalid.unlink()
    too_large = directory / "3_oversized.rv"
    too_large.write_bytes(b" " * (256 * 1024 + 1))
    db("check", error="256 KiB per file")
    too_large.unlink()
    # Catch the aggregate limit before decoding a single damaged body.
    # A smaller offline selection can still be reviewed independently.
    padding = [directory / f"{n}_padding.rv" for n in range(100, 164)]
    for chunk in padding:
        with chunk.open("wb") as handle:
            handle.write(b"\xff")
            handle.truncate(256 * 1024)
    db("check", error="16 MiB total")
    # The exact limit passes preflight, but leaves no room for a new file.
    existing_size = sum(path.stat().st_size for path in (first, second, last))
    with padding[-1].open("r+b") as handle:
        handle.truncate(256 * 1024 - existing_size)
    db("check", error="expected UTF-8 migration source")
    db("new", "create_more", error="16 MiB total")
    assert len(list(directory.glob("*.rv"))) == len(padding) + 3
    assert "Checked 1 migration" in db("check", "--to", "2")
    for chunk in padding:
        chunk.unlink()
    if os.name == "posix":
        link = directory / "3_link.rv"
        link.symlink_to(first.name)
        db("migrate", error="expected a regular migration file")
        link.unlink()
        lock = project / "db/.rustv-new.lock"
        lock.unlink()
        lock.symlink_to(first)
        db("new", "create_shadow", error="expected a regular lock file")
        lock.unlink()
    db("migrate", "--to", "11", error="no migration with version")
    settings.write_text("invalid dotenv line\n", encoding="utf-8")
    assert "Checked 3 migrations" in db("check", "--require-reversible")
    undo = db("plan", "--adapter", "mssql", "--reverse", "--to", "10")
    assert undo.index("DROP INDEX") < undo.index("DROP TABLE [books]") < undo.index("DROP TABLE [authors]")
    assert "AUTO_INCREMENT" in db("plan", "--adapter", "mariadb", "--only", "10")
    assert "GENERATED BY DEFAULT" in db("plan", "--adapter", "postgres", "--only", "2")
    settings.write_text("DB_ADAPTER=sqlite\n", encoding="utf-8")
    empty = status()
    assert (empty["consistent"], empty["current_version"], empty["pending"]) == (True, "0", 3)
    assert [row["version"] for row in empty["migrations"]] == ["2", "10", top]
    # A typo in a later file must not publish even the first migration.
    broken = directory / "9007199254740994_pending.rv"
    broken.write_text('use std db;\nfn change() -> list<db.Change> { [db.index("books", ["typo"])] }\n',
                      encoding="utf-8")
    db("migrate", error="unknown index column typo")
    broken.unlink()
    digest = review("migrate", "--to", "10", "--from", "0")
    db("migrate", "--expect-plan", digest, error="migration plan changed")
    db("migrate", "--from", "2", error="expected current migration version")
    assert not database.exists()
    # Two writers may review the same empty database. Only one can
    # publish it, even if they both read the original state.
    apply = ("migrate", "--to", "10", "--from", "0", "--expect-plan", digest)
    with ThreadPoolExecutor(max_workers=2) as pool:
        attempts = list(pool.map(lambda _: invoke(*apply), range(2)))
    assert sorted(result.returncode for result in attempts) == [0, 1], attempts
    assert query("PRAGMA user_version") == [(2,)]
    assert query("SELECT version_id FROM rustv_schema_migrations ORDER BY version_id") == [(2,), (10,)]
    assert query("SELECT source_hash FROM rustv_schema_migrations WHERE version_id=2") == [
        (hashlib.sha256(original).hexdigest(),)]
    # Check the persisted inverse format independently of the worker. A
    # change to these names or separators affects previously applied files.
    inverses = [b'DROP INDEX "uidx_authors_email"\0DROP TABLE "authors"',
                b'DROP INDEX "idx_books__author_id"\0DROP TABLE "books"']
    assert query("SELECT rollback_hash FROM rustv_schema_migrations ORDER BY version_id") == [
        (hashlib.sha256(sql).hexdigest(),) for sql in inverses]
    hidden = directory.rename(directory.with_name("unavailable"))
    missing = status(error="restore migration 2")
    assert [(row["version"], row["name"], row["state"]) for row in missing["migrations"]] == [
        ("2", None, "missing"), ("10", None, "missing")]
    hidden.rename(directory)
    # Existing data must survive additions, their inverses and failed files.
    with closing(sqlite3.connect(database)) as connection:
        connection.execute("INSERT INTO authors(email) VALUES('test')")
        connection.execute("INSERT INTO books(author_id) VALUES(1)")
        connection.commit()
    assert query("SELECT title, price, label, subtitle, minimum, maximum FROM books") == [
        ('O\'Brien "π"', 2.5, "😀", "", -(2**63), 2**63 - 1)]
    first.write_bytes(original.replace(b"\n", b"\r\n"))
    db("migrate", "--from", "10")
    assert query("SELECT code, notes FROM books") == [(-1, None)]
    assert db("version") == top
    assert "No pending migrations" in db("migrate")
    assert query("PRAGMA user_version") == [(3,)]
    first.write_bytes(b"\xff")
    changed = status(error="applied migration changed")
    assert (changed["consistent"], changed["current_version"], changed["pending"]) == (False, None, None)
    assert changed["migrations"][0]["state"] == "changed"
    first.write_bytes(original)
    # History-only commands and targeted rollbacks must skip a broken pending file.
    broken.write_text("invalid rustv source", encoding="utf-8")
    assert status()["pending"] == 1
    undo = review("rollback", "--from", top, "--to", "10")
    assert undo != digest
    db("rollback", "--from", top, "--to", "10", "--expect-plan", undo)
    assert query("PRAGMA user_version") == [(4,)]
    assert "code" not in [row[1] for row in query("PRAGMA table_info(books)")]
    assert query("SELECT author_id FROM books") == [(1,)]
    broken.unlink()
    # This conflict is invisible in the selected range. The first DDL
    # statement must be rolled back when SQLite rejects the second one.
    last.write_text('use std db;\nfn change() -> list<db.Change> {\n'
                    '    db.add_columns("books", [db.nullable(db.string("tmp")), '
                    'db.nullable(db.string("title"))])\n}\n', encoding="utf-8")
    db("migrate", "--from", "10", error="statement 2")
    assert "tmp" not in [row[1] for row in query("PRAGMA table_info(books)")]
    assert query("PRAGMA user_version") == [(4,)]
    assert db("version") == "10"
    db("rollback", "--to", "0")
    assert query("SELECT count(*) FROM rustv_schema_migrations") == [(0,)]
    assert query("PRAGMA user_version") == [(6,)]
    assert query("SELECT name FROM sqlite_master WHERE name IN ('books','authors')") == []
    # An existing application's generation is independent of migration
    # versions. The runner must verify ownership before creating a ledger.
    existing = project / "archive.sqlite3"
    with closing(sqlite3.connect(existing)) as connection:
        connection.executescript("PRAGMA application_id=31415; PRAGMA user_version=42;"
                                 "CREATE TABLE original(note TEXT); INSERT INTO original VALUES('saved');")
    archive = "DB_ADAPTER=sqlite\nDB_NAME=archive.sqlite3\n"
    settings.write_text(archive, encoding="utf-8")
    db("migrate", "--to", "2", error="unexpected SQLite application ID")
    assert query("SELECT name FROM sqlite_master", existing) == [("original",)]
    settings.write_text(archive + "DB_APPLICATION_ID=31415\n", encoding="utf-8")
    db("migrate", "--to", "2")
    assert query("PRAGMA user_version", existing) == [(43,)]
    assert query("SELECT version_id FROM rustv_schema_migrations", existing) == [(2,)]
    db("rollback")
    assert query("PRAGMA application_id", existing) == [(31415,)]
    assert query("PRAGMA user_version", existing) == [(44,)]
    assert query("SELECT note FROM original", existing) == [("saved",)]
    assert query("SELECT count(*) FROM rustv_schema_migrations", existing) == [(0,)]
    # Concurrent scaffolders must allocate distinct versions even when the
    # last checked-in version is ahead of the local wall clock.
    with ThreadPoolExecutor(max_workers=3) as pool:
        list(pool.map(lambda i: db("new", f"create_items{i}"), range(3)))
    versions = [int(path.stem.split("_", 1)[0]) for path in directory.glob("*.rv")]
    assert sorted(versions) == [2, 10, *range(int(top), int(top) + 4)]
    ceiling = directory / "9223372036854775807_limit.rv"
    ceiling.write_bytes(original)
    db("new", "create_overflow", error="migration version overflow")
    assert not list(directory.glob("*_create_overflow.rv"))
    assert first.read_bytes() == original and second.is_file()
    assert rules.read_bytes() == local_rules and root_rules.read_bytes() == b"/output/\n"


if __name__ == "__main__":
    compiler = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "build/rustv2").resolve()
    with tempfile.TemporaryDirectory(dir=ROOT / "build", prefix=".migrations-") as root:
        exercise(compiler, Path(root) / "library project")
    print("Database migration CLI and SQLite history checks passed")
