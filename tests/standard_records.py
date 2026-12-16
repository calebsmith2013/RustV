# SPDX-License-Identifier: GPL-3.0-only
"""Read real record metadata through the standalone frontend, with no installed SDK."""
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from catalog_types import PARAMETER, specialize
from module_examples import ROOT, STAGES


def invoke(driver, path, source, *expected):
    path.write_text(source, encoding="utf-8")
    proc = subprocess.run([driver, "check", "--fast", "--lib", path], env=dict(os.environ, PATH=""),
                          text=True, capture_output=True, timeout=40)
    if not expected:
        assert proc.returncode == 0, proc.stderr
    else:
        assert proc.returncode == 1 and "panicked" not in proc.stderr, proc
        for fragment in expected:
            assert fragment in proc.stderr, (fragment, proc.stderr[:1200])
    return proc.stderr


def inventory(driver, path):
    modules = set(subprocess.check_output([driver, "--modules"], text=True).splitlines())
    imports = set()
    cases = []
    for line in (ROOT / "bootstrap/records.api").read_text().splitlines():
        if not line.startswith("record\t"):
            continue
        _, name, *fields = line.split("\t")
        module, _, _ = name.rpartition(".")
        if module == "lantern":
            imports.add("use lantern;")
        elif module in modules:
            imports.add(f"use std {module};")
        elif module:
            continue  # The SDK and engine have separate host checks.
        params = list(dict.fromkeys(PARAMETER.findall(" ".join(fields))))
        if params:
            name += "<" + ", ".join(specialize(module, p) for p in params) + ">"
        cases.append((name, fields))
    assert len(cases) > 100
    prelude = "\n".join(sorted(imports)) + "\n"
    lines = [prelude]
    for i, (name, fields) in enumerate(cases):
        lines.append(f"fn fields_{i}({name} item) {{")
        for j, field in enumerate(fields):
            label = field.rsplit(" ", 1)[1]
            lines.append(f"    let value_{j} = item.{label};")
        lines.append("}")
    invoke(driver, path, "\n".join(lines))
    for offset in range(0, len(cases), 32):
        batch = cases[offset:offset+32]
        body = "\n".join(f"fn typo_{i}({name} item) {{ let x = item.unknown_field_{i}; }}"
                         for i, (name, _) in enumerate(batch))
        invoke(driver, path, prelude + body, *(f"unknown field unknown_field_{i}\n" for i in range(len(batch))))
    return len(cases), sum(len(fields) for _, fields in cases)


with TemporaryDirectory(prefix="RustV standard fields ") as tmp:
    src = Path(tmp) / "fields.rv"
    for stage in STAGES:
        records, fields = inventory(stage, src)
        invoke(stage, src, """use std http as h;
use std collections as c;
use std grid as board;
use std graph;
use lantern;
fn keep<T>(T x) -> T { x }
fn invalid(h.Response response, Space disk, board.Grid<text> cells, graph.Routes<int> paths, lantern.Tile<int> tile) {
    let status: text = response.status;
    let problem = response.stauts;
    let amount: bool = disk.blocks;
    let bad: int = cells.cells[0];
    let wrong: text = keep(paths).order[0];
    let x: text = tile.origin.x;
    let v: bool = c.Stack(["abc"]).items[0];
    let w: int = c.multimap([(3, "tea")]).groups;
    let node: bool = tile.value;
}""", "expected `text`, found `int`", "did you mean `status`?", "expected `bool`, found `int`",
               "expected `int`, found `text`", "expected `text`, found `f32`", "expected `bool`, found `text`",
               "expected `int`, found `map<int, list<text>>`")
        invoke(stage, src, """use std collections;
use std matrix;
use std iter as stream;
fn invalid(matrix.LU lu, stream.Iter<int> seq, collections.Job<bool> job) {
    let a: bool = lu.combined.data[0];
    let b: text = job.rest.groups;
    let c: text = seq.next();
}""", "expected `bool`, found `f64`", "found `map<int, collections.Deque<bool>>`",
               "found `option<(int, iter.Iter<int>)>`")
        invoke(stage, src, """use std iter as it;
use std collections as c;
use std graph;
fn unchecked<T>(list<T> values) { let source = it.from_list(values); }
fn sorted<K>(list<(K, K)> links) { let g = graph.directed(links); }
fn wrong() { let bad = c.multimap([(0.1, 3)]); }
""", "declare `T: send`", "declare `K: ord`", "expected a totally ordered type, found `f32`")
        # Private handle layouts must not erase their enclosing function,
        # result, list or generic payload from the source checker.
        diagnostics = invoke(stage, src, """use std io as input;
use std task;
use std json;
use std hash;
fn bad(input.Writer output, task.Receiver<text> receiver, input.Reader reader, hash.Blake3 digest) -> result<unit> {
    input.read_chunk(output, 8)?;
    input.write(reader, b"bad")?;
    let x: option<int> = task.receive(receiver);
    let y: int = input.open(path("file"))?;
    let z: int = hash.read(digest, output)?;
    let r: input.Reader = input.with_reader(path("file"), |source| ok(output))?;
    let s: json.Stream = json.stream("1");
    let t: json.Value = s;
    ok(())
}""", "expected `io.Reader`, found `io.Writer`", "expected `io.Writer`, found `io.Reader`",
               "expected `int`, found `text`", "expected `int`, found `io.Reader`",
               "expected `int`, found `hash.Blake3`", "expected `json.Value`, found `json.Stream`")
        assert diagnostics.count("error[E0308]") == 8, diagnostics
        invoke(stage, src, """use std io;
use std task;
fn read(io.Reader input, task.Receiver<text> incoming) -> result<option<text>> {
    let next: option<text> = task.receive(incoming);
    if is_some(next) { return ok(next); }
    io.next_line_bounded(input, 20)
}
fn apply() -> result<option<text>> {
    io.with_reader(path("data"), |reader| io.next_line(reader))
}""")
print(f"Read {fields} fields and diagnosed invalid fields on {records} core, standard and Lantern records")
