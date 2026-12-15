# SPDX-License-Identifier: GPL-3.0-only
"""Warnings, exact corrections and project edit safety at all bootstrap stages."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

from module_examples import STAGES


def run(*args, error=None, cwd=None):
    result = subprocess.run([driver, *args], cwd=cwd or work, capture_output=True,
                            text=True, encoding="utf-8", timeout=180)
    if error is not None:
        assert result.returncode and error in result.stderr, (args, result)
    else:
        assert result.returncode == 0, (args, result)
    return result.stdout


with tempfile.TemporaryDirectory(prefix="RustV inspection ") as tmp:
    work = Path(tmp)
    dep = work / "other"
    dep.mkdir()
    library = dep / "lib.rv"
    original = b"fn double(int x) -> int { let mut y = x; y * 2 }\n"
    library.write_bytes(original)
    project = work / "project"
    project.mkdir()
    (project / "RustV.toml").write_text('[dependencies]\nother = "../other"\n')
    main = project / "main.rv"
    module = project / "number.rv"
    cases = project / "tests"
    cases.mkdir()
    extra = cases / "input.rv"
    source = '''// header
use std math;
use std seq as items;
use local values;
fn example(bool flag) -> int {
    let unused = print("🌊");
    let mut x = 1;
    if flag == false { return 1; print("dead"); }
    if false { x = x; }
    if flag || flag { return x; }
    let mut first = 0;
    first
}
fn main() {
    let mut values_list = [1];
    push(values_list, 2);
    let total = double(example(true));
    print(f"{total} {values.number()} {values_list[1]}");
}
'''.replace("\n", "\r\n").encode("utf-8")
    baseline = None
    for driver in STAGES:
        main.write_bytes(source)
        module.write_text('''module values;
fn hidden() -> int { 8 }
pub fn number() -> int { let mut n = 5; n }
''', encoding="utf-8")
        extra.write_text("fn test_sample() { let mut note = 42; }\n")
        before = {file: file.read_bytes() for file in (main, module, extra, library)}
        entries = json.loads(run("lint", project, "--json"))
        kinds = [issue["code"] for issue in entries if Path(issue["path"]) == main]
        assert kinds == ["unused-import", "unused-import", "unused-binding", "boolean-comparison",
                         "unreachable", "constant-condition", "self-assignment", "repeated-condition",
                         "unused-mut"], entries
        assert len(entries) == 13 and {"unused-function", "unused-mut"} <= {x["code"] for x in entries}, entries
        assert "warning[unreachable]" in run("lint", "--deny-warnings", cwd=cases, error="warnings denied")
        preview = run("fix", project, "--dry-run")
        assert "Would apply 9 edits in 3 files" in preview, preview
        assert 'replace "flag == false" with "!flag"' in preview, preview
        run("fix", project, "--check", error="9 automatic fixes available")
        assert all(path.read_bytes() == data for path, data in before.items())
        assert "Applied 9 edits" in run("fix", project)
        assert library.read_bytes() == original
        assert b"\n" not in main.read_bytes().replace(b"\r\n", b"")
        rendered = main.read_text(encoding="utf-8")
        assert 'let _unused = print("🌊");' in rendered and "if !flag {" in rendered
        assert "if flag {" in rendered and "let mut values_list" in rendered
        assert "let first = 0;" in rendered
        assert "let _note = 42" in extra.read_text()
        assert "No automatic fixes" in run("fix", "--check", project)
        remaining = json.loads(run("lint", project, "--json"))
        assert len(remaining) == 4 and all(not x["fixable"] for x in remaining), remaining
        assert run("run", project) == "🌊\n2 5 2\n"
        state = entries, remaining, main.read_bytes(), module.read_bytes(), extra.read_bytes()
        if baseline is None:
            baseline = state
        assert state == baseline
    file = work / "spelling.rv"
    file.write_bytes(b'// license\r\nfn main() { print(text.trim(" hi ")); }\r\n')
    run("fix", file)
    assert file.read_bytes().startswith(b"// license\r\nuse std text;\r\nfn main")
    file.write_text('use std seqq;\nfn main() { let v = seq.mpa([1], |n| n+1); print(int_text(v[0])); }\n')
    run("fix", file)
    assert file.read_text().startswith("use std seq;") and "seq.map(" in file.read_text()
    assert run("run", file) == "2\n"
    file.write_text('''fn main() {
    let mut v = 2;
    v *= 4;
    let mut rows = [[1]];
    rows[0][0] = v;
    let read = |x| { if x != false { return v; } 9 };
    print(int_text(read(true)));
}
''')
    run("fix", file)
    assert "if x {" in file.read_text() and run("run", file) == "8\n"
    file.write_text('fn main() { let x = true; if x // why\n == true { print("ok"); } }\n')
    result = json.loads(run("lint", "--json", file))
    assert len(result) == 1 and not result[0]["fixable"], result
    run("fix", file)
    assert "// why" in file.read_text()
    file.write_text('fn main() { print("⭐"); let unused = 0; }\n', encoding="utf-8")
    single, = json.loads(run("lint", file, "--json"))
    assert single["column"] == file.read_text(encoding="utf-8").index("unused") + 1
    # Never commit the first fix when a later change fails the compiler check.
    file.write_text('fn main() { let unused = 2; completely_unknown(); }\n')
    broken = file.read_bytes()
    run("fix", file, error="no files changed")
    assert file.read_bytes() == broken
    file.write_text('fn main() { let unused = 2; let x = tru; print("missing"); }\n')
    broken = file.read_bytes()
    run("fix", file, error="unknown value")
    assert file.read_bytes() == broken
    if os.name != "nt":
        file.write_text("fn main() { let unused = 0; }\n")
        alias = work / "alias.rv"
        alias.symlink_to(file)
        run("fix", alias, error="writable regular file")
        assert alias.is_symlink() and "let unused" in file.read_text()
print("Lint parity, dry runs, verified edits, protected inputs and standard corrections passed")
