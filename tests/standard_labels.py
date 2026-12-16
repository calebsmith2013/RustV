# SPDX-License-Identifier: GPL-3.0-only
"""Verify labeled calls against every standard module signature and all three stages."""
from collections import defaultdict
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

from catalog_types import PARAMETER, specialize
from module_examples import ROOT, STAGES, program, run

sys.path.insert(0, str(ROOT / "tools"))
from docs_api import arguments_after, collect, import_line, split_args


def witness(module, ty):
    # A diverging expression alone cannot constrain a generic call. Give
    # each generic slot a concrete witness. The probe bodies never run.
    if PARAMETER.search(ty):
        return f"sample::<{specialize(module, ty)}>()"
    return "loop {}"


def probes():
    modules = defaultdict(list)
    for entry in collect():
        name = entry["name"]
        module, _, call = name.rpartition(".")
        if not module or entry["platform"] in ("sdk", "native") or not entry["args"]:
            continue
        fields = list(zip(entry["args"], entry["types"], strict=True))
        args = []
        for label, ty in reversed(fields):
            value = witness(module, ty)
            if name == "http.serve" and label == "handler":
                value = "reply"
            elif name == "engine.move" and label in ("ground", "blocked"):
                value = label
            elif ty.startswith(("fn(", "mut fn(")) and not call[0].isupper():
                params, result = arguments_after(ty)
                inputs = list(split_args(params))
                names = ", ".join(f"p{i}" for i in range(len(inputs)))
                checks = "".join(f"let t{i}: {specialize(module, param)} = p{i}; "
                                 for i, param in enumerate(inputs) if PARAMETER.search(param))
                value = f"|{names}| {{ {checks}{witness(module, result)} }}"
            args.append(f"{label}: {value}")
        result = entry["returns"]
        prefix = ""
        if PARAMETER.search(result):
            prefix = f"let value_{len(modules[module])}: {specialize(module, result)} = "
        modules[module].append(f"    {prefix}{name}({', '.join(args)});")
    return modules


def check_modules(driver, work, modules):
    for module, calls in modules.items():
        imports = [import_line(module, "")]
        # Generic inputs and results can mention a type from another module.
        owners = set(re.findall(r"\b([a-z_]\w*)\.[A-Z]\w*", "\n".join(calls)))
        for owner in sorted(owners - {module}):
            imports.append(import_line(owner, ""))
        body = [*imports, "fn sample<T>() -> T { loop {} }", "fn probe() {", *calls, "}"]
        path = work / f"{module}.rv"
        command = [driver, "check", "--fast", "--lib", path]
        if module == "http":
            body.append("fn reply(http.Request request) -> result<http.Reply> { loop {} }")
        if module == "engine":
            body.extend(["fn blocked(int scene, lantern.Vec3 position) -> bool { loop {} }",
                         "fn ground(int scene, lantern.Vec3 position) -> f32 { loop {} }"])
            command = [driver, "emit-sync", path, "-o", work / "engine.rs"]
        path.write_text("\n".join(body) + "\n", encoding="utf-8")
        subprocess.run(command, check=True, timeout=40)


def reject(driver, path, call, expected):
    path.write_text("use std seq;\nuse std iter as it;\nfn main() { " + call + "; }\n", encoding="utf-8")
    result = subprocess.run([driver, "check", "--fast", path], text=True, capture_output=True, timeout=15)
    assert result.returncode == 1 and expected in result.stderr, (driver, call, result)
    return result.stderr


cases = [
    ("it.range(edn: 5, start: 1)", "did you mean `end`?"),
    ("it.range(end: 3)", "missing argument start"),
    ("it.range(0, start: 4)", "argument start was supplied more than once"),
    ("it.range(start: 1, 4)", "positional arguments must come before named arguments"),
    ("it.take(amount: 1, source:)", "expected a value for argument source"),
    ('it.range(end: 6, start: "hi")', "expected `int`, found `text`"),
    ("seq.map(transform: |a, b| a + b, items: [1])", "callback must take 1 argument"),
    ('seq.map(transform: |a| { let bad: text = a; a }, items: [1])', "expected `text`, found `int`"),
]
modules = probes()
count = sum(map(len, modules.values()))
assert count > 1800
with TemporaryDirectory(prefix="RustV standard labels ") as tmp:
    work = Path(tmp)
    source = ROOT / "tests/standard_labels.rv"
    program(work, source, "read 5\nread 1\nstop\nrelease 9\nread 7\nread 6\nstandard labels ok\n")
    guide = (ROOT / "docs/language.md").read_text(encoding="utf-8")
    part = guide.split("### Named arguments", 1)[1].split("### Default arguments", 1)[0]
    example = work / "example.rv"
    example.write_text(part.split("```rustv\n")[2].split("```")[0], encoding="utf-8")
    assert run(work, example) == "2\n4\n"
    for driver in STAGES:
        check_modules(driver, work, modules)
        formatted = subprocess.check_output([driver, "fmt", "--stdout", source], text=True)
        assert "it.range(end: read(5), start: read(1))" in formatted
        path = work / "formatted.rv"
        path.write_text(formatted, encoding="utf-8")
        subprocess.run([driver, "check", "--fast", path], check=True)
    for call, message in cases:
        errors = [reject(driver, work / "bad.rv", call, message) for driver in STAGES]
        assert len(set(errors)) == 1, errors
print(f"Reversed all {count} standard module calls with arguments and checked eight diagnostics")
