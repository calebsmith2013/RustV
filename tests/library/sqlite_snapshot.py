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
    source = (Path(__file__).resolve().parents[1] / "programs/packages/sqlite_snapshot.rv")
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
    assert query('SELECT 1 AS x, 2 AS X, 3 AS "雪"; -- no second query') == [
        {"x": 1, "X": 2, "雪": 3}
    ]
    query('SELECT 1 AS "雪", 2 AS "雪" WHERE 0', reject=True)
    query("SELECT 1; SELECT (", reject=True)
    query("SELECT 1", rows=0, size=2, reject=True)
    assert query("SELECT ?1 AS n,?2 AS f,?3 AS b,?4 AS r", [None, False, True, -0.5]) == [
        {"n": None, "f": 0, "b": 1, "r": -0.5}
    ]
    expected = [{"n": -3}, {"n": 12}]
    count = len(json.dumps(expected, separators=(",", ":")).encode())
    numbers = "SELECT value AS n FROM samples ORDER BY value"
    assert query(numbers, rows=2, size=count) == expected
    query(numbers, rows=1, reject=True)
    query(numbers, size=count - 1, reject=True)
    # Count UTF-8 bytes, object punctuation, escapes and the separator
    # between rows exactly as they appear in the compact JSON result.
    key = 'q"雪'
    text = '"\\\n\r\t\0🍵\x1f'
    query_rows = 'SELECT ?1 AS "q""雪",?2 AS n,?3 AS real UNION ALL SELECT NULL,0,-0.5'
    params = [text, -(2**63), 1e20]
    escaped_rows = [{key: text, "n": params[1], "real": params[2]}, {key: None, "n": 0, "real": -0.5}]
    total = len(json.dumps(escaped_rows, ensure_ascii=False, separators=(",", ":")).encode())
    assert query(query_rows, params, size=total) == escaped_rows
    query(query_rows, params, size=total - 1, reject=True)
    # The raw string fits at both limits. Its escaped form fits exactly
    # at the higher limit, including a zero byte and every control escape.
    controls = "".join(map(chr, range(32))) + '"\\雪'
    bounded = {"\\\n\"": controls * 13}
    width = len(json.dumps([bounded], ensure_ascii=False, separators=(",", ":")).encode())
    selection = 'SELECT ?1 AS "\\\n"""'
    assert query(selection, [controls * 13], size=width) == [bounded]
    query(selection, [controls * 13], size=width - 1, reject=True)
    # Reuse quoted keys across rows. Empty results pay only for brackets,
    # even when a single key would be longer than the entire allowance.
    assert query(query_rows.split(" UNION")[0] + " WHERE 0", params, size=2) == []
    text_row = {"z": "雪" * 17, "a": "\t" * 31, "🍵": 'a"b' * 23}
    fields = [f'?{i+1} AS "{key}"' for i, key in enumerate(text_row)]
    multiple = "SELECT " + ",".join(fields)
    limit = len(json.dumps([text_row], ensure_ascii=False, separators=(",", ":")).encode())
    values = list(text_row.values())
    assert query(multiple, values, size=limit) == [text_row]
    query(multiple, values, size=limit-1, reject=True)
    values = [-(2**63), 2**63-1, "é🌲", False, True, None, 0.125]
    columns = [f"?{i+1} AS x{i}" for i in range(len(values))]
    row = {f"x{i}": int(v) if isinstance(v, bool) else v for i, v in enumerate(values)}
    assert query("SELECT " + ",".join(columns), values) == [row]
    query("SELECT 1e999 AS x", reject=True)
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
        sys.exit("usage: python3 tests/library/sqlite_snapshot.py DRIVER [DRIVER ...]")
    for compiler in sys.argv[1:]:
        with tempfile.TemporaryDirectory(prefix="sqlite snapshot ") as temp:
            exercise(Path(compiler).resolve(), Path(temp))
        print(f"{compiler} passed")
