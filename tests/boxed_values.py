# SPDX-License-Identifier: GPL-3.0-only
"""Recursive boxes, copy semantics and the prelude's explicit type arguments."""
import json
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, program, run


def check(code, error=None):
    source.write_text(code, encoding="utf-8")
    answers = []
    for stage in STAGES:
        result = subprocess.run([stage, "check", "--lib", "--fast", "--json", source], timeout=30,
                                env=dict(os.environ, PATH=""), capture_output=True, text=True)
        data = json.loads(result.stdout)
        assert result.returncode == int(bool(error)), (stage, code, result)
        if error:
            assert error in data["diagnostics"][0]["message"], (stage, code, data)
        answers.append(data)
    assert all(item == answers[0] for item in answers), answers
    return answers[0]


def calls():
    # Exercise each declared parameter in the original order. Use different
    # key and payload types to catch a swapped K and V or a swapped T and E.
    types = {"T": "int", "K": "text", "V": "int", "E": "bool", "N": "4"}
    values = {"bool": "true", "int": "0", "T": "1", "K": '"key"', "E": "false",
              "array<T, N>": "array[1, 2, 3, 4]", "list<T>": "[1]", "set<T>": "values", "map<K, V>": "lookup",
              "option<T>": "some(1)", "option<int>": "none()", "result<T, E>": "ok(4)",
              "box<T>": "box(1)", "fn(T) -> K": "|n| int_text(n)", "fn(T, T) -> bool": "|a,b| a < b"}
    for row in (ROOT / "bootstrap/standard.api").read_text().splitlines():
        if row.startswith("core\t"):
            _, name, params, *rest = row.split("\t")
            if params.startswith("<"):
                slots = [types[t.split(":")[0]] for t in params[1:-1].split(",")]
                args = [values[t] for t in rest[1:]]
                yield f"    let _ = {name}::<{', '.join(slots)}>({', '.join(args)});"


with TemporaryDirectory(prefix="RustV boxes ") as folder:
    work = Path(folder)
    source = work / "main.rv"
    example = ROOT / "tests/boxed_values.rv"
    formatted = set()
    for stage in STAGES:
        types = json.loads(subprocess.check_output([stage, "types", "--json", example]))
        info = {item["name"]: item["type"] for item in types["bindings"]}
        assert info["left"] == "box<Expr<int>>" and info["nested"] == "box<option<box<text>>>"
        assert info["inner"] == "box<text>" and info["changed"] == "list<int>"
        formatted.add(subprocess.check_output([stage, "fmt", "--stdout", example], text=True))
    rendered, = formatted
    assert "option<box<Link>>" in rendered and "box<Expr<T>>" in rendered, rendered
    check(rendered)

    for code, error in [
        ("fn bad(){ unbox(1); }", "expected `box<_>`, found `int`"),
        ("fn bad(){ let n: box<text> = box(4); }", "expected `text`, found `int`"),
        ("fn bad(){ box::<text>(3); }", "expected `text`, found `int`"),
        ("fn bad(){ unbox::<text>(box(3)); }", "expected `text`, found `int`"),
        ("fn bad(){ box(1, 2); }", "box expects 1 argument"),
        ("fn bad(){ unbox(); }", "unbox expects 1 argument"),
        ("fn bad(){ unbox::<int, int>(box(1)); }", "unbox expects 1 type argument"),
        ("fn bad(box value){}", "box expects 1 type argument"),
        ("fn ordered<T:ord>(T v){} fn bad(){ ordered(box(3.5)); }", "totally ordered type"),
        ("struct box(int v);", "reserved type name box"),
        ("enum option { Empty }", "reserved type name option"),
        ("type box = int;", "reserved type alias box"),
        ("use std csv; csv struct Row(box<int> id);", "must be a scalar"),
        ("fn bad(){ let x = some(2); let y = x.value; }", "option has no field value"),
        ("enum State { Done } fn bad(State x) { let v=x.data; }", "State has no field data"),
        ("fn bad(){ let x = 1; let y = x.data; }", "int has no field data"),
        ("fn bad(){ list_first::<int,int>([]); }", "list_first expects 1 type argument"),
        ("fn bad(){ set_from::<f32>([]); }", "totally ordered type"),
        ("fn bad(){ list_contains::<fn(int)->int>([],|v| v); }", "comparable type"),
        ("fn bad(){ map_get::<int,text>(map<text,text>(),1); }", "expected `int`, found `text`"),
        ("fn box(int v)->int {v} fn bad(){ box::<int>(3); }", "box expects 0 type arguments"),
    ]:
        check(code, error)
    issue = check("struct Row(int n); fn bad() { let x = box(Row(1)); let k = x.n; }",
                  "type box has no field n")["diagnostics"][0]
    assert "unbox" in issue["help"][0], issue
    check("struct T(box<T> item);")
    check("fn box(int n)->int { n } fn test()->int { box(3) }")
    probes = list(calls())
    assert len(probes) >= 38
    check("""fn main() -> result<unit> {
    let values = set_from([1, 2, 3]);
    let mut lookup = map<text,int>();
    put(lookup, "key", 42);
""" + "\n".join(probes) + """
    if map_get::<text, _>(lookup, "key") != some(42) { return err("key order"); }
    ok(())
}
""")
    program(work, source, "")
    program(work, example, "28 hello!\n")
    for stage in STAGES:
        output = run(work, ROOT / "tests/boxed_json.rv", stage)
        assert output == '{"value":1,"next":{"value":2,"next":null}}\n', output
    run_reference(STAGES[-1], work, "core", {"Store one recursive child": "green to blue\n"})
print(f"Recursive boxes, type reports, JSON, value semantics and {len(probes)} generic built-ins passed")
