# SPDX-License-Identifier: GPL-3.0-only
"""Verify committed changes and rollback with an independent SQLite reader."""

from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from itertools import count
import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile


def change(sql, *parameters, rows=1):
    return dict(statement=sql, parameters=parameters, expected=rows)


SCHEMA = [
    "CREATE TABLE samples (id INTEGER PRIMARY KEY AUTOINCREMENT, label TEXT UNIQUE, "
    "value INTEGER CHECK(value >= 0), scale REAL, notes TEXT)",
    "CREATE INDEX sample_value ON samples(value,id)",
    "CREATE TABLE detail(sample INTEGER REFERENCES samples(id) ON DELETE CASCADE)",
]
ADD = "INSERT INTO samples(label,value,scale,notes) VALUES(?1,?2,?3,?4)"
INCREMENT = change("UPDATE samples SET value=value+1 WHERE id=1")


def backups(driver, root):
    binary = root / ("backup.exe" if os.name == "nt" else "backup")
    source = Path(__file__).resolve().parents[1] / "programs/packages/sqlite_backup.rv"
    subprocess.run([driver, "build", "--sdk-only", source, "-o", binary], check=True, timeout=180)
    database, target = root / "live.sqlite", root / "private backup.sqlite"

    def run(size, *, original=database, path=target, reject=False):
        before = set(root.iterdir())
        result = subprocess.run([binary, original, path, str(size)], cwd=root, capture_output=True,
                                text=True, timeout=20)
        if reject:
            assert result.returncode == 1 and result.stderr and not result.stdout, result
            assert set(root.iterdir()) == before, result
            return
        assert result.returncode == 0 and result.stdout.strip() == str(path.stat().st_size), result
        assert set(root.iterdir()) == before | {path}
        return int(result.stdout)

    run(1024, reject=True)
    run(1024, original=root, reject=True)
    for filename, data in (("empty", b""), ("invalid", b"invalid SQLite database" * 20)):
        file = root / filename
        file.write_bytes(data)
        run(1 << 20, original=file, reject=True)
    with closing(sqlite3.connect(database)) as db:
        db.execute("PRAGMA page_size=1024")
        assert db.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
        db.execute("PRAGMA wal_autocheckpoint=0")
        db.execute("PRAGMA application_id=42")
        db.execute("PRAGMA user_version=-2")
        db.execute("CREATE TABLE messages(id INTEGER PRIMARY KEY, payload BLOB)")
        rows = [(i, bytes([i % 256]) * 700) for i in range(400)]
        db.executemany("INSERT INTO messages VALUES(?,?)", rows)
        db.commit()
        pages = db.execute("PRAGMA page_count").fetchone()[0]
        size = pages * 1024
        assert pages > 256 and database.stat().st_size < size
        db.execute("BEGIN IMMEDIATE")
        db.execute("DELETE FROM messages")
        run(0, reject=True)
        run(size - 1, reject=True)
        run(size, path=database, reject=True)
        for suffix in ("-journal", "-wal", "-shm"):
            sidecar = Path(str(target) + suffix)
            sidecar.write_bytes(b"keep")
            run(size, reject=True)
            assert sidecar.read_bytes() == b"keep" and not target.exists()
            sidecar.unlink()
        if os.name == "posix":
            link = root / "link.sqlite"
            link.symlink_to(database)
            run(size, original=link, reject=True)
            run(size, path=link, reject=True)
            assert link.is_symlink()
        assert run(size) == size
        db.commit()
        run(size, reject=True)
        assert db.execute("SELECT count(*) FROM messages").fetchone() == (0,)
        with closing(sqlite3.connect(target)) as copy:
            assert copy.execute("PRAGMA integrity_check").fetchone() == ("ok",)
            assert copy.execute("PRAGMA application_id").fetchone() == (42,)
            assert copy.execute("PRAGMA user_version").fetchone() == (-2,)
            assert copy.execute("PRAGMA page_size").fetchone() == (1024,)
            assert copy.execute("SELECT * FROM messages ORDER BY id").fetchall() == rows
    for width in (512, 4096, 65536):
        file = root / f"page-{width}.sqlite"
        with closing(sqlite3.connect(file)) as db:
            db.execute(f"PRAGMA page_size={width}")
            db.execute("CREATE TABLE entries(item TEXT)")
            db.execute("INSERT INTO entries VALUES('committed')")
            db.commit()
        destination = file.with_suffix(".bak")
        assert run(file.stat().st_size, original=file, path=destination) == file.stat().st_size
        with closing(sqlite3.connect(destination)) as checked:
            assert checked.execute("SELECT * FROM entries").fetchone() == ("committed",)


