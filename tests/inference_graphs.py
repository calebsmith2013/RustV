# SPDX-License-Identifier: GPL-3.0-only
"""Type graph depth, width and sharing must not hide failed constraints."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES

sys.path.insert(0, str(ROOT / "tools"))
from bench_frontend import linked_variables


def check(code, problem=None, *, kind="E0308"):
    source.write_text(code, encoding="utf-8")
    baseline = None
    for stage in STAGES:
        answer = subprocess.run([stage, "check", "--fast", "--json", "--lib", source],
                                env=dict(os.environ, PATH=""), capture_output=True,
                                encoding="utf-8", timeout=60)
        assert answer.returncode == int(bool(problem)), (stage, code[-180:], answer)
        issues = json.loads(answer.stdout)["diagnostics"]
        if problem:
            issue, = issues
            assert issue["code"] == kind and problem in issue["message"], (stage, issue)
            assert len(issue["message"]) < 512, issue
        else:
            assert not issues, (stage, issues)
        if baseline is None:
            baseline = issues
        assert issues == baseline, (stage, issues, baseline)
    return baseline


with TemporaryDirectory(prefix="RustV type graphs ") as tmp:
    source = Path(tmp) / "check.rv"
    header = """type Pair<T> = (T, T);
struct Item<T>(T value);
fn keep<T>(T x) -> T { x }
"""
    for depth in (10, 32, 80):
        # Pair nesting repeats the same slot. Expanding the deepest type
        # into a tree would visit 2**80 leaves.
        left = "Pair<" * depth + "int" + ">" * depth
        right = left.replace("int", "bool")
        check(header + f"fn accept({left} x) {{ let kept = keep(x); }}")
        check(header + f"fn reject(Item<{left}> x) {{ let bad: Item<{right}> = x; }}",
              "expected `bool`, found `int`")
        check(header + f"fn other({left} x) {{ let bad: list<int> = x; }}",
              "expected `list<int>`, found `tuple")
        check(header + f"fn wrong({left} x) {{ let bad = x + x; }}", "two numbers", kind="E0277")
    # Exercise the small-scope boundary. An inner pattern must not erase
    # an inferred type in the parent block after a copy-on-write split.
    for size in (0, 10, 11, 12, 13, 40):
        locals_ = "".join(f"let v{i} = {i};" for i in range(size))
        body = (locals_ + "let mut x = 1; let y = 2; x = y; "
                "if let some(label) = some(1) { let a: int = label; x += a; } ")
        check(f"fn good() {{ {body} let a: int = x; }}")
        check(f"fn bad() {{ {body} let a: bool = x; }}", "expected `bool`, found `int`")
    check("type Row<T> = (T, T); fn good<X>(Row<X> x) -> (X, X) { x }")
    check("type Row<T> = (T, T); fn bad(Row<int> x) -> (int, text) { x }",
          "expected `text`, found `int`")
    # Interleave empty, unary and wider terms. Project the ends of each
    # tuple through a generic receiver, then resolve its fields again.
    mixed = header + "fn spans() {\n"
    for i, width in enumerate((2, 9, 3, 22, 5, 31, 2)):
        parts = ", ".join(['"begin"'] + ["false"] * (width - 2) + ["7"])
        mixed += f"let row{i} = Item(({parts}));\n"
        mixed += f"let start{i}: text = keep(row{i}).value.0;\n"
        mixed += f"let end{i}: int = keep(row{i}).value.{width - 1};\n"
    mixed += "}\n"
    check(mixed)
    check(mixed.replace("end5: int", "end5: bool"), "expected `bool`, found `int`")
    check(mixed.replace("start6: text", "start6: int"), "expected `int`, found `text`")
    links = linked_variables(1024)
    check(links)
    check(links.replace("v0 = some(5);", "v0 = some(5); v1023 = some(false);"), "expected `int`, found `bool`")
    for width in (1024, 3000):
        prefix = "int," * width
        check(f"fn same(({prefix}int) x) {{ let y: ({prefix}int) = x; }}")
        check(f"fn last(({prefix}int) x) {{ let y: ({prefix}text) = x; }}",
              "expected `text`, found `int`")
    aliases = "".join(f"type A{i}<T> = A{i+1}<T>;\n" for i in range(1024))
    aliases += "type A1024<T> = option<T>;\n"
    check(aliases + "fn read(A0<int> x) { let y: option<int> = x; }")
    check(aliases + "fn fail(A0<int> x) { let y: option<bool> = x; }", "expected `bool`, found `int`")
    for body in [
        "let mut values = []; push(values, values);",
        "let mut item = none(); item = some(item);",
        "let mut a = none(); let mut b = none(); a = some(b); b = some(a);",
    ]:
        check("fn impossible() { " + body + " }", "would contain itself")
    # Unlike Pair, the two paths give each descendant different arguments.
    branches = "type B0<T> = T;\n" + "".join(
        f"type B{i}<T> = (B{i-1}<list<T>>, B{i-1}<option<T>>);\n" for i in range(1, 25))
    check(branches + "fn small(B6<int> x) {}")
    issue, = check(branches + "fn large(B24<int> x) {}", "too complex to expand", kind="E0275")
    assert issue["location"]["line"] == 25 and "record" in issue["help"][0], issue
print("Deep, wide, shared, expanding and recursively constrained types passed")
