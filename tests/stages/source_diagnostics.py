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

        # The first 1 KiB boundary splits a scalar. A related declaration
        # sends the lookup back across earlier checkpoints in the same file.
        prefix = "fn pick(int x) -> int { x }\r\n//"
        prefix = prefix.ljust(1023) + "🌼" + ("λ" * 2500) + "\r\n"
        main.write_bytes((prefix + 'fn main() { print("雪"); let x = pick(false); '
                          'let y: int = 2.0e-5; }\r\n').encode())
        pair = run(main)
        assert [token(row) for row in pair] == ["false", "2.0e-5"], pair
        assert token(pair[0]["related"][0]) == "fn", pair
        assert pair[0]["related"][0]["location"]["start"] == 0, pair
        # Adjacent identical declarations can share parameter syntax,
        # never the call target or the related declaration location.
        main.write_text("fn a<T>(T x, int n) -> T { x }\n"
                        "fn b<T>(T x, int n) -> T { x }\n"
                        'fn main() { let y = b("hi", false); let z = a(1, "n"); }')
        pair = run(main)
        assert [token(row) for row in pair] == ["false", '"n"'], pair
        assert [r["related"][0]["location"]["line"] for r in pair] == [2, 1], pair
        # The primary error stays on the closing brace. Recommend removing
        # a final semicolon only for a complete expression of the right type.
        for signature, body in [
            ("fn total(int n) -> int", "n + 1"),
            ("fn word() -> text", '"🌱"'),
            ("fn ids() -> list<int>", "[1, 2]"),
            ("fn id<T>(T value) -> T", "value"),
            ("fn test(bool b) -> int", "if b { 1 } else { 2 }"),
            ("fn find() -> option<int>", "some(2)"),
            ("fn counter() -> int", "loop { break 1; }"),
        ]:
            text = signature + " { " + body + "; // keep me\r\n} fn main() {}"
            main.write_bytes(text.encode())
            error, = run(main)
            assert error["code"] == "E0308" and token(error) == "}", error
            note, = error["related"]
            assert token(note) == ";" and "remove this semicolon" in note["message"], note
            at = note["location"]["start"]
            data = text.encode()
            main.write_bytes(data[:at] + data[at+1:])
            run(main, ok=True)
        for body in ["let x = 1;", "false;", "print(1);", "let mut n = 0; n = 1;",
                     "if true { return 1; };", "1; let x = 3;"]:
            main.write_text("fn total() -> int { " + body + " } fn main() {}")
            errors = run(main)
            assert all(not e["related"] for e in errors), (body, errors)
        main.write_text("fn ids() -> list<int> { [true]; } fn main() {}")
        error, = run(main)
        assert token(error) == "}" and not error["related"], error
        # Propagation acts on the whole expression, never on a nested leaf.
        main.write_text("""
fn read() -> result<int> { ok(1) }
fn more() -> list<result<int>> { [read()] }
fn main() {
    let n: int = read();
    let ns: list<int> = more();
}
""")
        direct, nested = run(main)
        assert token(direct) == "read" and "add `?`" in direct["help"][0], direct
        assert token(nested) == "more" and not nested["help"], nested
        assert "list<result<int>>" in nested["message"], nested
        # Each bad call has two argument spans, one shared definition
        # and a single grouped message in terminal output.
        many = [f'    let answer{i} = choose("arg{i}", false);' for i in range(36)]
        main.write_bytes(("\r\n".join(["fn main() {", *many, "}"]) + "\r\n").encode())
        reports = run(lib, main)
        assert [token(row) for row in reports] == [
            item for i in range(32) for item in (f'"arg{i}"', "false")]
        assert all(row["code"] == "E0308" and token(row["related"][0]) == "fn"
                   for row in reports), reports
        text = subprocess.run([driver, "check", "--fast", lib, main], cwd=work, env=env,
                              capture_output=True, encoding="utf-8", timeout=30)
        assert text.returncode == 1 and text.stderr.count("arguments to this function") == 32, text
        assert text.stderr.count("function defined at") == 32 and '"arg32"' not in text.stderr, text
        main.write_text("fn main() { chose(1, 2); }")
        unknown, = run(main, lib)
        assert token(unknown) == "chose" and "choose" in unknown["help"][0]
        main.write_text("trait Read { type Item; fn read(self) -> Self::Item; }\n"
                        "fn next<S: Read>(S x) -> S { Item::x.read() }")
        unknown, = run("--lib", main)
        assert token(unknown) == "Item" and unknown["code"] == "E0412", unknown
        # Unknown constructor types must point at the type token, including
        # positional payloads. The valid declarations follow the calls.
        constructors = """fn main() {
    let a = Jbo::Waiting;
    let b = Jbo::Send(1);
    let c = Jbo::Print::{label: "ok"};
    let d = Boexd::{n: 1};
    if let Boexd::{n} = Boxed(2) {}
    if let Jbo::Send(n) = Job::Waiting {}
}
enum Job { Waiting, Send(int), Print {text label} }
struct Boxed(int n);
"""
        main.write_text(constructors)
        unknowns = run(main)
        assert [token(r) for r in unknowns] == ["Jbo"] * 3 + ["Boexd"] * 2 + ["Jbo"], unknowns
        for row in unknowns:
            hint = "Job" if token(row) == "Jbo" else "Boxed"
            assert row["code"] == "E0412" and f"did you mean `{hint}`?" in row["help"], row
        main.write_text(constructors.replace("Jbo", "Job").replace("Boexd", "Boxed"))
        run(main, ok=True)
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
        # The per-program limit carries over between files. A declaration
        # error in the second file also takes priority over type conflicts.
        main.write_text("fn main() {\n" + "".join(f"let a{i}: text = {i};\n" for i in range(40)) + "}\n")
        lib.write_text("fn other() {\n" + "".join(f"let b{i}: text = {i};\n" for i in range(40)) + "}\n")
        rows = run(main, lib)
        assert len(rows) == 64, rows
        counts = sorted(sum(Path(r["location"]["path"]).name == f.name for r in rows) for f in (main, lib))
        assert counts == [24, 40], counts
        lib.write_text("fn other(MissingUnit invalid) {}\n")
        missing_type, = run(main, lib)
        assert token(missing_type) == "MissingUnit", missing_type
        lib.write_text("fn choose(int a, int b) -> int { a + b }\n")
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
    # A successful member contributes no comma or duplicate diagnostic.
    assert run("--workspace") == [rows[0]]
    (work / "right/lib.rv").write_text("fn working() -> int { 5 }\n")
    run("--workspace", ok=True)
    run("--workspace", "--package", "left", ok=True)
print("Structured diagnostics passed source ranges, Unicode, related declarations and package selection")
