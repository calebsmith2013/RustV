# SPDX-License-Identifier: GPL-3.0-only
"""Test the SDK package with a native driver and an independent SQLite writer."""

import json
import os
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile


def exercise(driver, directory):
    program = directory / ("snapshot.exe" if os.name == "nt" else "snapshot")
    source = Path(__file__).resolve().with_suffix(".rv")
    subprocess.run([driver, "build", source, "-o", program], check=True, timeout=120)
    database = directory / "sample data.sqlite"
    writer = sqlite3.connect(database)
    try:
        writer.executescript("""
            PRAGMA application_id=42;
            PRAGMA user_version=7;
            CREATE TABLE samples(label TEXT, value INTEGER);
            INSERT INTO samples VALUES('O''Brien', 12),('second', -3);
        """)
    finally:
        writer.close()
    original = database.read_bytes()

    def query(sql, values=(), *, path=database, rows=4, size=512, reject=False):
        result = subprocess.run(
            [program, path, sql, json.dumps(values), str(rows), str(size)],
            cwd=directory, capture_output=True, text=True, timeout=15,
        )
        if reject:
            assert result.returncode == 1 and result.stderr and not result.stdout, (sql, result)
        else:
            assert result.returncode == 0, (sql, result.stderr)
            return json.loads(result.stdout)

    sql = "SELECT label,value FROM samples WHERE label=?1"
    assert query(sql, ["O'Brien"]) == [{"label": "O'Brien", "value": 12}]
    assert query(sql, ["absent"], rows=0, size=2) == []
    assert query("SELECT ?1 AS n,?2 AS f,?3 AS b,?4 AS r", [None, False, True, -0.5]) == [
        {"n": None, "f": 0, "b": 1, "r": -0.5}
    ]
    expected = [{"n": -3}, {"n": 12}]
    count = len(json.dumps(expected, separators=(",", ":")).encode())
    numbers = "SELECT value AS n FROM samples ORDER BY value"
    assert query(numbers, rows=2, size=count) == expected
    query(numbers, rows=1, reject=True)
    query(numbers, size=count - 1, reject=True)
    query("SELECT 1 WHERE 0", size=1, reject=True)
    for invalid in ([], [{}], [[0]], [2**63]):
        query(sql, invalid, reject=True)
    for statement in ("", "SELECT 1; SELECT 2", "SELECT 1 AS a, 2 AS a",
                      "SELECT x'ff' AS binary", "DELETE FROM samples",
                      "PRAGMA user_version=8", "ATTACH 'other.db' AS other"):
        query(statement, reject=True)
    missing = directory / "missing"
    query("SELECT 1", path=missing, reject=True)
    assert not missing.exists() and not (directory / "other.db").exists()
    query("SELECT 1", path=directory, reject=True)
    if os.name == "posix":
        alias = directory / "alias"
        alias.symlink_to(database)
        query("SELECT 1", path=alias, reject=True)
        parent = directory / "via parent"
        parent.symlink_to(directory, target_is_directory=True)
        assert query(numbers, path=parent / database.name) == expected
    assert database.read_bytes() == original

    writer = sqlite3.connect(database)
    try:
        assert writer.execute("PRAGMA journal_mode=WAL").fetchone()[0] == "wal"
        writer.execute("BEGIN IMMEDIATE")
        writer.execute("UPDATE samples SET value=0")
        assert query(numbers) == expected
    finally:
        writer.rollback()
        writer.close()


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: python3 tests/sqlite_snapshot.py DRIVER [DRIVER ...]")
    for compiler in sys.argv[1:]:
        with tempfile.TemporaryDirectory(prefix="sqlite snapshot ") as temp:
            exercise(Path(compiler).resolve(), Path(temp))
        print(f"{compiler} passed")
