# SPDX-License-Identifier: GPL-3.0-only
"""Prepare the same function calls for the playground, reading view and rustv test."""

import json
import re


def literal(value):
    # This is the common literal subset supported by the interpreter and
    # native tests. Keep strings in RustV's escape set and integers exact in JS.
    if isinstance(value, list):
        if len(value) > 32 or any(isinstance(item, list) for item in value):
            raise ValueError("expected a short, flat list")
        return "[" + ", ".join(map(literal, value)) + "]"
    if isinstance(value, str):
        if len(value) > 128 or re.search(r"[\x00-\x08\x0b\x0c\x0e-\x1f]", value):
            raise ValueError("expected a short text value")
    elif not (isinstance(value, int) and 0 <= value <= 2**53 - 1):
        raise ValueError("expected a boolean, unsigned integer, text or list")
    return json.dumps(value, ensure_ascii=False)


def prepare(lesson):
    checks = lesson["checks"]
    name, cases = checks["name"], checks["cases"]
    if (not re.fullmatch(r"[A-Za-z_]\w*", name, re.ASCII) or name == "main"
            or not re.search(rf"^fn {name}\(", lesson["source"], re.M)
            or not checks["hint"].strip() or not 2 <= len(cases) <= 8 or lesson.get("live")):
        raise ValueError(f"invalid checks for {lesson['id']}")
    seen = set()
    program = ["// Run these examples from the project folder with rustv test.", "use std test;"]
    for i, case in enumerate(cases, 1):
        args = case["args"]
        if not isinstance(args, list) or not 1 <= len(args) <= 8:
            raise ValueError(f"invalid arguments for {name}")
        call = f"{name}({', '.join(map(literal, args))})"
        if call in seen or len(args) != len(cases[0]["args"]):
            raise ValueError(f"duplicate or mismatched exercise call {call}")
        seen.add(call)
        answer = literal(case["expected"])
        case.update(call=call, answer=answer)
        program.extend(["", f"fn test_{name}_{i}() {{", f"    test.equal({call}, {answer});", "}"])
    checks["tests"] = "\n".join(program) + "\n"
    if len(checks["tests"].encode()) > 32768:
        raise ValueError(f"tests for {lesson['id']} exceed the source limit")
