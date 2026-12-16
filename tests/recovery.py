# SPDX-License-Identifier: GPL-3.0-only
"""Check bounded syntax recovery, original locations and verified edits."""
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import STAGES


def run(stage, *args, code=1):
    done = subprocess.run([stage, *args], cwd=root, text=True, encoding="utf-8",
                          capture_output=True, env=None if args[0] == "fix" else dict(os.environ, PATH=""), timeout=90)
    assert done.returncode == code and "panicked" not in done.stderr, (args, done)
    return done


def issues(*files):
    expected = None
    for stage in STAGES:
        raw = run(stage, "check", "--fast", "--json", *files)
        rows = json.loads(raw.stdout)["diagnostics"]
        assert rows and (expected is None or rows == expected), (stage, expected, rows)
        expected = rows
        for row in rows:
            site = row["location"]
            text = Path(site["path"]).read_bytes()
            prefix = text[:site["start"]].decode()
            assert site["line"] == prefix.count("\n") + 1, row
            assert site["column"] == len(prefix.rsplit("\n", 1)[-1]) + 1, row
            assert site["start"] < site["end"] <= len(text), row
    return expected


with TemporaryDirectory(prefix="RustV recovery ") as tmp:
    root = Path(tmp).resolve()
    a, b = root / "a.rv", root / "b.rv"
    a.write_bytes(('fn bad() { print("🪴"); let x = ; let y = ; let z: int = false; }\r\n'
                   'fn later() { let mut a = 3; a += ; let k = 3; k = 4; }\r\n').encode())
    b.write_text("fn main() { let x = 5 let a = true; print(int_text(x)); }", encoding="utf-8")
    rows = issues(a, b)
    assert len(rows) == 6, rows
    assert all("provide a value" in row["help"][0] for row in rows[:2]), rows
    assert "let mut k" in rows[3]["help"][0], rows
    assert rows[4]["help"] == ["insert `;` before `let`"], rows
    assert rows[5]["code"] == "E0308", rows
    for driver in STAGES:
        human = run(driver, "check", "--fast", a, b).stderr
        assert all(row["message"] in human for row in rows), human
        target = root / "broken"
        build = run(driver, "build", a, b, "-o", target)
        assert "let mut k" in build.stderr and not target.exists(), build
    a.write_text("fn bad() { let n = ; print(n); }\n"
                 "fn main() { let mut nums = [1]; nums[0] = ; }")
    rows = issues(a)
    assert len(rows) == 2 and all("expected an expression" in r["message"] for r in rows), rows
    a.write_text("fn main() { " + "".join(f"let n{i} = ;" for i in range(22)) + " }")
    rows = issues(a)
    assert len(rows) == 8 and len({r["location"]["start"] for r in rows}) == 8, rows
    a.write_text("fn main() { let x = 🫖; }", encoding="utf-8")
    (unexpected,) = issues(a)
    assert unexpected["message"] == "unexpected character '🫖'", unexpected
    a.write_text("fn main() { let x = ;")
    assert len(issues(a)) == 1
    original = "fn main() {\n    let n = 1 // item\n    let x = n + 1\n    return;\n}\n"
    for driver in STAGES:
        a.write_text(original)
        preview = run(driver, "fix", a, "--dry-run", code=0)
        assert preview.stdout.count("Insert the missing semicolon") == 2, preview
        assert a.read_text() == original
        run(driver, "fix", a, code=0)
        assert "1; // item" in a.read_text() and "n + 1;" in a.read_text()
        run(driver, "check", "--fast", a, code=0)
        broken = "fn main() { let n = 1 let x: text = n; }"
        a.write_text(broken)
        run(driver, "fix", a)
        assert a.read_text() == broken

print("Recovered independent statements, functions and files with bounded retries and verified edits")
