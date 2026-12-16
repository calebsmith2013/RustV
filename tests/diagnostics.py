"""Keep RustV errors on the original expressions through each backend."""
import argparse
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
cli = argparse.ArgumentParser()
cli.add_argument("sdk", type=Path, nargs="?", default=ROOT / "build")
cli.add_argument("--stage", default="rustv1")
args = cli.parse_args()
sdk = args.sdk.resolve()
driver = sdk / args.stage

with tempfile.TemporaryDirectory(prefix="rustv errors ") as tmp:
    root = Path(tmp)
    env = dict(os.environ, CARGO_NET_OFFLINE="true", TMPDIR=tmp)
    if (sdk / "backend").is_dir():
        env = {"HOME": tmp, "PATH": "", "TMPDIR": tmp}
    env.pop("RUSTV_RAW_ERRORS", None)

    def error(*argv, raw=False):
        result = subprocess.run([driver, *argv], cwd=root, capture_output=True, timeout=90,
                                env={**env, "RUSTV_RAW_ERRORS": "1"} if raw else env)
        report = result.stderr.decode()
        assert result.returncode == 1 and not result.stdout, (argv, result)
        assert "panicked" not in report and '"$message_type"' not in report, report
        if not raw:
            for leaked in ("<anon>", "Box::pin", "Clone::clone", "fn rv_", "game.rs:", "source_0::"):
                assert leaked not in report, report
        return report

    def save(name, source):
        (root / name).write_bytes(source.encode())
        return name

    for call, message in [
        ("shade(picture)", "lantern.shade expects an image and a fragment callback"),
        ("shade(picture, |x, y| x + y)", "must take 3 arguments"),
        ("pattern(4, 4)", "lantern.pattern expects width, height and a color callback"),
        ("sketch()", "lantern.sketch expects a title, width, height and a draw callback"),
        ("run(42)", "lantern.run expects window settings, initial state and an update callback"),
    ]:
        source = save("brush.rv", f"use lantern as a;\nfn paint(image picture) {{ a.{call}; }}\nfn main() {{}}")
        report = error("check", source)
        assert "brush.rv:2:" in report and message in report, report

    for statement, operator in [
        ("let n = true + false;", "+"),
        ("let mut n = true; n += false;", "+="),
    ]:
        invalid = save("addition.rv", f"fn main() {{ {statement} }}")
        report = error("build", invalid, "-o", "invalid")
        assert f"`{operator}` expects two text values or two numbers of the same type" in report, report
        assert "RvAdd" not in report and "rv_plus" not in report and "addition.rv:1:" in report
    invalid = save("label.rv", 'fn main() { let label = "level " + 5; }')
    report = error("build", invalid, "-o", "invalid")
    assert "expected `text`, found `int`" in report and "int_text(value)" in report, report

    # Sorted multi-file compilation and an identical argument used twice.
    callee = save("a.rv", "fn title(int count, text name) -> text { return name; }")
    caller = save("later file.rv", 'fn main() {\r\n    let n = 3;\r\n    print(title(n,\r\n        n));\r\n}')
    report = error("build", caller, callee, "-o", "app")
    assert "later file.rv:4:9: error[E0308]: expected `text`, found `int`" in report, report
    assert "int_text(value)" in report and "n));" in report, report
    assert not (root / "app").exists()
    assert report == error("build", "-O", callee, caller, "-o", "app")
    raw = error("build", caller, callee, "-o", "app", raw=True)
    assert "E0308" in raw and "later file.rv:4:9" not in raw, raw

    # A call with multiple bad arguments and one with a missing argument.
    save(caller, 'fn main() {\n    print(title(false, true));\n}')
    report = error("run", caller, callee)
    for text in ["later file.rv:2:17: expected `int`, found `bool`",
                 "later file.rv:2:24: expected `text`, found `bool`",
                 "function defined at a.rv:1:"]:
        assert text in report, report

    # The shared parser can catch a missing argument before backend lowering.
    save(caller, 'fn main() { print(title(5)); }')
    report = error("run", caller, callee)
    assert "later file.rv:1:" in report and "title expects 2 arguments, got 1" in report, report

    tail = save("tail.rv", 'fn total(int n) -> int {\n    n + 1;\n}\nfn main() { total(3); }')
    report = error("check", tail)
    assert "expected `int`, found `unit`" in report, report
    assert "tail.rv:2:10: remove this semicolon to return the value" in report, report

    label = save("label.rv", 'fn main() { let t = f"😍 {3:.2} {0.0:06X} {some(1)} {[1]:^6}"; print(t); }')
    report = error("run", label)
    for col, explanation in [(26, "precision needs f32 or f64"), (33, "formats need an integer"),
                             (43, "interpolation requires"), (53, "interpolation requires")]:
        assert any(f"label.rv:1:{col}:" in line and explanation in line
                   for line in report.splitlines()), report
    assert report.count("error[E0277]") == 4 and "rustv_std" not in report, report

    demo = save("boat.rv", '''use std sdl;
struct Boat(text name);
fn main() -> result<unit> {
    let tag = Boat(
        parse_title()
    );
    print(tag.nam);
    let canvas = sdl.geometrry();
    print("⛵"); print(123);
    return ok(());
}
fn parse_title() -> result<text> { return ok("boat"); }
''')
    report = error("build", demo, "-o", "boat")
    for text in ["boat.rv:5:9:", "expected `text`, found `result<text>`", "add `?`",
                 "boat.rv:7:15:", "did you mean `name`?", "boat.rv:8:22:",
                 "did you mean `geometry`?", "boat.rv:9:23:", "print(▶123);"]:
        assert text in report, (text, report)

    # A borrowed read rewrites the generated arguments. Even repeated field
    # paths must point to the failing argument, not to the start of the call.
    borrowed = save("borrowed.rv", '''use std json as data;
struct Row(int id);
fn main() -> result<unit> {
    let row = Row(3);
    let doc = data.parse("{}")?;
    let a = data.get(doc, row.id);
    let b = data.pointer(row.id, row.id);
    let c = data.bool(row.id);
    let d = list_len(row.id);
    return ok(());
}
''')
    report = error("check", borrowed)
    for pos in ["6:27", "7:26", "7:34", "8:23", "9:22"]:
        assert f"borrowed.rv:{pos}: error[E0308]" in report, report
    assert report.count("expected `text`, found `int`") == 2, report

    bad_try = save("question.rv", "fn main() -> result<unit> {\n    let n = 1?;\n    return ok(());\n}")
    report = error("check", bad_try)
    assert "question.rv:2:" in report and report.count("`?` expects an option or result") == 1, report
    assert "found `int`" in report, report
    assert "RvPropagate" not in report, report

    generic = save("generic.rv", "fn one<T>(T a, T b) -> T { return a; }\n"
                   'fn main() { one(3, "bad"); }')
    report = error("check", generic)
    assert "generic.rv:2:20:" in report and "expected `int`, found `text`" in report, report
    # The expected type reaches a positional constructor's fields, including
    # nested constructors. An already constructed value keeps its own type.
    report = error("check", save(generic, '''struct Cell<T>(T x);
fn main() {
    let direct: Cell<int> = Cell("x");
    let word = Cell("x");
    let whole: Cell<int> = word;
    let nested: Cell<Cell<int>> = Cell(Cell("more"));
}'''))
    for position, expected, found in [
        ("3:34", "int", "text"),
        ("5:28", "Cell<int>", "Cell<text>"),
        ("6:45", "int", "text"),
    ]:
        assert f"generic.rv:{position}: error[E0308]: expected `{expected}`, found `{found}`" in report, report
    report = error("check", save(generic, 'enum Reply<T> { Full(T), Empty }\nfn main() { let r: Reply<int> = Reply::Full("a"); }'))
    assert "expected `int`, found `text`" in report and "rv_Reply" not in report, report
    for source, hint in [
        ("fn same<T>(T a, T b) -> bool { return a == b; }", "declare `T: eq`"),
        ("use std seq; fn peak<T>(list<T> xs) -> option<T> { return seq.max_by(xs, |x| x); }", "declare `T: ord`"),
        ("fn blank<T>() -> list<T> { return list<T>(); } fn main() { let xs = blank(); }",
         "give `xs` a concrete type"),
    ]:
        if "fn main" not in source:
            source += "\nfn main() {}"
        report = error("check", save(generic, source))
        assert hint in report and "rustv_std::" not in report and "rv_T" not in report, report

    window = save("settings.rv", 'use lantern as art; fn main() { let w = art.window("✨", 8, 8);\n'
                  "    let revised = art.Window::{height: 9, ..w}; }")
    report = error("check", window)
    assert "settings.rv:2:19:" in report and "Window has private fields" in report, report
    assert "lantern.window" in report and "_opaque" not in report and "icon" not in report, report

    bad = save("kernel.rv", "use native;\nexport fn bad() -> int { return false; }")
    report = error("build-lib", bad, "-o", "libprobe.a")
    assert "kernel.rv:2:33:" in report and "expected `int`, found `bool`" in report, report

    # Send more than a pipe buffer in both directions, including JSON
    # explanations and many occurrences of the same generated expression.
    large = save("big.rv", 'fn main() {\n    print("' + "a" * 90000 + '");\n' +
                 '    print(4);\n' * 32 + '}')
    report = error("build", large, "-o", "big")
    for n in range(3, 35):
        assert f"big.rv:{n}:11:" in report, report
    assert len(report) < 16384, report

    if (sdk / "lantern-engine").is_dir():
        original = (ROOT / "docs/tutorials/glow.rv").read_text()
        source = original.replace("window.scale = 3;", 'window.scale = "wide";')
        row = source[:source.index('"wide"')].count("\n") + 1
        game = save("game.rv", source)
        modes = [("preview", "frame.png")]
        if (sdk / "lantern-web").is_dir():
            modes.append(("web", "game.html"))
        for mode, output in modes:
            save(output, "keep")
            report = error(mode, game, "-o", output)
            assert f"game.rv:{row}:20: error[E0308]: expected `int`, found `text`" in report, report
            assert (root / output).read_bytes() == b"keep"

print(f"{args.stage} mapped native type errors, multi-file calls and installed Lantern targets")
