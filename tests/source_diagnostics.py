# SPDX-License-Identifier: GPL-3.0-only
"""Validate structured source diagnostics without any native backend."""
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import STAGES


def run(*args, ok=False, fast=True):
    command = [driver, "check", "--json", *(["--fast"] if fast else []), *args]
    result = subprocess.run(command, cwd=work, env=env, capture_output=True, encoding="utf-8", timeout=30)
    assert result.returncode == (0 if ok else 1) and not result.stderr, (command, result)
    parsed = json.loads(result.stdout)
    assert parsed["format"] == "rustv-check-v1" and parsed["ok"] is ok, parsed
    rows = parsed["diagnostics"]
    assert all(r["severity"] == "error" for r in rows) and bool(rows) != ok, rows
    return rows


def token(row):
    location = row["location"]
    source = (work / location["path"]).read_bytes()
    prefix = source[:location["start"]].decode()
    assert location["line"] == prefix.count("\n") + 1, row
    assert location["column"] == len(prefix.rsplit("\n", 1)[-1]) + 1, row
    return source[location["start"]:location["end"]].decode()


with TemporaryDirectory(prefix="RustV source diagnostics ") as tmp:
    work = Path(tmp)
    env = dict(os.environ, PATH="", RUSTV_RAW_ERRORS="1", TMPDIR=str(work / "no-tmp"))
    main = work / ('a "quote": 3:5: 🌼.rv' if os.name != "nt" else 'a 3 5 🌼.rv')
    lib = work / "other file.rv"
    lib.write_text("fn choose(int a, int b) -> int { a + b }\n")
    first = None
    for driver in STAGES:
        main.write_bytes(('fn main() {\r\n    print("🧩"); let x = choose("tea\\"cup", false);\r\n'
                          '    let price: int = 1.25e+3;\r\n    let label: text = 32;\r\n}\r\n').encode())
        rows = run(lib, main)
        assert [token(row) for row in rows] == ['"tea\\"cup"', 'false', '1.25e+3', '32'], rows
        assert all(row["code"] == "E0308" for row in rows)
        assert "int_text" in rows[-1]["help"][0] and not rows[-1]["related"]
        for row in rows[:2]:
            note, = row["related"]
            assert note["location"]["path"] == str(lib) and token(note) == "fn", note
            assert "defined" in note["message"]
        if first is None:
            first = rows
        assert rows == first
        main.write_text("fn main() { chose(1, 2); }")
        unknown, = run(main, lib)
        assert token(unknown) == "chose" and "choose" in unknown["help"][0]
        main.write_text("fn main() { print(")
        eof, = run(main)
        assert eof["location"]["start"] == len(main.read_bytes()), eof
        main.write_text('fn main() { print("unfinished')
        lexical, = run(main)
        assert "unterminated" in lexical["message"] and lexical["location"], lexical
        main.write_text("fn main() { let done = choose(1, 2); }")
        assert run(main, lib, ok=True) == []
        entry, = run(lib)
        assert entry["location"] is None and "expected fn main" in entry["message"]
        run("--lib", lib, ok=True)
        invalid, = run(main, fast=False)
        assert "--fast --json" in invalid["message"]
        run("--fast", main)
        missing, = run("missing.rv")
        assert "missing.rv" in missing["message"]
        main.write_text("fn main() {\n" + "".join(f"let n{i}: text = {i};\n" for i in range(70)) + "}\n")
        assert len(run(main)) == 64
        assert not (work / "no-tmp").exists()

    for name in ("left", "right"):
        member = work / name
        member.mkdir()
        (member / "RustV.toml").write_text(f'[package]\nname="{name}"\n')
        (member / "lib.rv").write_text("fn broken() -> int { false }\n")
    (work / "RustV.toml").write_text('[workspace]\nmembers=["right","left"]\n')
    rows = run("--workspace")
    assert [r["package"] for r in rows] == ["right", "left"], rows
    assert all(token(r) == "false" for r in rows)
    assert run("--workspace", "--package", "left") == [rows[1]]
    (work / "left/lib.rv").write_text("fn working() -> int { 4 }\n")
    run("--workspace", "--package", "left", ok=True)
print("Structured diagnostics passed source ranges, Unicode, related declarations and package selection")
