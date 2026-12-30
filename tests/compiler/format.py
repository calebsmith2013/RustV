# SPDX-License-Identifier: GPL-3.0-only
"""Formatting must preserve RustV semantics, comments, line endings and other packages."""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
driver = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "build/rustv").resolve()

with tempfile.TemporaryDirectory(prefix="RustV format ") as tmp:
    work = Path(tmp)

    def run(*args, error=None):
        result = subprocess.run([driver, *args], cwd=work, capture_output=True, text=True, timeout=120)
        if error is None:
            assert result.returncode == 0, (args, result)
        else:
            assert result.returncode and error in result.stderr, (args, error, result)
        return result.stdout

    pattern = work / "pattern.rv"
    pattern.write_text("fn f(){let Row::{items:[x,..tail],..} as row=value;}")
    formatted = run("fmt", "--stdout", pattern)
    assert "Row::{items: [x, ..tail], ..} as row = value;" in formatted, formatted
    pattern.unlink()
    (work / "lib").mkdir()
    (work / "tests").mkdir()
    dependency = work / "lib/lib.rv"
    raw_dep = "fn offset()->int{return 2;}"
    dependency.write_text(raw_dep)
    (work / "RustV.toml").write_text('[package]\nname = "app"\n[dependencies]\nhelpers = "lib"\n')
    main = work / "main.rv"
    raw = 'fn main(){let n=offset()+40; // answer\nif n>=40{print(f"hi // {n}");}}'
    main.write_text(raw)
    expected = '''fn main() {
    let n = offset() + 40;  // answer
    if n >= 40 {
        print(f"hi // {n}");
    }
}
'''
    before = run("run")
    assert before == "hi // 42\n"
    assert run("fmt", "--stdout", "main.rv") == expected
    assert main.read_text() == raw
    sibling = work / "unit_test.rv"
    sibling.write_bytes(b"fn test_unit(){\r\nprint(\"unit\");}\r\n")
    nested = work / "tests/example.rv"
    nested.write_text('fn test_ignored(){')
    hidden = work / ".other.rv"
    hidden.write_text("not valid !!!")
    run("fmt", error="unclosed delimiter")
    assert not run("fmt", "--check", main, nested, error="unclosed delimiter")
    assert main.read_text() == raw
    nested.write_text('fn test_text(){print("it\\\"s 🦀");}')
    assert run("fmt", "--check", error="run rustv fmt").count("Would format") == 3
    assert main.read_text() == raw
    assert run("fmt").count("Formatted") == 3
    assert main.read_text() == expected
    assert sibling.read_bytes() == b'fn test_unit() {\r\n    print("unit");\r\n}\r\n'
    assert '    print("it\\\"s 🦀");\n' in nested.read_text()
    assert dependency.read_text() == raw_dep and hidden.read_text() == "not valid !!!"
    assert run("fmt", "--check") == ""
    assert run("run") == before
    run("fmt", "--stdout", error="one source")
    if os.name != "nt":
        (work / "ref.rv").symlink_to(dependency)
        run("fmt", "ref.rv", error="regular .rv")
        run("fmt", "--check")
    copy = work / "word count.rv"
    shutil.copyfile(ROOT / "examples/word_count.rv", copy)
    run("fmt", copy)
    run("fmt", "--check", copy)
    run("check", copy)
    assert "map<text, int>()" in copy.read_text()
    copy.write_text("fn add(int left,\nint right)->int{return left +\nright;}\n")
    run("fmt", copy)
    run("fmt", "--check", copy)
    assert copy.read_text() == "fn add(int left,\n    int right) -> int {\n    return left +\n        right;\n}\n"
    # Two inputs pointing to one file make the second snapshot stale.
    # It must fail the same way as a file edited while formatting.
    copy.write_text("fn changed(){return;}")
    assert run("fmt", copy, copy, error="changed during formatting").count("Formatted") == 1
    assert copy.read_text() == "fn changed() {\n    return;\n}\n"
    if sys.platform.startswith("linux"):
        native = work / os.fsdecode(b"-source-\xff.rv")
        native.write_text("fn name(){}")
        assert run("fmt", "--stdout", native) == "fn name() {}\n"
        run("fmt", native)
        assert native.read_text() == "fn name() {}\n"
    assert not list(work.glob(".rustv-*"))
    print(driver.name, "checked formatting, idempotence, comments, UTF-8, CRLF and package ownership")
