# SPDX-License-Identifier: GPL-3.0-only
"""Time edits through RustV diagnostics or completion over the real LSP transport."""
import argparse
import json
from math import ceil
from pathlib import Path
from queue import Queue
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory
from threading import Thread
from time import perf_counter


MAIN = "fn main() { print(int_text(sample_0_0(1))); }\n"


def library(f, functions):
    return "".join(f"""
fn sample_{f}_{i}(int value) -> int {{
    let points = [value, value + 1, value + 2];
    let mut total = {i};
    for item in points {{
        if item > 0 {{ total += item; }}
    }}
    total
}}
""" for i in range(functions))


def project(root, files, functions):
    for f in range(files - 1):
        (root / f"lib{f}.rv").write_text(library(f, functions), encoding="utf-8")
    entry = root / "main.rv"
    entry.write_text(MAIN, encoding="utf-8")
    return entry


def definition_edit(width, element):
    return f"""const COUNT = {width};
const WIDTH = COUNT + 1;
type Element = int;
type Row = array<{element}, WIDTH>;
fn input() -> Row {{ array[1; WIDTH] }}
fn main() {{ print(int_text(sample_0_0(input()[0]))); }}
"""


def frame(payload):
    body = json.dumps(payload).encode()
    return f"Content-Length: {len(body)}\r\n\r\n".encode() + body


def replay(kind, files, functions, rounds):
    """Frame one initial snapshot and a sequence of edits to a virtual project."""
    root = Path("build/edit-profile").resolve()
    inputs = [[str(root / f"lib{i}.rv"), library(i, functions)] for i in range(max(1, files - 1))]
    prefix = inputs.pop()[1] if files == 1 else ""
    for i in range(rounds + 1):
        if kind == "constant":
            source = definition_edit(1 + i % 8, "Element")
        elif kind == "alias":
            source = definition_edit(4, "int" if i % 2 else "Element")
        elif kind == "signature":
            source = MAIN + (f"fn another_{i}() {{}}\n" if i else "")
        else:
            source = MAIN.replace("(1)", f"({i + 1})")
        yield frame([*inputs, [str(root / "main.rv"), prefix + source]])