def exercise(driver, root):
    binary = root / ("store.exe" if os.name == "nt" else "store")
    source = (Path(__file__).resolve().parents[1] / "programs/packages/sqlite_store.rv")
    subprocess.run([driver, "build", "--sdk-only", source, "-o", binary], check=True, timeout=180)
    database = root / "a store.sqlite"
    request = count()

    def run(*operations, schema=None, path=database, app=42, version=7, reject=False):
        config = root / f"request-{next(request)}.json"
        config.write_text(json.dumps(dict(app=app, version=version, schema=schema,
                                          operations=operations)), encoding="utf-8")
        result = subprocess.run([binary, path, config], capture_output=True, cwd=root, text=True, timeout=20)
        if reject:
            assert result.returncode == 1 and result.stderr and not result.stdout, result
            return result.stderr
        assert result.returncode == 0, result.stderr
        return json.loads(result.stdout)

    def rows():
        with closing(sqlite3.connect(database)) as db:
            return db.execute("SELECT * FROM samples ORDER BY id").fetchall()

    # Repeat across the cache capacity, including transient bindings
    # and a late failure. Only the successful batch may leave rows.
    repeated = root / "many.sqlite"
    run(path=repeated, schema=["CREATE TABLE batch(i INTEGER PRIMARY KEY, value TEXT UNIQUE)"])
    actions = [change(f"INSERT INTO batch VALUES(?1,?2) /* {i % 3} */", i, f"value {i} 雪")
               for i in range(512)]
    run(*actions[:-1], actions[0], path=repeated, reject=True)
    run(*actions[:-1], change(actions[-1]["statement"], 511), path=repeated, reject=True)
    report = run(*actions, path=repeated)
    assert report["changes"] == [1] * 512 and report["total"] == 512
    with closing(sqlite3.connect(repeated)) as db:
        assert db.execute("SELECT i,value FROM batch ORDER BY i").fetchall() == [
            (i, f"value {i} 雪") for i in range(512)]

    seed = change(ADD, "O'Brien 雪", True, -0.25, None)
    other = change(ADD, "second", 2, 0.125, "text")
    run(seed, reject=True)
    assert not database.exists()
    for invalid in ([], [""], ["CREATE TABLE a(n); CREATE TABLE b(n)"],
                    ["PRAGMA user_version=42"], ["BEGIN"], ["SELECT 1"],
                    [*SCHEMA, "INSERT INTO samples(value) VALUES(0)"]):
        run(schema=invalid, reject=True)
        assert not database.exists()
    run(seed, seed, schema=SCHEMA, reject=True)
    assert not database.exists()
    for suffix in ("-wal", "-journal", "-shm"):
        sibling = Path(str(database) + suffix)
        sibling.write_bytes(b"keep")
        run(schema=SCHEMA, reject=True)
        assert not database.exists() and sibling.read_bytes() == b"keep"
        sibling.unlink()
    assert run(seed, other, schema=SCHEMA) == {"changes": [1, 1], "ids": [1, 2], "total": 2}
    original = [(1, "O'Brien 雪", 1, -0.25, None), (2, "second", 2, 0.125, "text")]
    assert rows() == original
    if os.name == "posix":
        assert database.stat().st_mode & 0o077 == 0
        link = root / "alias"
        link.symlink_to(database)
        run(INCREMENT, path=link, reject=True)
        run(seed, path=link, schema=SCHEMA, reject=True)
        assert link.is_symlink()
    untouched = database.read_bytes()
    run(seed, schema=SCHEMA, reject=True)
    run(INCREMENT, path=root, reject=True)
    for app, version in ((0, 7), (2**32, 7), (42, 2**32), (43, 7), (42, 8)):
        run(INCREMENT, app=app, version=version, reject=True)
    assert database.read_bytes() == untouched
    with closing(sqlite3.connect(database)) as db:
        assert db.execute("PRAGMA application_id").fetchone() == (42,)
        assert db.execute("PRAGMA user_version").fetchone() == (7,)
    # Each error follows a successful update. No partial change can escape.
    for bad in ("", "UPDATE samples SET value=-1", "DROP TABLE detail", "COMMIT", "END",
                "ROLLBACK", "SAVEPOINT external", "ATTACH 'other.db' AS other",
                "PRAGMA user_version=1", "CREATE TABLE t(x)", "SELECT 1", "VACUUM",
                "UPDATE samples SET value=2 RETURNING id", "DELETE FROM samples; COMMIT",
                "INSERT INTO detail VALUES(404)", "UPDATE samples SET value=?1 WHERE id=2"):
        run(INCREMENT, change(bad), reject=True)
        assert rows() == original, bad
    assert not (root / "other.db").exists()
    for bad in ([], {"x": 2}, 2**63):
        run(INCREMENT, change("UPDATE samples SET value=?1 WHERE id=2", bad), reject=True)
    run(INCREMENT, seed, reject=True)
    run(INCREMENT, change("UPDATE samples SET value=1"), reject=True)
    run(INCREMENT, change("UPDATE samples SET value=1 WHERE id=404"), reject=True)
    run(reject=True)
    # Exercise the last legal sizes against SQLite itself. Parameter ?128
    # allocates every preceding slot and the false predicate preserves rows.
    idle = change("UPDATE samples SET value=?128 WHERE 0", *([0] * 128), rows=0)
    harmless = change("UPDATE samples SET value=0 WHERE 0; -- no second write", rows=0)
    assert run(harmless)["changes"] == [0]
    run(INCREMENT, change("DELETE FROM samples; SELECT ("), reject=True)
    assert rows() == original
    assert run(idle)["changes"] == [0]
    empty_change = change("UPDATE samples SET value=0 WHERE 0", rows=0)
    assert run(*([empty_change] * 512))["changes"] == [0] * 512
    message = run(INCREMENT, change("DELETE FROM samples WHERE 0"), reject=True)
    assert "SQLite change 2 affected 0 rows, expected 1" in message
    assert rows() == original
    run(*([INCREMENT] * 513), reject=True)
    run(change("UPDATE samples SET label=?1 WHERE id=1", "x" * (16 * 1024 * 1024)), reject=True)
    run(INCREMENT, change("UPDATE samples SET value=?1 WHERE id=1", *([0] * 129)), reject=True)
    assert rows() == original
    with closing(sqlite3.connect(database)) as db:
        db.execute("BEGIN IMMEDIATE")
        run(INCREMENT, reject=True)
        db.rollback()
        db.execute("CREATE TRIGGER copy AFTER UPDATE ON samples BEGIN DELETE FROM detail; END")
        run(INCREMENT, reject=True)
        db.execute("DROP TRIGGER copy")
    assert rows() == original
    assert run(change("DELETE FROM samples WHERE id=7", rows=0))["changes"] == [0]
    run(change("INSERT INTO detail VALUES(?)", 2))
    assert run(change("DELETE FROM samples WHERE id=2"))["total"] == 2
    with ThreadPoolExecutor(max_workers=2) as pool:
        one, two = [pool.submit(run, INCREMENT) for _ in range(2)]
        assert one.result()["total"] == two.result()["total"] == 1
    assert rows() == [(1, "O'Brien 雪", 3, -0.25, None)]
    high = root / "header"
    run(schema=SCHEMA, app=2**32-1, version=2**31, path=high)
    run(seed, app=2**32-1, version=2**31, path=high)
    with closing(sqlite3.connect(high)) as db:
        assert db.execute("PRAGMA application_id").fetchone() == (-1,)
        assert db.execute("PRAGMA user_version").fetchone() == (-(2**31),)
    signed = root / "signed"
    assert run(schema=SCHEMA, path=signed) == {"changes": [], "ids": [], "total": 0}
    negative = change("INSERT INTO samples(id,label) VALUES(?,?)", -(2**63), "low")
    assert run(negative, idle, path=signed) == {
        "changes": [1, 0], "ids": [-(2**63), -(2**63)], "total": 1,
    }
    with closing(sqlite3.connect(signed)) as db:
        assert db.execute("SELECT id FROM samples").fetchall() == [(-(2**63),)]
    empty = root / "keep empty"
    empty.touch()
    run(schema=SCHEMA, path=empty, reject=True)
    run(INCREMENT, path=empty, reject=True)
    assert empty.read_bytes() == b""

    example = Path(__file__).resolve().parents[2] / "docs/api/sqlite_store.md"
    source = root / "guide.rv"
    source.write_text(example.read_text(encoding="utf-8").split("```rustv\n", 1)[1].split("```", 1)[0],
                      encoding="utf-8")
    counter = root / "counter.sqlite"
    subprocess.run([driver, "build", "--sdk-only", source, "-o", binary], check=True, timeout=180)
    assert subprocess.check_output([binary, counter], text=True, timeout=20) == "1\n"
    with closing(sqlite3.connect(counter)) as db:
        assert db.execute("SELECT label,n FROM counts").fetchall() == [("visits", 1)]


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: python3 tests/library/sqlite_store.py DRIVER [DRIVER ...]")
    for compiler in sys.argv[1:]:
        with tempfile.TemporaryDirectory(prefix="sqlite store ") as directory:
            exercise(Path(compiler).resolve(), Path(directory))
            backups(Path(compiler).resolve(), Path(directory))
        print(f"{compiler} passed transaction and backup tests")