def trial(compiler, entry, args):
    rounds, frontend = args.rounds, args.frontend
    messages = Queue()
    kinds = ("constant", "alias") if args.definitions else ("edit", "error", "repair", "signature")
    # Keep the incomplete expression in the live overlay. Time the
    # matching reply, including transport and competing diagnostics.
    prompts = {"module": ("WeBa", "webapp"), "member": ("http.ReQ", "request"),
               "conversion": ("int.pa", "parse_int"), "field": ("requests[0].", "query")}
    timings = {kind: [] for kind in ("open", *(prompts if args.completions else kinds))}
    mode = "--check-stream" if frontend else "--stdio"
    proc = subprocess.Popen([compiler, "lsp", mode], stdin=subprocess.PIPE, stdout=subprocess.PIPE)

    def read():
        try:
            while line := proc.stdout.readline():
                size = int(line.split(b":")[1])
                assert proc.stdout.readline() == b"\r\n"
                messages.put(json.loads(proc.stdout.read(size)))
        finally:
            messages.put(None)

    def packet(payload):
        proc.stdin.write(frame(payload))
        proc.stdin.flush()

    def send(method, params=None, **extra):
        packet(dict(jsonrpc="2.0", method=method, params=params, **extra))

    def receive(predicate):
        while True:
            item = messages.get(timeout=60)
            if item is None:
                raise RuntimeError("RustV language server closed the transport")
            if predicate(item):
                return item

    inputs = [[str(p), p.read_text(encoding="utf-8")] for p in sorted(entry.parent.glob("lib*.rv"))]
    uri = entry.as_uri()
    version = 0

    def change(kind, text, expected=None):
        nonlocal version
        version += 1
        doc = dict(uri=uri, version=version)
        start = perf_counter()
        if frontend:
            packet([*inputs, [str(entry), text]])
            item = receive(lambda msg: "errors" in msg)
            timings[kind].append((perf_counter() - start) * 1000)
            if args.definitions:
                # Only input and main depend on the changed declaration.
                expected = 0 if kind == "open" else len(inputs) * args.functions
                assert item["reused"] == expected, (expected, item)
            else:
                assert (item["reused"] > 0) == (kind != "open"), item
            if kind == "error":
                assert "expected `int`" in item["errors"], item
            else:
                assert not item["errors"], item
            return
        if kind == "open":
            send("textDocument/didOpen", dict(textDocument=dict(doc, languageId="rustv", text=text)))
        else:
            send("textDocument/didChange", dict(textDocument=doc, contentChanges=[dict(text=text)]))
        if expected is not None:
            before = text[:-2]  # before the trailing space and closing brace
            position = dict(line=before.count("\n"), character=len(before.rsplit("\n", 1)[1]))
            ident = version + 2
            send("textDocument/completion", dict(textDocument=dict(uri=uri), position=position), id=ident)
            item = receive(lambda reply: reply.get("id") == ident)
            timings[kind].append((perf_counter() - start) * 1000)
            assert expected in {row["label"] for row in item["result"]}, (expected, item)
            return
        item = receive(lambda x: x.get("method") == "textDocument/publishDiagnostics"
                       and x["params"]["uri"] == uri and x["params"].get("version") == version)
        timings[kind].append((perf_counter() - start) * 1000)
        errors = item["params"]["diagnostics"]
        if kind == "error":
            assert len(errors) == 1 and "expected `int`" in errors[0]["message"], item
        else:
            assert not errors, item

    Thread(target=read, daemon=True).start()
    try:
        if not frontend:
            send("initialize", dict(rootUri=entry.parent.as_uri(), capabilities={}), id=1)
            assert "result" in receive(lambda m: m.get("id") == 1)
            send("initialized", {})
        if args.completions:
            header = "use std http;\n" + "".join(
                f"fn action{i}(text s) -> text {{ s }}\n" for i in range(args.functions))
            header += "\nfn f(list<http.Request> requests){ let count="
            change("open", header + "0; requests[0]. }", "query")
            for i in range(1, rounds + 1):
                for kind, (prefix, expected) in prompts.items():
                    change(kind, header + f"{i}; {prefix} }}", expected)
        elif args.definitions:
            element = "Element"
            change("open", definition_edit(1, element))
            for i in range(rounds):
                size = i % 8 + 2
                change("constant", definition_edit(size, element))
                element = "int" if element == "Element" else "Element"
                change("alias", definition_edit(size, element))
        else:
            source = entry.read_text(encoding="utf-8")
            change("open", source)
            for i in range(rounds):
                change("edit", source.replace("(1)", f"({i + 2})"))
                change("error", source.replace("(1)", '("bad")'))
                change("repair", source.replace("(1)", f"({i + 99})"))
            for i in range(rounds):
                change("signature", source + f"fn another_{i}() {{}}\n")
        if not frontend:
            send("shutdown", id=2)
            assert receive(lambda m: m.get("id") == 2).get("result") is None
            send("exit")
        proc.stdin.close()
        assert proc.wait(timeout=10) == 0
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
    return timings


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compilers", nargs="*", type=Path)
    parser.add_argument("--emit-stream", choices=("edit", "signature", "constant", "alias"),
                        help="write snapshots for lsp --check-stream to stdout without starting a compiler")
    parser.add_argument("--files", type=int, help="project files (default 12, or 1 for completions)")
    parser.add_argument("--functions", type=int, default=16, help="functions per library file or before the completion site")
    parser.add_argument("--completions", action="store_true", help="request suggestions immediately after each edit")
    parser.add_argument("--rounds", type=int, default=10)
    parser.add_argument("--frontend", action="store_true", help="measure the frontend alone with no debounce")
    parser.add_argument("--definitions", action="store_true", help="edit constants and aliases used by a fixed array")
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    if args.files is None:
        args.files = 1 if args.completions else 12
    if args.completions and (args.emit_stream or args.definitions or args.frontend):
        parser.error("--completions uses the interactive LSP workload")
    if args.emit_stream:
        if args.compilers or args.json or args.frontend or args.definitions:
            parser.error("--emit-stream takes a workload and sizes only")
        if min(args.files, args.functions) < 1 or args.rounds < 0:
            parser.error("choose a positive file and function count and nonnegative rounds")
        for request in replay(args.emit_stream, args.files, args.functions, args.rounds):
            sys.stdout.buffer.write(request)
        return
    if not args.compilers:
        parser.error("supply a compiler or use --emit-stream")
    minimum = 1 if args.completions else 2
    if args.files < minimum or args.rounds < 1 or args.functions < 1:
        parser.error(f"choose at least {minimum} file(s), one function and one round")
    with TemporaryDirectory(prefix="RustV edits ") as tmp:
        entry = project(Path(tmp).resolve(), args.files, args.functions)
        for compiler in args.compilers:
            result = trial(compiler.resolve(), entry, args)
            if args.json:
                report = dict(compiler=str(compiler), files=args.files, functions=args.functions,
                              frontend=args.frontend, definitions=args.definitions, milliseconds=result)
                if args.completions:
                    report["completions"] = True
                print(json.dumps(report), flush=True)
            else:
                mode = "frontend only" if args.frontend else "includes editor debounce"
                if args.completions:
                    mode = "edit to completion"
                files = "1 file" if args.files == 1 else f"{args.files} files"
                print(f"{compiler} • {files} • {args.rounds} rounds • {mode}")
                for name, samples in result.items():
                    p95 = sorted(samples)[ceil(len(samples) * 0.95) - 1]
                    print(f"{name:12s} {median(samples):8.1f} ms median {p95:8.1f} ms p95 "
                          f"{max(samples):8.1f} ms maximum", flush=True)


if __name__ == "__main__":
    main()
