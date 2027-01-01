# SPDX-License-Identifier: GPL-3.0-only
"""Drive the real RustV language server through its stdio transport."""
from pathlib import Path
from queue import Queue
from threading import Thread
import argparse
import json
import os
import re
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[2]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("driver", nargs="?", type=Path, default=root / "build/rustv")
parser.add_argument("--catalog", action="store_true", help="compare all completions with the source exports")
parser.add_argument("--web", action="store_true", help="replay member and enum lookups in the web examples")
parser.add_argument("--typing", action="store_true", help="remove each web member and retype its prefix, reporting menu ranks")
parser.add_argument("--target-only", action="store_true", help="verify target warnings and imports without the full editor suite")
cli = parser.parse_args()
driver = cli.driver.resolve()


def position(text, word, n=0):
    prefix = text[:text.index(word) + n]
    return dict(line=prefix.count("\n"), character=len(prefix.split("\n")[-1].encode("utf-16-le")) // 2)


def web_members():
    """Replay ordinary member expressions outside comments and quoted strings.

    This is a sample of positions from the bundled web examples. The focused
    fixtures also cover incomplete names, interpolation and shadowed bindings.
    """
    pattern = re.compile(r'"(?:[^"\\]|\\.)*"|//[^\n]*|/\*[\s\S]*?\*/|'
                         r'(?<=[\w)\]}?])(?:\.|::)([A-Za-z_]\w*)')
    for path in sorted((root / "examples/web").glob("*.rv")):
        source = path.read_text(encoding="utf-8")
        hits = []
        for match in pattern.finditer(source):
            if name := match[1]:
                before = source[:match.start(1)]
                pos = dict(line=before.count("\n"), character=len(before.rsplit("\n", 1)[-1].encode("utf-16-le")) // 2)
                hits.append((name, pos, match.start(1)))
        yield path.name, source, hits


def check_catalog(complete):
    """Exercise each module and record over stdio, including calls with the same name as a type."""
    sys.path.insert(0, str(root / "tools"))
    from docs_api import collect, import_line

    records, modules = {}, {}
    api = collect(records=records)
    types = {}
    for line in (root / "bootstrap/library_types.api").read_text(encoding="utf-8").splitlines():
        if not line or line.startswith("#"):
            continue
        group, name, params, *comparison = line.split("\t")
        args = "" if params == "-" else "<" + params.replace(",", ", ").replace(":", ": ").replace("=", " = ") + ">"
        prefix = "ord " if comparison == ["ord"] else ""
        types.setdefault(group, {})[name] = f"{prefix}{group}.{name}{args}"
    for group, entries in types.items():
        statement = import_line(group, "")
        found = complete(f"{statement}\nfn consume(list<{group}.completion_point> value) {{}}")
        for name, signature in entries.items():
            item = found.get(name, {})
            assert item.get("kind") == 25 and item.get("detail") == signature, (signature, item)
    for entry in api:
        group, _, name = entry["name"].rpartition(".")
        params = ", ".join(f"{ty} {key}" for ty, key in zip(entry["types"], entry["args"], strict=True))
        call = f"{entry['name']}({params})"
        if entry.get("awaitRust"):
            call = f"await_rust({call})"
        modules.setdefault(group, {})[name] = f"{call} -> {entry['returns']}"
    for group, calls in modules.items():
        statement = import_line(group, "") if group else ""
        prefix = group + "." if group else ""
        found = complete(f"{statement}\nfn main() {{ {prefix}completion_point(); }}")
        for name, signature in calls.items():
            assert found.get(name, {}).get("detail") == signature, (signature, found.get(name))
    for name, fields in records.items():
        group, _, _ = name.rpartition(".")
        statement = import_line(group, "") if group else ""
        found = complete(f"{statement}\nfn main() {{ let value: {name} = stub(); value.completion_point; }}")
        for field in fields:
            key = field.rsplit(" ", 1)[-1]
            assert found.get(key, {}).get("detail") == field, (name, field, found.get(key))
            assert found[key]["data"]["rustvSdkOwner"] == name, (name, field, found[key])
    choices = 0
    for row in (root / "bootstrap/lsp/catalog.api").read_text(encoding="utf-8").splitlines():
        if not row.startswith("enum\t"):
            continue
        _, owner, *values = row.split("\t")
        group = owner.partition(".")[0]
        statement = import_line(group, "")
        found = complete(f"{statement}\nfn main() {{ {owner}::completion_point }}")
        assert set(found) == set(values), (owner, values, found)
        for value in values:
            item = found[value]
            assert item["kind"] == 20 and item["detail"] == f"{owner}::{value}", (owner, item)
            assert item["data"]["rustvSdkOwner"] == owner
        qualified = f"{statement}\nfn main() {{ {owner}.completion_point }}"
        dotted = complete(qualified)
        assert set(dotted) == set(values), (owner, dotted)
        start = position(qualified, ".completion_point")
        end = position(qualified, "completion_point")
        for value, item in dotted.items():
            assert item["kind"] == 20 and item["data"]["rustvSdkOwner"] == owner
            assert item["textEdit"] == dict(range=dict(start=start, end=end), newText="::" + value), item
        choices += len(values)
    print(f"Verified {len(api)} call signatures, {sum(map(len, types.values()))} library types, "
          f"{choices} enum choices and {sum(map(len, records.values()))} record fields over stdio")


def check_receivers(complete):
    """Exercise unsaved and incomplete expressions with the production SDK catalog."""
    def at(source):
        return complete(source.replace("@", "completion_point"))

    assert set(at("use std webapp; fn f(){ webapp.Q@ }")) == {"query"}
    web = "use std webapp as site; "
    assert at(web + "fn f(){site.Sta@}")["Status"]["kind"] == 13
    annotation = at(web + "fn f(site.StA@ value){}")["Status"]
    assert annotation["kind"] == 25 and "additionalTextEdits" not in annotation, annotation
    missing = at("fn f(webapp.StA@ value){}")["Status"]
    assert missing["kind"] == 25 and "use std webapp;" in missing["additionalTextEdits"][0]["newText"], missing
    assert at(web + "impl site.StA@")["Status"]["kind"] == 25
    assert not at(web + "trait Show: site.StA@")
    assert set(at(web + "fn f(){site.Status::nO@}")) == {"NotFound"}
    source = web + 'fn f(){ print("🌙"); site.Status.nOt@ }'
    item = at(source)["NotFound"]
    assert item["filterText"] == ".NotFound" and item["data"]["rustvSdkOwner"] == "webapp.Status"
    assert item["textEdit"] == dict(range=dict(start=position(source, ".nOt"), end=position(source, "@")),
                                    newText="::NotFound")
    assert set(at(web + "type Code=site.Status; fn f(){Code.f@}")) == {"Found"}
    assert set(at("enum Day{Sun,Mon} fn f(){Day.@}")) == {"Sun", "Mon"}
    assert set(at("enum Day<T>{Sun(T),Mon} fn f(){Day::<int>.S@}")) == {"Sun"}
    assert set(at("enum Day<T>{Sun(T),Mon} fn f(){Day::<list<int>>.m@}")) == {"Mon"}
    assert not at("enum Day<T>{Sun(T),Mon} fn f(){Day<int>.S@}")
    for selector in ("Day.other.", "Day.other::", "Day.other::<int>.", "Day::Sun.", "Day::Sun::"):
        assert not at("enum Day{Sun,Mon} enum Sun{Heat} fn f(){" + selector + "@}"), selector
    for part in ("let site=0; site.Status.", "let it=site.Status::Found; it.", "obj.site.Status.",
                 "site.Status. ", "site.Status..", 'print("site.Status.', "// site.Status."):
        assert not at(web + "fn f(int obj){" + part + "@}"), part
    assert not at(web + "fn code()->site.Status{site.Status::Found} fn f(){code.@}")
    assert set(at(web + "type ResultCode=site.Status; fn f(){ResultCode::@}")) == {
        "Found", "NotFound", "MethodNotAllowed", "Options"
    }
    assert not at(web + "fn f(){let site=0;site.Status::@}")
    assert not at(web + "fn f(){site.Route::@}")
    assert not at(web + "fn f(int obj){obj.site.Status::@}")
    assert set(at(web + "enum Status { Mine } fn f(){Status::@}")) == {"Mine"}
    auto = at("fn f(){webapp.Loc@}")["Location"]
    assert auto["kind"] == 13 and "use std webapp;" in auto["additionalTextEdits"][0]["newText"]
    module = at("// title\r\nfn f(){ let w = Webap@ }")["webapp"]
    assert module["kind"] == 9 and module["additionalTextEdits"] == [
        dict(range=dict(start=dict(line=1, character=0), end=dict(line=1, character=0)),
             newText="use std webapp;\r\n")], module
    shadow = at("fn f(){ let webapp=0; let w = webap@ }")["webapp"]
    assert shadow["kind"] == 6 and "additionalTextEdits" not in shadow, shadow
    assert "trim" in at("use std text; fn f(){ text.TR@ }")
    assert "trim" in at('use std text; fn f(){ print(f"Title {text.tr@}"); }')
    for source in ['print("text.tr@");', 'print("text.tr@', '// text.@', 'print(f"Title {name} text.tr@");']:
        assert not at("use std text; fn f(){ " + source), source
    assert "trim" in at("use std text; fn f(){ // note\n text.tr@ }")

    source = 'fn f(){ print("🌙"); let value = int.pa@ }'
    item = at(source)["parse_int"]
    assert item["textEdit"] == {"range": {"start": position(source, "int.pa"),
                                           "end": position(source, "@")}, "newText": "parse_int"}, item
    assert list(at("fn f(){ int.@ }"))[:3] == ["parse_int", "to_int", "int_text"]
    assert at("fn f(){ int.tE@ }")["int_text"]["filterText"] == "int.text"
    assert "list_get" in at("fn f(){ list.ge@ }")
    for source in ["fn f(){ let int=3; int.@ }", "fn f(){ let x: int.@ }",
                   "fn f(){ value.int.@ }", "fn parse_int() {} fn f(){ int.pa@ }",
                   "use std math as int; fn f(){ int.pa@ }"]:
        assert "parse_int" not in at(source), source

    # Exercise the same open document across function boundaries. A
    # changed body must see the latest declarations above and below it,
    # even when the edit has the same byte count or breaks tokenization.
    top = "struct A(int left); struct B(int right); fn select(A x) -> A {x}\n"
    mid = "pub fn first(A a) -> A { select(a) }\n"
    last = "fn check(A a) { let row = first(a); row.@ }"
    assert set(at(top + mid + last)) == {"left"}
    assert set(at(top + mid + last.replace("first(a)", "B(0)"))) == {"right"}
    assert not at(top + mid + 'fn check() { print("row.@')
    assert set(at(top + mid + last)) == {"left"}
    assert set(at(top + mid.replace("-> A", "-> B") + last)) == {"right"}
    assert set(at(top + mid + last.replace("first(a)", "below()") + " fn below()->B {B(1)}")) == {"right"}
    assert set(at(top + mid + last.replace("first(a)", "below()") + " fn below()->A {A(1)}")) == {"left"}
    assert set(at(top.replace("left", "size") + mid + last)) == {"size"}
    with_alias = top + mid + last.replace("row.@", "extra.tr@")
    assert "trim" in at(with_alias + " use std text as extra;")
    assert "trim" not in at(with_alias)
    assert set(at(top + mid + last)) == {"left"}

    record = "struct Row(int count); "
    for source in ["fn f(Row r) { (r).@ }", "fn f(list<Row> rows) { rows[0].@ }",
                   "fn f(array<Row,4> rows) { rows[0].@ }", "fn f(option<Row> r) { r?.@ }",
                   "fn f(list<Row> rows) { let first=rows[0]; first.@ }",
                   "fn f(list<Row> rows) { let first=list_first(rows)?; first.@ }",
                   "fn f(Row row){ let rows=[row]; rows[0].@ }",
                   "fn f(){ let rows=[Row(1),Row(2)]; rows[0].@ }",
                   "fn f(Row row){ let value=some(row); value?.@ }",
                   "fn f(Row row){ let saved=box(row); unbox(saved).@ }",
                   'fn f(map<text,Row> rows){ map_get(rows,"test")?.@ }',
                   'fn f(map<text,Row> rows){ for row in map_values(rows){ row.@ } }',
                   "fn f(option<Row> r){ option_ok_or(r,0)?.@ }",
                   "fn f(result<option<Row>> r){ if let ok(some(row))=r { row.@ } }",
                   "fn f(option<Row> r){ match r {some(row) {row.@} none() {} } }",
                   "fn f(result<int,Row> r){ match r {ok(v) {} err(row) {row.@} } }",
                   "fn f(result<option<Row>> r){ match r {err(e) {} ok(some(row)) {row.@} _ {} } }",
                   "fn f(option<Row> r){ if let some(row)=r { row.@ } }",
                   "fn f(result<Row> r){ let ok(row)=r else{return;}; row.@ }",
                   "fn f(list<option<Row>> rows){for let some(row) in rows { row.@ }}",
                   "fn f(list<Row> rows) { for row in rows { row.@ } }",
                   "fn f(list<Row> rows) { for i,row in rows { row.@ } }",
                   "fn f(list<Row> rows) { [for row in rows if row.@ {row}] }",
                   "struct Batch(list<Row> data); fn f(Batch b){ b.data[0].@ }",
                   "type Batch = result<list<Row>>; fn f(Batch b){ b?[0].@ }",
                   "fn make()->result<Row>{loop{}} fn f(){let r=make()?; r.@ }",
                   "fn make()->result<list<Row>>{loop{}} fn f(){make()?[0].@ }",
                   "impl Row { fn next(self)->result<Self>{loop{}} } fn f(Row r){r.next()?.@ }"]:
        assert at(record + source).get("count", {}).get("kind") == 5, source
    for source in ["fn f(Row r){ r?.@ }", "fn f(list<Row> rows){ rows[0..1].@ }",
                   "fn f(result<Row> r){ r.@ }", "fn f(option<Row> r){ if let ok(row)=r { row.@ } }",
                   "fn list_get(list<Row> rows,int i)->option<int>{none()} fn f(list<Row> rows){list_get(rows,0)?.@}",
                   "fn f(option<Row> r){ r[0].@ }",
                   "fn f(result<Row> r){ match r {ok(row) {} err(row) {row.@} } }",
                   "fn f(option<Row> r){ match r {some(row) {} none() {row.@} } }",
                   "fn f(map<Row,text> rows) {map_get(rows,0)?.@}",
                   "fn f(Row r){ (1,r).@ }", "fn make()->result<Row>{loop{}} fn f(){make().@ }"]:
        assert "count" not in at(record + source), source

    for source in ["fn f((Row,int) pair) { pair.0.@ }",
                   "fn f((Row,int) pair) { let (r,_) = pair; r.@ }",
                   "fn f(Row r){let pair=(1,r); pair.1.@}",
                   "fn f(Row r){let (n,x)=(1,r); x.@}",
                   "fn f(Row r){let p=([r],[1]); p.0[0].@}",
                   "fn f(Row r){(1,(r,false)).1.0.@}",
                   "fn f(option<(int,Row)> pair){ if let some((n,r))=pair {r.@} }",
                   "fn f(list<(int,Row)> rows){for (n,row) in rows { row.@ }}",
                   "fn f(list<(int,Row)> rows){for i,(n,row) in rows { row.@ }}",
                   "fn make()->(int,Row){ loop{} } fn f(){make().1.@}"]:
        assert set(at(record + source)) == {"count"}, source
    for source in ["fn f((Row,int) pair){pair.1.@}", "fn f((Row,int) pair){pair.2.@}",
                   "fn f(Row r){ let (_,n)=(r,2); n.@ }", "fn f(Row r){r.0.@}",
                   "fn f((Row,int) pair){let (a,b)=pair; b.@}"]:
        assert "count" not in at(record + source), source

    callbacks = "use std seq as s; use std option as opt; use std result as res; " + record
    for source in ["fn f(list<Row> rows){s.map(rows,|r|r.@)}",
                   "fn f(list<Row> rows){s.map(rows,|r|r.@",
                   "fn f(list<Row> rows){let xs=s.filter(rows,|r|true); xs[0].@}",
                   "fn f(list<Row> rows){let r=s.find(rows,|r|true)?; r.@}",
                   "fn f(list<Row> rows){s.enumerate(rows)[0].1.@}",
                   "fn f(list<Row> rows){for (i,r) in s.enumerate(rows) {r.@}}",
                   "fn f(list<Row> rows){s.zip([1,2],rows)[0].1.@}",
                   "fn f(list<Row> rows){s.zip_exact(rows,[1,2])?[0].0.@}",
                   "fn f(list<Row> rows){s.map(s.filter(rows,|r|true),|r|r.@)}",
                   "fn f(list<list<Row>> rows){s.flatten(rows)[0].@}",
                   "fn f(list<Row> rows){s.chunks(rows,2)?[0][0].@}",
                   "fn f(list<option<Row>> rows){s.find(rows,|r|true)??.@}",
                   "fn f(option<Row> r){opt.filter(r,|x|true)?.@}",
                   "fn f(list<Row> r){s.map(r,|r|r.@)}",
                   "fn f(list<Row> rows){s.map::<Row,int>(rows,|row|row.@)}",
                   "fn f(list<Row> rows){s.filter(rows,|row| {row.@})}",
                   "fn f(list<Row> rows){s.map_indexed(rows,|i,row| row.@)}",
                   "fn f(list<Row> rows){s.fold(rows,0,|n,row|row.@)}",
                   "fn f(list<int> xs,Row r){s.fold(xs,r,|acc,n|acc.@)}",
                   "fn f(list<Row> rows){s.zip_with([1,2],rows,|n,row|row.@)}",
                   "fn f(list<Row> rows){s.zip_with(rows,[1,2],|row,n|row.@)}",
                   "fn f(list<Row> rows){s.try_map(rows,|r| { let x=r; x.@ })}",
                   "fn f(list<(Row,int)> rows){s.map(rows,|r|r.0.@)}",
                   "fn f(list<list<Row>> rows){s.map(rows,|rs|s.map(rs,|r|r.@))}",
                   "fn f(option<Row> row){opt.map(row,|r|r.@)}",
                   "fn f(result<Row> row){res.and_then(row,|r|r.@)}",
                   "fn f(result<int,Row> r){res.map_err(r,|e|e.@)}",
                   "fn f(result<int,Row> r){res.fold(r,|n|n,|e|e.@)}",
                   "fn f(list<Row> rows){sorted_by(rows,|row|row.@)}"]:
        assert set(at(callbacks + source)) == {"count"}, source
    for source in ["fn f(list<Row> rows){s.map_indexed(rows,|i,row|i.@)}",
                   "fn f(list<Row> rows){s.map(rows,|r,x|x.@)}",
                   "fn f(list<Row> rows){s.map(rows,|r|1)[0].@}",
                   "fn f(list<Row> rows){s.filter(rows,|r|true).@}",
                   "fn f(list<Row> rows){s.find(rows,|r|true).@}",
                   "fn f(list<Row> rows){s.enumerate(rows)[0].0.@}",
                   "fn f(list<Row> rows){s.zip([1,2],rows)[0].0.@}",
                   "fn f(list<Row> rows){let s=0; s.filter(rows,|r|true)[0].@}",
                   "fn f(list<Row> rows){s.map(rows,|r|{let r=0; r.@})}",
                   "fn f(list<Row> rows){s.map(rows,|r|true); r.@}",
                   "fn f(list<Row> rows){let s=0; s.map(rows,|r|r.@)}",
                   "fn f(list<Row> rows){s.zip_with(rows,[1,2],|row,n|n.@)}",
                   "fn f(list<Row> rows){s.map(rows,|r|r[0].@)}",
                   "fn f(result<int,Row> row){res.map(row,|r|r.@)}",
                   "fn f(list<Row> rows){s.map(extra:rows,|r|r.@)}",
                   "fn f(list<Row> rows){s.missing(rows,|r|r.@)}"]:
        assert "count" not in at(callbacks + source), source
    for source in ["use std seq; fn f(list<h.Request> rows){seq.map(rows,|req|req.@)}",
                   "use std seq; fn f(list<h.Request> rows){seq.find(rows,|r|true)?.@}",
                   "fn f(h.Listener server){h.serve(server,1,|req|req.@)}",
                   "fn f(h.Listener server){h.serve(server,1,|req|req.@",
                   "fn f(h.Listener server){h.serve(server,1,|req|{let copy=req; copy.@})}",
                   "fn f(h.Request req){ let other=req; other.@ }",
                   "fn f((text,h.Request) pair){ pair.1.@ }",
                   "fn f((text,h.Request) pair){ let (_,req)=pair; req.@ }",
                   "fn f(list<(h.Request,int)> rows){for (req,_) in rows {req.@}}",
                   "fn f(list<h.Request> reqs){ let copy=reqs; let req=copy[0]; req.@ }",
                   "fn f(list<h.Request> reqs){ for req in reqs { req.@ } }",
                   "fn f(option<h.Request> req){ req?.@ }",
                   "fn f(list<h.Request> reqs){let req=list_get(reqs,0)?; req.@}",
                   "fn f(result<h.Request> r){if let ok(req)=r {req.@}}",
                   "fn f(map<int,h.Request> rows){map_get(rows,1)?.@}",
                   "fn f(option<h.Request> r){match r {none() {} some(req) {req.@}}}",
                   "fn make()->result<h.Request>{loop{}} fn f(){ make()?.@ }",
                   "struct Row(h.Request request); fn f(Row row){ row.request.@ }",
                   "type Request = h.Request; fn f(Request req){ req.@ }"]:
        assert {"path", "body", "query", "method"} <= at("use std http as h; " + source).keys(), source
    assert not at("use std http; fn f(http.Request req){ let alias=req; { let alias=3; alias.@ } }")
    assert "count" in at("use std http; " + record + "fn f(Row http){ http.@ }")
    branches = record + "struct Other(int alternate); fn make(int x)->result<Row>{loop{}} "
    for choice in ["if a {make(0)?} else {make(make(1)?.count)?}",
                   "if a {x} else if b {y} else {make(2)?}",
                   "if a {let u=x;u} else {y}"]:
        assert set(at(branches+"fn f(Row x,Row y,bool a,bool b){let row="+choice+";row.@}")) == {"count"}, choice
    for choice in ["if a {x} else {z}", "if a {x} else {missing}", "if a {x;} else {x}",
                   "if a {x}", "if a {x} else {}", "if a {x} else {z + x}"]:
        assert not at(branches+"fn f(Row x,Other z,bool a){let row="+choice+";row.@}"), choice
    handles = "use std task as t; use std csv; use std json; " + record
    for source in ['fn f(t.Cache<Row> c){if let some(x)=t.cache_get(c,"k"){x.@}}',
                   'fn f(t.Cache<Row> c){let some(x)=t.cache_get(c,"k") else {return;};x.@}',
                   'fn f(){let c:t.Cache<Row>=t.cache(1);t.cache_get(c,"k")?.@}',
                   'type C=t.Cache<list<Row>>; fn f(C c){t.cache_peek(c,"k")?[0].@}',
                   'fn f(t.ReadSlot<Row> x){x.value?.@}',
                   'fn f(t.Slot<Row> state){let view=t.slot_read(state);let v=option_ok_or(view.value,0)?;v.@}',
                   'struct Bundle(t.Slot<Row> state); fn f(Bundle b){t.slot_read(b.state).value?.@}',
                   'fn f(text s){let rows=csv.decode::<Row>(s)?;for row in rows {row.@}}',
                   'fn f(text s){json.decode::<Row>(s)?.@}',
                   'fn f(text s){json.decode::<list<Row>>(s)?[0].@}']:
        assert set(at(handles + source)) == {"count"}, source
    for source in ['fn f(t.Cache<Row> c){t.cache_get(c,"k").@}',
                   'fn f(t.Slot<Row> c){t.cache_get(c,"k")?.@}',
                   'fn f(t.Cache<int> c){t.cache_get(c,"k")?.@}',
                   'fn f(t.Cache<Row,int> c){t.cache_get(c,"k")?.@}',
                   'fn f(t.ReadSlot<Row> x){x.revision.@}',
                   'fn f(t.ReadSlot<Row> x){x.value.@}',
                   'fn f(text s){csv.decode::<Row>(s)?.@}',
                   'fn f(text s){json.decode::<Row,int>(s)?.@}',
                   'fn f(text s){let json=0;json.decode::<Row>(s)?.@}']:
        assert not at(handles + source), source
    # The owner, not the spelling of a local binding, selects each SDK field.
    for source in ["fn f(upload.Batch b){b.pieces[0].part.@}",
                   "fn f(upload.Batch b){for p in b.pieces {let item=p.part;item.@}}",
                   "fn f(upload.Decoder d){let b=upload.feed(d,b\"\",true)?;b.pieces[1].part.@}",
                   "fn f(upload.Decoder d){let ok(b)=upload.feed(d,b\"\",true) else {return;};"
                   "for p in b.pieces {p.part.@}}",
                   "type B=upload.Batch; struct Row(B data); fn f(Row r){r.data.pieces[0].part.@}",
                   "fn make()->upload.Batch{loop{}} fn f(){make().pieces[0].part.@}",
                   "fn f(upload.Piece item, int part){item.part.@}"]:
        assert set(at("use std multipart as upload; " + source)) == {"name", "filename", "content_type", "data"}, source
    for source in ["fn f(upload.Batch b){b.pieces.@}",
                   "fn f(upload.Batch b){b.pieces.part.@}",
                   "fn f(upload.Batch b){b.pieces[0].part().@}",
                   "fn f(upload.Batch b,upload.Part part){b.unknown.part.@}",
                   "fn f(upload.Decoder d){upload.feed(d,b\"\",true).pieces[0].part.@}",
                   "fn f(upload.Decoder d){let upload=0;upload.feed(d,b\"\",true)?.pieces[0].part.@}"]:
        assert not at("use std multipart as upload; " + source), source
    assert set(at("use std webapp as w; fn f(w.Call call){call.args.@}")) == {"strings", "flags", "numbers"}
    events = "use std http; use std sse; fn f(http.Stream r, sse.Decoder d){"
    assert set(at(events+"while let some(b)=http.read_events(r,d,8)?{for e in b.events {e.@}}}")) == {
        "kind", "data", "id"
    }
    wrapped = "use std http; " + record + "struct Wrapper(Row request, Row http, int other); "
    assert set(at(wrapped + "fn f(http.Request request, Wrapper obj){ obj.request.@ }")) == {"count"}
    assert set(at(wrapped + "fn f(Wrapper obj){ obj.http.@ }")) == {"count"}
    assert not at(wrapped + "fn f(http.Request other, Wrapper obj){ obj.other.@ }")


def exercise(folder, *, manual=None, description="", target=None):
    main = folder / "main.rv"
    day = folder / "day.rv"
    night = folder / "night.rv"
    uri = main.as_uri()
    doc = dict(uri=uri)
    ident = 0
    src = """use local sunrise as day;
use local sunset as night;
use std seq as lists;

fn main(){
    let total=4;
    print("🦊");print(int_text(day.score(total)));
    print(int_text(night.score(2)));
    print(int_text(lists.map([1,2],day.score)[0]));
}
"""
    module = """module sunrise;

// Count each delivery twice.
pub fn score(int n) -> int {
    return n * bonus();
}

fn bonus() -> int { return 2; }
"""
    main.write_text(src, encoding="utf-8")
    day.write_text(module, encoding="utf-8")
    night.write_text(module.replace("sunrise", "sunset"), encoding="utf-8")
    (folder / "RustV.toml").write_text('[package]\nname = "editor"\n')
    inbox = Queue()
    pending = []
    env = os.environ.copy()
    if manual is not None:
        env["RUSTV_DOCS"] = str(manual)
    options = ["--for", target] if target else []
    proc = subprocess.Popen([driver, "lsp", "--stdio", *options], cwd=folder, env=env, stdin=subprocess.PIPE,
                            stdout=subprocess.PIPE, stderr=subprocess.PIPE)

    def reader():
        while line := proc.stdout.readline():
            assert line.startswith(b"Content-Length: "), line
            size = int(line.split(b":")[1])
            assert proc.stdout.readline() == b"\r\n"
            inbox.put(json.loads(proc.stdout.read(size)))
        inbox.put(None)

    Thread(target=reader, daemon=True).start()

    def packet(raw):
        proc.stdin.write(f"Content-Type: application/vscode-jsonrpc; charset=utf-8\r\ncontent-length: {len(raw)}\r\n\r\n".encode() + raw)
        proc.stdin.flush()

    def send(method, params=None, **fields):
        packet(json.dumps(dict(jsonrpc="2.0", method=method, params=params, **fields), ensure_ascii=False).encode())

    def wait(predicate):
        while True:
            for i, row in enumerate(pending):
                if predicate(row):
                    return pending.pop(i)
            row = inbox.get(timeout=25)
            assert row, (proc.poll(), proc.stderr.read().decode())
            assert row["jsonrpc"] == "2.0"
            pending.append(row)

    def ask(method, params=None, *, error=None):
        nonlocal ident
        ident += 1
        key = ident if ident % 2 else f"🧪-{ident}"
        send(method, params, id=key)
        row = wait(lambda r: r.get("id") == key)
        if error:
            assert row["error"]["code"] == error, row
            return
        assert "result" in row, row
        return row["result"]

    def feature(name, word="", n=0, **other):
        return ask("textDocument/" + name, dict(textDocument=doc, position=position(src, word, n), **other))

    def diagnostics(version, target=uri):
        return wait(lambda r: r.get("method") == "textDocument/publishDiagnostics" and
                    r["params"]["uri"] == target and r["params"].get("version") == version)["params"]["diagnostics"]

    def edit(version, text, **other):
        send("textDocument/didChange", dict(textDocument=dict(uri=uri, version=version),
                                           contentChanges=[dict(text=text, **other)]))

    def shutdown():
        assert ask("shutdown") is None
        send("exit")
        assert proc.wait(timeout=10) == 0, proc.stderr.read().decode()

    try:
        packet(b"{")
        assert wait(lambda r: r.get("id") is None)["error"]["code"] == -32700
        ask("textDocument/hover", error=-32002)
        caps = ask("initialize", dict(processId=os.getpid(), rootUri=folder.as_uri(), capabilities={}))["capabilities"]
        assert caps["positionEncoding"] == "utf-16" and caps["documentFormattingProvider"]
        assert caps["inlayHintProvider"] is True
        assert caps["experimental"]["rustvCaseInsensitiveCompletion"] is True
        assert caps["experimental"]["rustvCheckEdit"] is True
        assert caps["experimental"]["rustvSdkReferences"] is True
        assert caps["renameProvider"]["prepareProvider"] and caps["workspaceSymbolProvider"]
        send("initialized", {})
        # Even before opening a document the initialized project is searchable.
        matches = ask("workspace/symbol", dict(query="sUnRiSe.Sco"))
        assert [(m["name"], m["containerName"], m["location"]["uri"]) for m in matches] == [
            ("score", "sunrise", day.as_uri())], matches
        ask("workspace/symbol", dict(query=2), error=-32602)
        ask("unknown", error=-32601)
        ask("textDocument/hover", dict(textDocument=dict(uri="file://remote/a.rv")), error=-32602)
        send("textDocument/didOpen", dict(textDocument=dict(uri=uri, version=1, languageId="rustv", text=src)))
        entries = feature("completion", "lists.map", 6)
        signature = "seq.map(list<T> items, fn(T) -> U transform) -> list<U>"
        assert any(c["label"] == "map" and c["detail"] == signature for c in entries), entries[:3]
        assert not any(c["label"] == "foreign_name" for c in entries)
        hover = feature("hover", "lists.map", 7)["contents"]["value"]
        assert hover.splitlines()[0] == signature, hover
        hint = feature("signatureHelp", ",day.score", 1)
        assert hint["activeParameter"] == 1 and hint["signatures"][0]["parameters"] == [
            {"label": "list<T> items"}, {"label": "fn(T) -> U transform"}], hint
        if target:
            # A fixed target is reproducible even with no SDK files beside the compiler.
            assert "unavailable" not in hover
            def choices(word, pos):
                return {item["label"]: item for item in feature("completion", word, pos)}

            src = "fn main() { let value = bigdecimal.Rounding::HalfEven; }\n"
            edit(2, src)
            warning = "std bigdecimal is unavailable in the playground"
            module = choices("bigdecimal", 3)["bigdecimal"]
            assert warning in module["documentation"] and module["additionalTextEdits"], module
            enum = choices("Rounding", 3)["Rounding"]
            assert warning in enum["documentation"] and enum["additionalTextEdits"], enum
            src = ("use std bigdecimal as b;\nuse std http as h;\n"
                   "fn label(h.Request r) -> text { r.path }\n"
                   "fn main() { let value = b.Rounding::HalfEven; let title = h.html_reply(200, \"\"); }\n")
            edit(3, src)
            assert warning in choices("bigdecimal", 4)["bigdecimal"]["documentation"]
            variant = choices("HalfEven", 4)["HalfEven"]
            assert warning in variant["documentation"] and variant["data"]["rustvSdkOwner"] == "bigdecimal.Rounding"
            assert warning in feature("hover", "Rounding", 3)["contents"]["value"]
            for word in ("Request", "path", "html_reply"):
                entry = choices(word, 1)[word]
                assert "std http is unavailable" in entry["documentation"], entry
            assert "std http is unavailable" in feature("hover", "html_reply", 4)["contents"]["value"]
            src = "struct Order(text path);\nfn label(Order r) -> text { r.path }\nfn main() {}\n"
            edit(4, src)
            local = choices("r.path", 3)["path"]
            assert "unavailable" not in local.get("documentation", ""), local
            # The seed and the staged compiler use the same insertion
            # point and must not propose an import for a hidden name.
            src = "module example;\r\nfn main() { let n = bigdecimal.Rounding::HalfEven; }\r\n"
            edit(5, src)
            offered = choices("bigdecimal", 3)["bigdecimal"]
            point = dict(line=0, character=len("module example;"))
            assert offered["additionalTextEdits"] == [
                dict(range=dict(start=point, end=point), newText="\r\nuse std bigdecimal;")
            ], offered
            src = "use std bigdecimal as b;\nfn main() { bigd }\n"
            edit(6, src)
            present = choices("bigd }", 4)["bigdecimal"]
            assert present["detail"] == "Imported module" and "additionalTextEdits" not in present, present
            src = "fn main() { let bigdecimal = 1; print(int_text(bigdecimal)); }"
            edit(7, src)
            local = choices("bigdecimal));", 3)["bigdecimal"]
            assert local["kind"] == 6 and "additionalTextEdits" not in local, local
            shutdown()
            return
        if manual is not None:
            assert hover == signature + "\n\nTargets include full, portable, sync, web, playground" + description, hover
            sample = """use std iter as it;
use std http as h;
use sdk gzip;
use std grid as g;
fn status(h.Response r) -> int { r.status }
fn view(g.Grid<list<int>> board) -> int { board.width }
fn location(Mount m) -> path { m.root }
fn main() -> result<unit> {
    let p: path = path(".");
    let report = space(p)?;
    let free = report.available;
    let value: Space = report;
    let n = value.blocks;
    let filled = g.filled::<int>(2, 1, 0)?;
    let rows = filled.height;
    let seq = it.scan(it.once(1), "", |s, n| s + int_text(n));
    let out = gzip.compress(b"hello", 5);
    let t = text.trim(" x ");
    ok(())
}"""
            edit(2, sample)

            def members(word):
                result = ask("textDocument/completion", dict(textDocument=doc, position=position(sample, word)))
                return {item["label"]: item for item in result}

            scan = members("scan(")["scan"]
            assert scan["detail"] == ("iter.scan(iter.Iter<T> source, A initial, "
                                       "iter.Reducer<A, T> combine) -> iter.Iter<A>"), scan
            assert "stale" not in str(scan)
            assert "gzip.compress(bytes data, int level)" in members("compress(")["compress"]["detail"]
            fields = members("status }")
            assert fields["status"]["detail"] == "int status" and "bogus" not in fields, fields
            assert members("path =")["path"]["kind"] == 25
            calls = members('path(".")')
            for name in ("path", "map", "list", "set"):
                assert calls[name]["detail"].startswith(name + "("), calls[name]
            for word, ty in [("width }", "int"), ("height;", "int"), ("root }", "path"),
                             ("available;", "int"), ("blocks;", "int")]:
                field = word.rstrip(" };")
                found = members(word)
                assert found.get(field, {}).get("detail") == ty + " " + field, (word, found)
            trim = members("trim(")["trim"]
            assert trim["additionalTextEdits"][0]["newText"] == "use std text;\n", trim
            sample = """struct Place(text title);
fn space(path file) -> result<Place> { ok(Place("local")) }
fn main() -> result<unit> {
    let place = space(path("."))?;
    print(place.title);
    ok(())
}"""
            edit(3, sample)
            assert "available" not in members("title);\n    ok")
            sample = """use std stats as s;
use std graph as g;
use lantern engine as game;
fn view(lantern.Vec3 v, game.Camera camera) {}
host fn count(int input) -> int;
fn copy(int n) -> int { count(n) }
fn accept(list<s.Summary> snapshots, g.Graph<int> roads) -> s.Line { s.Line(1f64, 2f64, none()) }
fn main() { let ch: task.Channel = loop {}; }
"""
            edit(4, sample)
            assert members("Summary>")["Summary"]["kind"] == 25
            assert members("Camera camera")["Camera"]["detail"] == "engine.Camera"
            assert members("Vec3 v")["Vec3"]["detail"] == "lantern.Vec3"
            assert members("Line {")["Line"]["detail"] == "stats.Line"
            assert members("Line(")["Line"]["detail"].startswith("stats.Line(")
            assert members("Graph<int>")["Graph"]["detail"] == "graph.Graph<K: ord>"
            channel = members("Channel =")["Channel"]
            assert channel["detail"].startswith("task.Channel<T = text>"), channel
            assert channel["additionalTextEdits"][0]["newText"] == "use std task;\n", channel
            for word, part in (("Summary>", "int count"), ("Line {", "f64 slope"),
                               ("Line(", "stats.Line("), ("Graph<int>", "graph.Graph<K: ord>"),
                               ("count(n)", "host fn count(int input) -> int"),
                               ("count(n)", "Compile the host")):
                hover = ask("textDocument/hover", dict(textDocument=doc, position=position(sample, word, 1)))
                assert hover and part in hover["contents"]["value"], (word, hover)
            if not manual.exists():
                version = 4

                def complete(text):
                    nonlocal sample, version
                    version += 1
                    sample = text
                    edit(version, sample)
                    return members("completion_point")

                check_receivers(complete)
                version += 1
                sample = "use std webapp as w; fn f(){w.Status::Found}"
                edit(version, sample)
                hover = ask("textDocument/hover", dict(textDocument=doc, position=position(sample, "Status", 1)))
                assert "enum webapp.Status { Found, NotFound, MethodNotAllowed, Options }" in hover["contents"]["value"]
                for sample in ("struct Row(int count); fn f(list<Row> rows){ print(rows[0].count); }",
                               "struct Row(int count); fn f((int,Row) pair){ print(pair.1.count); }",
                               "use std seq; struct Row(int count); fn f(list<Row> rows){seq.map(rows,|r|r.count)}",
                               "use std seq; struct Row(int count); fn f(list<Row> rows){seq.filter(rows,|r|true)[0].count}",
                               "use std http; struct Row(int count); struct Wrap(Row http); "
                               "fn f(Wrap w){ print(w.http.count); }"):
                    version += 1
                    edit(version, sample)
                    target = ask("textDocument/definition", dict(textDocument=doc, position=position(sample, ".count", 2)))
                    assert target["range"]["start"] == position(sample, "count"), target
                if cli.catalog:
                    check_catalog(complete)
                if cli.web:
                    failures = []
                    total = 0
                    for file, sample, hits in web_members():
                        version += 1
                        edit(version, sample)
                        for name, pos, _ in hits:
                            items = ask("textDocument/completion", dict(textDocument=doc, position=pos))
                            if not any(item["label"] == name for item in items):
                                failures.append(f"{file}:{pos['line'] + 1}:{pos['character'] + 1} {name}")
                        total += len(hits)
                    assert total and not failures, (len(failures), failures[:20])
                    print(f"Verified {total} member and enum lookups in the RustV web examples")
                if cli.typing:
                    # Remove the expected member before each request. The
                    # current word and later code must not train the ranker.
                    failures = []
                    ranks = {"selector": [], "prefix": []}
                    for file, sample, hits in web_members():
                        for name, pos, start in hits:
                            for stage, count in (("selector", 0), ("prefix", min(2, len(name) - 1))):
                                version += 1
                                edit(version, sample[:start + count] + sample[start + len(name):])
                                caret = dict(pos, character=pos["character"] + count)
                                items = ask("textDocument/completion", dict(textDocument=doc, position=caret))
                                labels = [row["label"] for row in items]
                                if name in labels:
                                    ranks[stage].append(labels.index(name) + 1)
                                else:
                                    failures.append((file, pos, stage, name))
                    for stage, positions in ranks.items():
                        assert positions, stage
                        print(f"Web {stage}, {len(positions)} choices, {positions.count(1)} first, "
                              f"{sum(p <= 7 for p in positions)} in first seven")
                    assert not failures, (len(failures), failures[:20])
            shutdown()
            return
        result = diagnostics(1)
        assert not result, result
        # A proposal is a private alternate buffer, including other live
        # files. It must neither publish errors nor overwrite the overlay.
        def check_edit(text, version=1, error=None, target=uri, **options):
            return ask("rustv/checkEdit", dict(textDocument=dict(uri=target, version=version), text=text, **options), error=error)

        check_edit(src, version=0, error=-32602)
        check_edit(src, includeFix="true", error=-32602)
        assert "fix" not in check_edit(src, includeFix=True)
        check_edit(src, target=day.as_uri(), error=-32602)
        check_edit("use rust external; " + src, error=-32602)
        failure = src.replace("day.score(total)", "day.score(absent)")
        preview = check_edit(failure)
        assert preview["version"] == 1 and preview["files"] == 3, preview
        assert preview["before"] == {"total": 0, "items": []}, preview
        problem = preview["after"]["items"][0]
        assert problem["uri"] == uri and "absent" in problem["diagnostic"]["message"], problem
        assert problem["diagnostic"]["range"]["start"] == position(failure, "absent"), problem
        assert check_edit(src)["after"]["total"] == 0
        assert main.read_text(encoding="utf-8") == src
        assert not [r for r in pending if r.get("params", {}).get("diagnostics")], pending
        send("textDocument/didOpen", dict(textDocument=dict(uri=day.as_uri(), version=1, languageId="rustv",
                                                            text=module.replace("bonus();", "missing();"))))
        assert diagnostics(1, day.as_uri())
        assert not diagnostics(1)
        problem = check_edit(src)
        assert problem["before"] == problem["after"] and problem["before"]["total"] > 0, problem
        assert problem["before"]["items"][0]["uri"] == day.as_uri()
        assert check_edit(module, target=day.as_uri())["after"]["total"] == 0
        send("textDocument/didClose", dict(textDocument=dict(uri=day.as_uri())))
        assert not diagnostics(None, day.as_uri())
        assert not diagnostics(1)
        assert not check_edit(src)["before"]["total"]
        found = feature("definition", "day.score", 5)
        assert found["uri"] == day.as_uri() and found["range"]["start"] == position(module, "score"), found
        assert feature("definition", "night.score", 7)["uri"] == night.as_uri()
        assert feature("definition", "score(total", 7)["range"]["start"] == position(src, "total")
        assert feature("definition", "day.score", 1)["uri"] == day.as_uri()
        hover = feature("hover", "day.score", 4)
        assert "Count each delivery twice." in hover["contents"]["value"] and hover["range"]["start"] == position(src, "day.score", 4), hover
        refs = feature("references", "day.score", 6, context=dict(includeDeclaration=False))
        assert [r["range"]["start"] for r in refs] == [position(src, "day.score", 4), position(src, ",day.score", 5)], refs
        assert len(feature("references", "day.score", 5, context=dict(includeDeclaration=True))) == 3
        assert [c["label"] for c in feature("completion", "day.score", 4)] == ["score"]
        assert any(c["label"] == "total" for c in feature("completion", "score(total", 7))
        assert feature("signatureHelp", "score(total", 7)["signatures"][0]["parameters"] == [{"label": "int n"}]
        assert [s["name"] for s in feature("documentSymbol")] == ["main"]
        assert feature("prepareRename", "fn main", 4) is None
        assert feature("prepareRename", "lists.map", 7) is None
        prepared = feature("prepareRename", "day.score", 7)
        assert prepared["placeholder"] == "score" and prepared["range"] == refs[0]["range"], prepared
        highlights = feature("documentHighlight", "day.score", 6)
        assert [h["range"] for h in highlights] == [r["range"] for r in refs], highlights
        changes = feature("rename", "day.score", 6, newName="points")["changes"]
        assert set(changes) == {day.as_uri(), uri}, changes
        assert changes[uri] == [dict(range=r["range"], newText="points") for r in refs], changes
        assert changes[day.as_uri()] == [dict(range=found["range"], newText="points")], changes
        for name in ["3bad", "not valid", "fn", "_", "bonus", "bad🌱", "new.name"]:
            ask("textDocument/rename", dict(textDocument=doc, position=position(src, "day.score", 7),
                                            newName=name), error=-32602)
        formatted = feature("formatting", options=dict(tabSize=4, insertSpaces=True))[0]["newText"]
        assert "let total = 4;" in formatted and "fn main() {" in formatted

        # Invalid and then valid unsaved imports change another file's diagnostics.
        changed = module.replace("fn score", "fn points")
        send("textDocument/didOpen", dict(textDocument=dict(uri=day.as_uri(), version=1, text=changed)))
        assert diagnostics(1, day.as_uri()) == []
        assert len(ask("workspace/symbol", dict(query="POINTS"))) == 1
        assert len(ask("workspace/symbol", dict(query="score"))) == 1
        errors = diagnostics(1)
        assert errors and "score" in errors[0]["message"], errors
        assert [c["label"] for c in feature("completion", "day.score", 4)] == ["points"]
        send("textDocument/didClose", dict(textDocument=dict(uri=day.as_uri())))
        assert diagnostics(None, day.as_uri()) == [] and diagnostics(1) == []
        assert [c["label"] for c in feature("completion", "day.score", 4)] == ["score"]
        # A same-sized external edit must not reuse a stale document, even
        # on filesystems with coarse timestamps or a restored mtime.
        stamp = day.stat()
        try:
            day.write_text(module.replace("fn score", "fn total"), encoding="utf-8")
            os.utime(day, ns=(stamp.st_atime_ns, stamp.st_mtime_ns))
            assert [c["label"] for c in feature("completion", "day.score", 4)] == ["total"]
        finally:
            day.write_text(module, encoding="utf-8")
        assert [c["label"] for c in feature("completion", "day.score", 4)] == ["score"]
        edit(2, 'fn broken() { "')
        edit(3, src.replace("day.score(total)", "day.score(false)"))
        edit(2, "invalid")  # Out-of-order changes must not overwrite newer text.
        errors = diagnostics(3)
        assert len(errors) == 1 and "expected " in errors[0]["message"] and "bool" in errors[0]["message"], errors
        assert errors[0]["code"] == "E0308"
        related, = errors[0]["relatedInformation"]
        assert related["location"]["uri"] == day.as_uri() and "defined" in related["message"], related
        assert related["location"]["range"]["start"]["line"] == position(module, "score")["line"]
        assert errors[0]["range"]["start"] == position(src, "day.score(total)", 10), errors
        edit(4, "total", range=dict(start=position(src, "day.score(total)", 10), end=position(src, "day.score(total)", 15)))
        assert diagnostics(4) == []
        edit(5, src.replace("night.score", "night.bonus"))
        errors = diagnostics(5)
        assert "private" in errors[0]["message"] and "sunset.bonus" in errors[0]["message"], errors
        edit(6, formatted)
        assert diagnostics(6) == [] and feature("formatting") == []
        edit(7, src.replace("score(total)", "score(totla)"))
        errors = diagnostics(7)
        fixes = feature("codeAction", context=dict(diagnostics=errors))
        assert len(fixes) == 1 and fixes[0]["edit"]["changes"][uri][0] == dict(
            range=errors[0]["range"], newText="total"), (errors, fixes)
        # Diagnostics are selectors. Only a current server result can supply a change.
        context = dict(diagnostics=errors, only=["source.organizeImports"])
        assert feature("codeAction", context=context) == []
        selection = {key: errors[0][key] for key in ("message", "source", "range")}
        assert feature("codeAction", context=dict(diagnostics=[selection, selection], only=["quickfix"])) == fixes
        forged = dict(selection, message=selection["message"].replace("`total`", "`unsafe_edit`"))
        assert forged != selection and feature("codeAction", context=dict(diagnostics=[forged])) == []
        edit(8, "module example;\nfn run() { let n = seq.count([2]); }")
        errors = diagnostics(8)
        fixes = feature("codeAction", context=dict(diagnostics=errors))
        assert len(fixes) == 1, (errors, fixes)
        fix = fixes[0]["edit"]["changes"][uri][0]
        assert fix["range"]["start"] == dict(line=0, character=15) and fix["newText"] == "\nuse std seq;", fix
        assert feature("codeAction", context=dict(diagnostics=[dict(errors[0], source="other")])) == []
        old = errors
        sample = "fn main() { match 3 { 1..=5 as score { print(int_text(score)); } _ {} } }"
        edit(9, sample)
        assert feature("codeAction", context=dict(diagnostics=old)) == []
        assert diagnostics(9) == []
        found = ask("textDocument/definition", dict(textDocument=doc, position=position(sample, "score)", 1)))
        assert found["range"]["start"] == position(sample, "as score", 3), found
        sample = "fn label<T: add + "
        edit(10, sample)
        choices = ask("textDocument/completion", dict(textDocument=doc, position=dict(line=0, character=len(sample))))
        names = {c["label"] for c in choices}
        assert names == {"number", "integer", "float", "signed", "show", "send", "eq", "ord", "hash", "csv", "json"}, names
        sample = """fn main() {
    let ((word, count), enabled) = (("ok", 2), true);
    if let (some(extra), true) = (some(3), enabled) { print(int_text(extra)); }
    for i, (name, n) in [(word, count)] { print(name); print(int_text(n + i)); }
    match (enabled, count) { (true, size) { print(int_text(size)); } _ {} }
}"""
        edit(11, sample)
        assert diagnostics(11) == []
        for definition, use in [("word", "word, count)]"), ("count", "count)]"), ("enabled", "enabled) {"),
                                ("extra", "extra))"), ("name", "name);"), ("n)", "n + i"), ("size", "size))")]:
            found = ask("textDocument/definition", dict(textDocument=doc, position=position(sample, use)))
            assert found["range"]["start"] == position(sample, definition), (use, found)
        sample = "type Pair<T> = (T, T); fn main() { let pair: Pair<int> = (1, 2); }"
        edit(12, sample)
        assert diagnostics(12) == []
        inside = dict(textDocument=doc, position=position(sample, "Pair<int>", 1))
        found = ask("textDocument/definition", inside)
        assert found["range"]["start"] == position(sample, "Pair<T>"), found
        assert "type Pair<T> = (T, T)" in str(ask("textDocument/hover", inside))
        sample = """fn combine<A, B>(A first, B second) -> (A, B) { (first, second) }
fn main() { let value = combine(combine::<(int, int), bool>((2, 3), true), 4); }"""
        edit(13, sample)
        assert diagnostics(13) == []
        for argument in ["true", "4);"]:
            sig = ask("textDocument/signatureHelp", dict(textDocument=doc, position=position(sample, argument)))
            assert sig["activeParameter"] == 1 and "combine" in sig["signatures"][0]["label"], sig
        sample = """struct Item(int code);
fn apply(fn(int, (Item, bool)) -> int adjust, int a, int b) -> int { adjust(a, (Item(b), true)) }
fn main() {
    let x = apply(|acc, (Item::{code: id}, _) as pair| acc + id + pair.0.code, 27, 4);
    let id = 99;
    print(int_text(id));
}"""
        edit(14, sample)
        assert diagnostics(14) == []
        for name, offset, use in [("|acc", 1, "acc +"), ("code: id", 6, "id +"),
                                  ("as pair", 3, "pair.0"), ("let id", 4, "id))")]:
            found = ask("textDocument/definition", dict(textDocument=doc, position=position(sample, use)))
            assert found["range"]["start"] == position(sample, name, offset), (use, found)
        for arg, use in enumerate(["acc +", "27,", "4);"]):
            sig = ask("textDocument/signatureHelp", dict(textDocument=doc, position=position(sample, use)))
            assert sig["activeParameter"] == arg, sig
        sample = 'fn main() { print("🦊"); let value: list<txt> = ["a"]; }'
        edit(15, sample)
        errors = diagnostics(15)
        assert len(errors) == 1 and "unknown type txt" in errors[0]["message"], errors
        assert errors[0]["range"]["start"] == position(sample, "txt"), errors
        fixes = feature("codeAction", context=dict(diagnostics=errors))
        assert len(fixes) == 1 and fixes[0]["edit"]["changes"][uri][0] == dict(
            range=errors[0]["range"], newText="text"), (errors, fixes)
        edit(16, "text", range=errors[0]["range"])
        assert diagnostics(16) == []
        sample = 'fn main() { let name: txt = ""; let n: itn = 3; }'
        edit(17, sample)
        errors = diagnostics(17)
        assert len(errors) == 2, errors
        fixes = feature("codeAction", context=dict(diagnostics=errors))
        assert {fix["edit"]["changes"][uri][0]["newText"] for fix in fixes} == {"text", "int"}, fixes
        sample = """fn sum3(map<text, int> counts, int a, int b) -> int { map_len(counts) + a + b }
fn main() {
    let n = sum3(map<text, int>["a" => 1, "b" => 2], 17, 41);
    let m = sum3(map<text, int>(), 29, 53);
}"""
        edit(18, sample)
        assert diagnostics(18) == []
        for arg, use in [(1, "17,"), (2, "41)"), (1, "29,"), (2, "53)")]:
            sig = ask("textDocument/signatureHelp", dict(textDocument=doc, position=position(sample, use)))
            assert sig["activeParameter"] == arg and "sum3" in sig["signatures"][0]["label"], sig
        sample = """use local sunrise as day;
fn combine(int first, fn(int, int) -> int apply, int last) -> int { apply(first, last) }
fn main() {
    let last = 5;
    let n = combine(last: day.score(n: last), apply: |a, b| a + b, first: 13);
}"""
        edit(19, sample)
        assert diagnostics(19) == []
        for arg, use in [(2, "day.score"), (1, "a + b"), (0, "13)")]:
            sig = ask("textDocument/signatureHelp", dict(textDocument=doc, position=position(sample, use)))
            assert sig["activeParameter"] == arg and "combine" in sig["signatures"][0]["label"], sig
        def at_label(feature, use, **extra):
            return ask("textDocument/" + feature, dict(textDocument=doc, position=position(sample, use), **extra))
        assert at_label("definition", "last:")["range"]["start"] == position(sample, "last) ->")
        assert at_label("definition", "last), apply:")["range"]["start"] == position(sample, "last =")
        assert at_label("definition", "n: last")["uri"] == day.as_uri()
        refs = at_label("references", "n: last", context=dict(includeDeclaration=True))
        assert sorted(r["uri"] for r in refs) == sorted([uri, day.as_uri(), day.as_uri()]), refs
        sample = '''use local sunrise as day;
fn main() {
    let amount = 3;
    print(f"{text_join(["🔎", "}:☀//"], " ")} {day.score(n: amount):04}");
}'''
        edit(20, sample)
        assert diagnostics(20) == []
        assert at_label("definition", "n: amount")["uri"] == day.as_uri()
        assert at_label("definition", "amount)")["range"]["start"] == position(sample, "amount =")
        sample = sample.replace("n: amount", "n: amont")
        edit(21, sample)
        errors = diagnostics(21)
        assert len(errors) == 1 and errors[0]["range"]["start"] == position(sample, "amont"), errors
        sample = """fn combine(int first = 1, list<int> items = [first, 2],
    int last = if first < 2 { 3 } else { first }, int extra = 0) -> int {
    items[0] + last + extra
}
fn main() { let total = combine(extra: 42); }"""
        edit(22, sample)
        assert diagnostics(22) == []
        assert at_label("definition", "first, 2")["range"]["start"] == position(sample, "first =")
        assert at_label("definition", "extra:")["range"]["start"] == position(sample, "extra =")
        help = at_label("signatureHelp", "42)")
        assert help["activeParameter"] == 3 and len(help["signatures"][0]["parameters"]) == 4, help
        sample = """struct Point(int x);
struct Word(text value);
impl Point {
    fn scaled(self, int by = 2) -> Point { Point(self.x * by) }
    fn twice(self) -> Point { self.scaled() }
}
impl Word {
    fn scaled(self, text suffix = "!") -> text { self.value + suffix }
}
fn main() {
    let origin = Point(12);
    let triple = origin.scaled(by: 3);
    let again = triple.twice();
    let word = Word("abc").scaled(suffix: "?");
}"""
        edit(23, sample)
        assert diagnostics(23) == []
        for usage, declaration in [("scaled(by:", "scaled(self, int"), ("scaled()", "scaled(self, int"),
                                   ("scaled(suffix:", "scaled(self, text"), ("twice()", "twice(self"),
                                   ("by: 3", "by = 2")]:
            result = at_label("definition", usage)
            assert result and result["range"]["start"] == position(sample, declaration), (usage, result)
        sig = at_label("signatureHelp", "3);")
        assert sig["signatures"][0]["parameters"] == [{"label": "int by = 2"}], sig
        choices = at_label("completion", "scaled(by:")
        assert {c["label"] for c in choices} == {"scaled", "twice", "x"}, choices
        refs = at_label("references", "scaled(by:", context=dict(includeDeclaration=True))
        assert len(refs) == 3, refs
        sample = """use std streams as pipe;
fn consume<R: pipe.Reader, W: pipe.Writer>(R input, W output) -> result<int> {
    let saved = pipe.transfer(input, output)?;
    ok(saved.count)
}
trait Priced { fn price(self, int tax) -> int; }
trait Named { fn name(self) -> text; }
trait Ordered: ord + Priced {}
trait Stock: Ordered {}
trait Sale: Stock {}
trait Decimal: float {}
trait Ratio: Decimal {}
fn describe<T: Stock + Named>(T row) -> text {
    f"{row.name()} {row.price(tax: 3)}"
}
fn label<T>(T row) -> text where T: Stock + Named {
    f"{row.name()} {row.price(4)}"
}
fn main() {}"""
        edit(24, sample)
        assert diagnostics(24) == []
        assert at_label("definition", "price(tax:")["range"]["start"] == position(sample, "price(self"), sample
        assert at_label("definition", "name()")["range"]["start"] == position(sample, "name(self")
        assert {c["label"] for c in at_label("completion", "price(tax:")} == {"price", "name"}
        assert at_label("definition", "price(4)")["range"]["start"] == position(sample, "price(self")
        assert {c["label"] for c in at_label("completion", "price(4)")} == {"price", "name"}
        standard = {c["label"] for c in at_label("completion", "pipe.Reader, W")}
        assert {"pipe.Reader", "pipe.Writer"} <= standard, standard
        qualified = {c["label"] for c in at_label("completion", "Reader, W")}
        assert qualified == {"Reader", "Writer"}, qualified
        assert "trait streams.Reader" in str(at_label("hover", "Reader, W"))
        predicates = {c["label"] for c in at_label("completion", "Named {\n    f")}
        assert "Named" in predicates and "Stock" not in predicates, predicates
        selected = {c["label"] for c in at_label("completion", "Named>(")}
        assert "Named" in selected and not {"Priced", "Ordered", "Stock", "ord", "eq", "float", "Decimal", "Ratio"} & selected, selected
        choices = {c["label"] for c in at_label("completion", "Priced {}")}
        assert {"Priced", "Named"} <= choices and not {"Ordered", "Stock", "Sale", "ord", "eq", "Decimal", "Ratio"} & choices, choices
        sample = """fn main() {
    let base = 11;
    let adjust: fn(int) -> int = |n| n + base;
    let answer = adjust(7);
}"""
        edit(25, sample)
        assert diagnostics(25) == []
        assert at_label("definition", "n +")["range"]["start"] == position(sample, "n|")
        assert at_label("definition", "adjust(7)")["range"]["start"] == position(sample, "adjust:")
        sample = """fn unused() -> int { "oops" }
fn size(int n) -> int { n }
fn main() {
    if false { print(f"🌱 {size(true)}"); }
    let mut n = 1 + 3 * 4;
    print("🌱"); n = "bad";
    if n < 9 && 23 { print("never"); }
    let mut pairs = [("a", 2)];
    print("📦"); pairs[false].1 += "x";
    let missing = pairs[0].2;
    let tags = map<text, _>["🌱" => 1, 42 => false];
}"""
        edit(26, sample)
        errors = diagnostics(26)
        assert len(errors) == 9, errors
        for fragment, message in [('false]', "expected `int`, found `bool`"),
                                  ('42 =>', "expected `text`, found `int`"),
                                  ('false];', "expected `int`, found `bool`"),
                                  ('"x"', "expected `int`, found `text`"),
                                  ('2;', "no field `.2` on `(text, int)`")]:
            assert any(error["range"]["start"] == position(sample, fragment)
                       and message in error["message"] for error in errors), errors
        assert any(error["range"]["start"] == position(sample, "23")
                   and "expected `bool`, found `int`" in error["message"] for error in errors), errors
        for word, kind in [('"oops"', "text"), ("true", "bool"), ('"bad"', "text")]:
            assert any(error["range"]["start"] == position(sample, word)
                       and f"expected `int`, found `{kind}`" in error["message"] for error in errors), errors
        sample = """fn state((bool, bool) input) -> text {
    match input { (true, _) { "yes" } (false, true) { "other" } }
}
fn main() {}"""
        edit(27, sample)
        errors = diagnostics(27)
        assert len(errors) == 1 and "(false, false)" in errors[0]["message"], errors
        assert errors[0]["range"]["start"] == position(sample, "match"), errors
        sample = """fn show<T>(T item) -> T { item }
fn main() {
    if false { print(f"🌱 {show(true):+} {0.5:#x} {9:.2%}"); }
}"""
        edit(28, sample)
        errors = diagnostics(28)
        assert len(errors) == 3, errors
        for field, message in [("show(true)", "the + sign"), ("0.5", "formats need an integer"), ("9:", "precision needs f32")]:
            assert any(error["range"]["start"] == position(sample, field)
                       and message in error["message"] for error in errors), errors
        sample = """struct Label(text name, int size);
struct Card(Label tag);
struct Other(text name);
impl Label {
    fn upper(self) -> text { self.name }
}
fn rank(int n) -> int { n + 1 }
fn get(Card card) -> text { card.tag.name }
fn main() {
    let rank = rank(4);
    let tag = Label::{size: rank, name: "hello"};
    let item = Card(tag);
    let value = item.tag;
    let other = Other("world");
    print(f"{value.upper()} {item.tag.size} {other.name}");
}"""
        edit(29, sample)
        assert diagnostics(29) == []
        assert at_label("definition", "rank(4)")["range"]["start"] == position(sample, "rank(int")
        assert at_label("definition", "rank, name:")["range"]["start"] == position(sample, "rank =")
        for use, declaration in [("name: ", "name, int"), ("name }", "name, int"),
                                 ("size: rank", "size);"), ("size}", "size);"),
                                 ("upper()", "upper(self"), ("tag.name", "tag);")]:
            found = at_label("definition", use)
            assert found and found["range"]["start"] == position(sample, declaration), (use, found)
        members = at_label("completion", "upper()")
        assert {item["label"]: item["kind"] for item in members} == {"name": 5, "size": 5, "upper": 2}, members
        refs = at_label("references", "name: ", context=dict(includeDeclaration=True))
        assert len(refs) == 4, refs
        renamed = at_label("rename", "name: ", newName="title")["changes"]
        assert list(renamed) == [uri] and len(renamed[uri]) == 4, renamed
        assert [r["range"] for r in renamed[uri]] == [r["range"] for r in refs], renamed
        matches = ask("workspace/symbol", dict(query="label.nam"))
        assert len(matches) == 1 and matches[0]["kind"] == 8, matches
        assert not ask("workspace/symbol", dict(query="value")), "local variable in workspace search"
        sample = """fn combine(int first, int second = 2, int third = 3) -> int { first + second + third }
fn main() {
    let output = combine(combine(first: 4, second: 2), third: 8, second: 1);
    let other = combine(4, third: 8,  );
    let nested = combine(combine(first: 4, second: 2),  8, third: 5);
}"""
        edit(30, sample)
        for use in [");\n    let nested", "8, third: 5"]:
            args = [item for item in at_label("completion", use) if item["label"].endswith(":")]
            assert len(args) == 1 and args[0]["label"] == "second:" and args[0]["insertText"] == "second: ", args
        sample = '// Copyright\r\nfn main(){ print(text.trim(" ok ")); }'
        edit(31, sample)
        trim = next(item for item in at_label("completion", "trim(") if item["label"] == "trim")
        start = dict(line=1, character=0)
        assert trim["additionalTextEdits"] == [dict(range=dict(start=start, end=start),
                                                     newText="use std text;\r\n")], trim
        sample = """use std http as h;
fn status_code(h.Response response) -> int { response.status }
fn fetch(map<text, text> headers) -> result<int> {
    let r = h.get("example", headers, 5)?;
    ok(r.status)
}
fn main() {}"""
        edit(32, sample)
        assert diagnostics(32) == []
        for use in ["status }", "status)"]:
            members = at_label("completion", use)
            assert {"body", "status"} <= {m["label"] for m in members if m["kind"] == 5}, members
        sample = """struct Label(text name);
fn main() { let text = Label("hello"); print(text.name); }"""
        edit(33, sample)
        assert [i["label"] for i in at_label("completion", "name); }")] == ["name"]
        sample = """use local sunrise as day;
fn total(int amount) -> int { amount + 1 }
fn main() {
    let amount = 3;
    let tip = 1;
    print(f"🌊 {day.score(n: amount)} {total(amount: tip)}");
    print("amount"); // amount
}"""
        edit(34, sample)
        assert diagnostics(34) == []
        assert len(at_label("rename", "amount = 3", newName="cost")["changes"][uri]) == 2
        assert len(at_label("rename", "amount: tip", newName="base")["changes"][uri]) == 3
        edits = at_label("rename", "n: amount", newName="count")["changes"]
        assert len(edits[day.as_uri()]) == 2 and len(edits[uri]) == 1, edits
        for name in ["tip", "total"]:
            ask("textDocument/rename", dict(textDocument=doc, position=position(sample, "amount ="),
                                            newName=name), error=-32602)
        sample = """trait Score { fn rank(self, int n) -> int; }
struct Mark(int v);
impl Score for Mark { fn rank(self, int n) -> int { self.v + n } }
struct Other(int v);
impl Other { fn rank(self, int n) -> int { self.v - n } }
fn rating<T: Score>(T item) -> int { item.rank(n: 1) }
fn main() { let m = Mark(3); let few = m.rank(n: 2); }"""
        edit(35, sample)
        assert diagnostics(35) == []
        for use, name, count in [("rank(self", "evaluate", 4), ("n: 2", "extra", 5)]:
            edits = at_label("rename", use, newName=name)["changes"][uri]
            assert len(edits) == count and all(e["newText"] == name for e in edits), edits
        # Both trait names and receiver types come from aliased local modules.
        contract = folder / "labels.rv"
        contract.write_text("module labels;\npub trait Labeled { fn label(self, text prefix) -> text; }")
        implementation = folder / "orders.rv"
        implementation.write_text("""module orders;
use local labels as tags;
pub struct Order(text name);
pub struct Reading(private int measured, text unit);
impl Reading { pub fn display(self) -> int { self.measured } }
pub trait Stamp: tags.Labeled {
    fn stamp(self) -> text { self.label(prefix: "#") }
}
impl Stamp for Order {}
impl tags.Labeled for Order {
    fn label(self, text prefix) -> text { prefix + self.name }
}""")
        sample = """use local orders as shop;
use local labels as tags;
fn describe<T: shop.Stamp>(T item) -> text { item.label(prefix: "order ") }
fn unit(shop.Reading sample) -> text { sample.unit }
fn main() {
    let tea = shop.Order("tea");
    print(describe(tea));
    print(tea.label(prefix: "hot "));
}"""
        edit(36, sample)
        assert diagnostics(36) == []
        visible = at_label("completion", "unit }")
        assert {c["label"] for c in visible} == {"display", "unit"}, visible
        hover = at_label("hover", "Reading sample")
        assert "private constructor" in str(hover) and "measured" not in str(hover), hover
        assert at_label("definition", 'label(prefix: "order')["uri"] == contract.as_uri()
        assert {c["label"] for c in at_label("completion", 'label(prefix: "order')} == {"stamp", "label"}
        assert at_label("definition", 'label(prefix: "hot')["uri"] == implementation.as_uri()
        edits = at_label("rename", 'label(prefix: "hot', newName="display")["changes"]
        assert set(edits) == {uri, contract.as_uri(), implementation.as_uri()} and len(edits[uri]) == 2, edits
        assert len(edits[implementation.as_uri()]) == 2, edits
        sample = """enum State<T> { Ready(T), Waiting, Held { text reason } }
enum Other { Ready(int), Last }
fn score(State<int> item) -> int {
    match item {
        State::Ready(n) { n }
        State::Waiting { 0 }
        State::Held::{reason: why} { 1 }
    }
}
fn main() {
    let x = State::<int>::Ready(42);
    let z = State::<int>::Held::{reason: "gone"};
    let y = Other::Ready(3);
}"""
        edit(37, sample)
        assert diagnostics(37) == []
        matches = ask("workspace/symbol", dict(query="State::ready"))
        assert len(matches) == 1 and matches[0]["kind"] == 22, matches
        assert at_label("definition", "Ready(42)")["range"]["start"] == position(sample, "Ready(T)")
        assert at_label("definition", "Ready(n)")["range"]["start"] == position(sample, "Ready(T)")
        assert at_label("definition", "reason: why")["range"]["start"] == position(sample, "reason }")
        assert at_label("definition", 'reason: "gone"')["range"]["start"] == position(sample, "reason }")
        assert at_label("definition", "Ready(3)")["range"]["start"] == position(sample, "Ready(int)")
        choices = at_label("completion", "Ready(42)")
        assert {c["label"] for c in choices if c["kind"] == 20} == {"Held", "Ready", "Waiting"}, choices
        edits = at_label("rename", "Ready(42)", newName="Full")["changes"][uri]
        assert len(edits) == 3, edits
        sample = """use std json as data;
use std math as numbers;
struct Label(text title);
fn main() -> result<unit> {
    let label = Label("📦");
    let message: int = label.title;
    let plan: bool = data.decode("[]");
    print("🌿"); let value = numbers.pow(3.0, true);
    let title = data.text(false);
    let payload = data.decode::<list<int>>("[]")?;
    let first: bool = payload[0];
    let failed = err::<int, bool>("reason");
    ok(())
}"""
        edit(38, sample)
        errors = diagnostics(38)
        assert len(errors) == 6, errors
        for fragment, message in [('"reason"', "expected `bool`, found `text`"),
                                  ("payload[0]", "expected `bool`, found `int`"),
                                  ("label.title", "expected `int`, found `text`"),
                                  ("data.decode", "expected `bool`, found `result<_>`"),
                                  ("true", "expected `f32`, found `bool`"),
                                  ("false", "expected `json.Value`, found `bool`")]:
            assert any(error["range"]["start"] == position(sample, fragment)
                       and message in error["message"] for error in errors), errors
        sample = """type Mapper = fn(int) -> int;
fn double(int n) -> int { n * 2 }
fn make() -> Mapper { double }
fn main() {
    let step = make();
    print("🌱"); let invalid = step("value");
    let flag: bool = make()(1);
    let unused = step();
}"""
        edit(39, sample)
        errors = diagnostics(39)
        assert len(errors) == 3, errors
        for fragment, message in [('"value"', "expected `int`, found `text`"),
                                  ("make()(1)", "expected `bool`, found `int`"),
                                  ("step()", "expects 1 argument, got 0")]:
            assert any(error["range"]["start"] == position(sample, fragment)
                       and message in error["message"] for error in errors), errors
        edit(40, sample.replace('"value"', '2').replace('flag: bool', 'flag: int').replace('step()', 'step(3)'))
        assert diagnostics(40) == []
        sample = """enum Message<T> { Wait, Data(T), Size { T count, bool ok } }
fn main() {
    let read: Message<int> = Message::Data("bad");
    let sent = Message::<text>::Size::{ok: 7, count: "one"};
}"""
        edit(41, sample)
        errors = diagnostics(41)
        assert len(errors) == 2, errors
        for fragment, message in [('"bad"', "expected `int`, found `text`"),
                                  ("7,", "expected `bool`, found `int`")]:
            assert any(error["range"]["start"] == position(sample, fragment)
                       and message in error["message"] for error in errors), errors
        edit(42, sample.replace('"bad"', '3').replace('ok: 7', 'ok: true'))
        assert diagnostics(42) == []
        sample = """struct Row<T>(T entry, int count);
fn keep<T>(T value) -> T { value }
fn main() {
    let row = Row("tree", 2);
    let label: bool = keep([row])[0].entry;
    let n = keep(row).cout;
}"""
        edit(43, sample)
        errors = diagnostics(43)
        assert len(errors) == 2, errors
        for fragment, message in [("keep([row])", "expected `bool`, found `text`"),
                                  ("cout", "unknown field cout")]:
            assert any(error["range"]["start"] == position(sample, fragment)
                       and message in error["message"] for error in errors), errors
        edit(44, sample.replace("label: bool", "label: text").replace(".cout", ".count"))
        assert diagnostics(44) == []
        sample = """fn count(bool flag) -> int {
    if flag { "first" } else {
        match flag { true { 3 } false { false } }
    }
}
fn main() {}"""
        edit(45, sample)
        errors = diagnostics(45)
        assert len(errors) == 2, errors
        for fragment, found in [('"first"', "text"), ("false }", "bool")]:
            assert any(error["range"]["start"] == position(sample, fragment)
                       and f"expected `int`, found `{found}`" in error["message"]
                       for error in errors), errors
        edit(46, sample.replace('"first"', "1").replace("{ false }", "{ 0 }"))
        assert diagnostics(46) == []
        sample = """fn main() {
    let items = [some(("tea", 1))];
    for let some((label, count)) in items {
        let wrong: int = label;
        let other: bool = count;
    }
}"""
        edit(47, sample)
        errors = diagnostics(47)
        assert len(errors) == 2, errors
        for fragment, message in [("label;", "expected `int`, found `text`"),
                                  ("count;", "expected `bool`, found `int`")]:
            assert any(error["range"]["start"] == position(sample, fragment)
                       and message in error["message"] for error in errors), errors
        edit(48, sample.replace("wrong: int", "wrong: text").replace("other: bool", "other: int"))
        assert diagnostics(48) == []
        sample = """fn value() -> int {
    let item = try option { parse_int("7")? };
    loop { break "stop"; }
}
fn main() {}"""
        edit(49, sample)
        errors = diagnostics(49)
        assert len(errors) == 2, errors
        for fragment, message in [("?", "try option needs an option before ?"),
                                  ('"stop"', "expected `int`, found `text`")]:
            assert any(error["range"]["start"] == position(sample, fragment)
                       and message in error["message"] for error in errors), errors
        edit(50, sample.replace("try option", "try result").replace('"stop"', "7"))
        assert diagnostics(50) == []
        sample = """use std bytes as data;
use std iter as it;
fn main() {
    for k in 1..2i64 {}
    for chunk in data.chunks(b"abc", 2) { let bad: int = chunk; }
    let mapped: it.Mapper<int, text> = |n| false;
}"""
        edit(51, sample)
        errors = diagnostics(51)
        assert len(errors) == 3, errors
        for fragment, message in [("2i64", "expected `int`, found `i64`"),
                                  ("chunk;", "expected `int`, found `bytes`"),
                                  ("false", "expected `text`, found `bool`")]:
            assert any(error["range"]["start"] == position(sample, fragment)
                       and message in error["message"] for error in errors), errors
        edit(52, sample.replace("2i64", "2").replace("bad: int", "bad: bytes")
                       .replace("false", "int_text(n)"))
        assert diagnostics(52) == []
        sample = """struct Ticket<T>(T value);
impl<T> Ticket<T> {
    fn wrap(T item) -> Self { Ticket(item) }
    fn copy_of(T item) -> Self { Self.wrap(item) }
    fn get(self) -> T { self.value }
}
fn main() {
    let ticket = Ticket::<int>.wrap(item: 4);
    let amount = ticket.get();
    let copy = Ticket.copy_of(5);
    let other = copy.get();
}"""
        edit(53, sample)
        assert diagnostics(53) == []
        for use in ("wrap(item:", "copy_of(5)", "wrap(item)"):
            choices = at_label("completion", use)
            assert {item["label"] for item in choices} == {"copy_of", "wrap"}, (use, choices)
        for use in ("get();", "get();\n}"):
            choices = at_label("completion", use)
            assert {item["label"] for item in choices} == {"get", "value"}, (use, choices)
        assert at_label("definition", "wrap(item:")["range"]["start"] == position(sample, "wrap(T")
        assert len(at_label("references", "wrap(item:", context=dict(includeDeclaration=True))) == 3
        assert at_label("signatureHelp", "4);")["signatures"][0]["parameters"] == [{"label": "T item"}]
        sample = """trait Named {
    fn copy(self) -> Self { self }
    fn display(self, text tag) -> text { tag }
}
struct Ticket(int id);
impl Named for Ticket {}
impl Ticket { fn label(self) -> int { self.id } }
fn main() {
    let item = Ticket(4);
    let text_value = item.display(tag: "ok");
    let number = item.copy().label();
}"""
        edit(54, sample)
        assert diagnostics(54) == []
        assert at_label("definition", "display(tag:")["range"]["start"] == position(sample, "display(self")
        assert at_label("definition", "label();")["range"]["start"] == position(sample, "label(self")
        choices = at_label("completion", "display(tag:")
        assert {item["label"] for item in choices} == {"copy", "display", "id", "label"}, choices
        assert len(at_label("references", "display(tag:", context=dict(includeDeclaration=True))) == 2
        sample = """use std seq;
use std iter as it;
fn main() {
    let nums = it.range(end: 4, start: 1);
    let left = it.take::<int>(amount: 2, source: nums);
    let sum = seq.fold(step: |a, b| a + b, initial: 0, items: it.collect(left));
}"""
        edit(55, sample)
        assert diagnostics(55) == []
        assert at_label("signatureHelp", "4, start")["activeParameter"] == 1
        assert at_label("signatureHelp", "nums);")["activeParameter"] == 0
        assert at_label("signatureHelp", "a + b")["activeParameter"] == 2
        sample = sample.replace("source: nums", "here").replace("initial: 0", "other")
        edit(56, sample)
        # Consume the expected errors for completion holes before this
        # URI is closed and reopened with reused version numbers.
        assert diagnostics(56)
        for hole, wanted in [("here", "source:"), ("other", "initial:")]:
            options = [item for item in at_label("completion", hole) if item["label"].endswith(":")]
            assert [item["label"] for item in options] == [wanted], (hole, options)
            assert options[0]["insertText"] == wanted + " "
        sample = 'fn main() { print(value); }'
        edit(57, sample)
        assert diagnostics(57)
        assert not any(item["label"].endswith(":") for item in at_label("completion", "value"))

        send("textDocument/didClose", dict(textDocument=doc))
        assert diagnostics(None) == []
        assert main.read_text(encoding="utf-8") == src and day.read_text() == module
        assert not (folder / ".rustv").exists()
        # A nested repository must not inherit the outer manifest. A test
        # opened in tests/ can still navigate into its sibling src/library.
        child = folder / "nested"
        (child / "src").mkdir(parents=True)
        (child / "tests").mkdir()
        (child / ".git").write_text("gitdir: unused")
        lib = child / "src/lib.rv"
        lib.write_text("fn score(int n) -> int { n * 2 }\n")
        example = child / "tests/score.rv"
        body = "fn test_score() -> bool { score(3) == 6 }\n"
        example.write_text(body)
        target = example.as_uri()
        send("textDocument/didOpen", dict(textDocument=dict(uri=target, version=1, text=body)))
        assert diagnostics(1, target) == []
        found = ask("textDocument/definition", dict(textDocument=dict(uri=target), position=position(body, "score(3)", 1)))
        assert found["uri"] == lib.as_uri(), found
        changes = ask("textDocument/rename", dict(textDocument=dict(uri=lib.as_uri()),
                      position=position(lib.read_text(), "score"), newName="count"))["changes"]
        assert set(changes) == {target, lib.as_uri()}, changes
        send("textDocument/didClose", dict(textDocument=dict(uri=target)))
        assert diagnostics(None, target) == []
        # A closed test still belongs to the rename set even when the
        # application alone is selected for checking.
        closed = ask("textDocument/rename", dict(textDocument=dict(uri=lib.as_uri()),
                     position=position(lib.read_text(), "score"), newName="count"))["changes"]
        assert closed == changes, closed
        dep = folder / "dependency"
        dep.mkdir()
        (dep / "lib.rv").write_text("fn double(int n) -> int { n * 2 }")
        (folder / "RustV.toml").write_text('[dependencies]\nhelper = "dependency"\n')
        sample = "fn main() { let value = double(5); }"
        send("textDocument/didOpen", dict(textDocument=dict(uri=uri, version=38, text=sample)))
        assert diagnostics(38) == []
        assert at_label("prepareRename", "double") is None
        assert at_label("definition", "double")["uri"] == (dep / "lib.rv").as_uri()
        ask("textDocument/rename", dict(textDocument=doc, position=position(sample, "double"),
                                         newName="twice"), error=-32602)

        # Inlay positions use UTF-16 even when a binding follows an emoji.
        # A dependency edit invalidates the cached result for this document.
        sample = 'fn main() { print("🦉"); let value = double(5); let next = value; }'
        edit(39, sample)
        start = position(sample, "value", 5)
        end = position(sample, "next", 4)

        def hints(left=start, right=end):
            return ask("textDocument/inlayHint", dict(textDocument=doc,
                       range=dict(start=left, end=right)))

        assert hints() == [dict(position=start, label=": int", kind=1)], hints()
        assert hints(end, end) == []
        assert hints(start, position(sample, "}")) == [
            dict(position=start, label=": int", kind=1), dict(position=end, label=": int", kind=1)]
        dependency = (dep / "lib.rv").as_uri()
        send("textDocument/didOpen", dict(textDocument=dict(uri=dependency, version=1,
             text='fn double(int n) -> text { int_text(n) }')))
        assert hints() == [dict(position=start, label=": text", kind=1)]
        hover = ask("textDocument/hover", dict(textDocument=doc, position=position(sample, "value;")))
        assert hover["contents"]["value"].endswith("value: text"), hover
        send("textDocument/didChange", dict(textDocument=dict(uri=dependency, version=2),
                                             contentChanges=[dict(text="fn double(")]))
        assert hints() == []
        send("textDocument/didClose", dict(textDocument=dict(uri=dependency)))
        assert hints() == [dict(position=start, label=": int", kind=1)]
        assert (dep / "lib.rv").read_text() == "fn double(int n) -> int { n * 2 }"
        sample = """use sdk directory_reader as dr;
fn main() -> result<unit> {
    let stream = await_rust(dr.open(path(".")))?;
    let page = await_rust(dr.next(limit: 1, reader: stream))?;
    let count = list_len(page.entries);
    ok(())
}"""
        edit(40, sample)
        assert diagnostics(40) == []
        labels = [h["label"] for h in hints(position(sample, "fn main"), position(sample, "ok("))]
        assert labels == [": directory_reader.Reader", ": directory_reader.Batch", ": int"], labels
        hover = at_label("hover", "next(")
        assert "await_rust(directory_reader.next(" in hover["contents"]["value"], hover
        fields = at_label("completion", "entries")
        assert any(item["detail"] == "list<directory_reader.Entry> entries" for item in fields), fields[:3]
        edit(41, sample.replace("limit: 1", "limit: true"))
        issues = diagnostics(41)
        assert len(issues) == 1 and "expected `int`, found `bool`" in issues[0]["message"], issues

        sample = """use std csv as rows;
struct Bits<T: integer>(T value);
impl<T: integer + show> Bits<T> { fn label(self) -> text { f"{self.value}" } }
fn scale<U: float + show>(U value) -> U { -value }
fn main() {}"""
        edit(42, sample)
        assert diagnostics(42) == []
        for prefix, expected in (("integer + ", {"signed", "show", "send", "csv", "json"}),
                                 ("float + ", {"show", "send", "csv", "json"})):
            choices = ask("textDocument/completion", dict(
                textDocument=doc, position=position(sample, prefix, len(prefix))))
            names = {c["label"] for c in choices if c["kind"] == 14}
            assert names == expected, (prefix, names)
        edit(43, "fn mask<T: number>(T x) -> T { x & x } fn main() {}")
        issues = diagnostics(43)
        assert len(issues) == 1 and "declare `T: integer`" in issues[0]["message"], issues

        def actions(errors):
            return feature("codeAction", context=dict(diagnostics=errors))

        def edit_of(action):
            assert action["kind"] == "quickfix" and not action["isPreferred"], action
            change, = action["edit"]["changes"][uri]
            return change

        action, = actions(issues)
        assert edit_of(action) == dict(range=dict(start=dict(line=0, character=11),
                                                end=dict(line=0, character=17)), newText="integer")
        # Keep the exact same operator at exactly the same location.
        # A new document invalidates the previous compiler's suggestion.
        edit(44, "fn mask<T:  float>(T x) -> T { x & x } fn main() {}")
        assert actions(issues) == []
        assert len(diagnostics(44)) == 1
        sample = """use std csv as rows;
fn save<R>(list<R> data) -> result<text> { rows.encode(data) }
trait Named { fn label(self) -> text; }
fn helper<T: Named>(T x) {}
fn mask<A, B: show + number>(A y, B x) -> B { x & x }
fn compare<U: eq + show>(U x, U y) -> bool { x < y }
fn need<T>(T x) { helper(x); }
fn sign<T: eq + add + send>(T x) -> T { -x }
struct Bag<T>(T value);
impl<T> Bag<T> {
    fn clear(self) -> T { ~self.value }
    fn shift<U: show>(self, U count) -> U { count >> 1 }
}
fn main() {}"""
        edit(45, sample)
        errors = diagnostics(45)
        fixes = actions(errors)
        assert len(errors) == len(fixes) == 7, (errors, fixes)
        changes = [edit_of(action) for action in fixes]
        lines = sample.splitlines()
        for change in changes:
            start, end = (change["range"][key] for key in ["start", "end"])
            i = start["line"]
            assert end["line"] == i, change
            lines[i] = lines[i][:start["character"]] + change["newText"] + lines[i][end["character"]:]
        fixed = "\n".join(lines)
        assert "B: show + integer" in fixed and "U: ord + show" in fixed, fixed
        assert "save<R: csv>" in fixed, fixed
        assert "need<T: Named>" in fixed and "sign<T: send + signed>" in fixed, fixed
        assert "impl<T: integer>" in fixed and "shift<U: show + integer>" in fixed, fixed
        edit(46, fixed)
        assert diagnostics(46) == []
        assert actions(errors) == []
        # The check names the original module. Use the spelling in this file.
        day.write_text("""module sunrise;
pub trait Named { fn title(self) -> text; }
pub trait Ordered: Named + ord {}
pub fn label<T: Named>(T x) -> text { x.title() }
pub fn number<T: Ordered>(T x) -> int { 1 }
""", encoding="utf-8")
        qualified = """use local sunrise as day;
fn report<T: send>(T x) -> text { day.label(x) }
fn mask<T: day.Named + number>(T x) -> T { x & x }
fn amount<T: day.Named>(T x) -> int { day.number(x) }
fn total<T: send + day.Named + eq>(T x) -> int { day.number(x) }
fn both<T: eq + // keep this note
    add>(T x) -> T { -x }
fn main() {}"""
        edit(47, qualified)
        errors = diagnostics(47)
        assert len(errors) == 5, errors
        updates = [edit_of(action) for action in actions(errors)]
        assert {c["newText"] for c in updates} == {" + day.Named", "integer", "day.Ordered", "send + day.Ordered"}, updates
        (upgrade,) = [c for c in updates if c["newText"] == "day.Ordered"]
        assert upgrade["range"]["end"]["character"] - upgrade["range"]["start"]["character"] == len("day.Named")
        # Leave disconnected comments alone. Never turn a conflicting bound into a fix.
        assert all(c["range"]["start"]["line"] in (1, 2, 3, 4) for c in updates)
        edit(48, "trait Decimal: float {} fn mask<T: Decimal>(T x) -> T { x & x } fn main() {}")
        errors = diagnostics(48)
        assert len(errors) == 1 and "excludes" in errors[0]["message"] and not actions(errors), errors
        # Fix only the misspelling. The CLI and editor share the same location.
        sample = "fn mask<T: integre>(T x) -> T { x & x } fn main() {}"
        edit(49, sample)
        errors = diagnostics(49)
        assert len(errors) == 1 and "did you mean `integer`?" in errors[0]["message"], errors
        action, = actions(errors)
        assert action["isPreferred"]
        change, = action["edit"]["changes"][uri]
        assert change == dict(range=errors[0]["range"], newText="integer")
        edit(50, change["newText"], range=change["range"])
        assert diagnostics(50) == []
        edit(51, "fn mask<T: float + integre>(T x) -> T { x & x } fn main() {}")
        errors = diagnostics(51)
        assert len(errors) == 1 and not actions(errors), errors

        sample = 'fn greeting() -> text { "🌱"; // keep this comment\r\n} fn main() {}'
        edit(52, sample)
        errors = diagnostics(52)
        error, = errors
        assert error["code"] == "E0308" and "without a value" in error["message"], error
        note, = error["relatedInformation"]
        action, = actions(errors)
        assert action["isPreferred"]
        change, = action["edit"]["changes"][uri]
        span = dict(start=position(sample, ";"), end=position(sample, ";", 1))
        assert note["location"] == dict(uri=uri, range=span), note
        assert change == dict(range=span, newText=""), change
        edit(53, "", range=span)
        assert diagnostics(53) == []
        assert not actions(errors)
        edit(54, 'fn greeting() -> text { 7; } fn main() {}')
        errors = diagnostics(54)
        assert len(errors) == 1 and not actions(errors), errors
        edit(55, 'fn main() { let n = 3 // amount\n let m = n + 1; print(int_text(m)); }')
        errors = diagnostics(55)
        action, = actions(errors)
        assert action["isPreferred"], action
        change, = action["edit"]["changes"][uri]
        point = dict(line=0, character=len("fn main() { let n = 3"))
        assert change == dict(range=dict(start=point, end=point), newText=";"), change
        edit(56, ";", range=change["range"])
        assert diagnostics(56) == [] and not actions(errors)

        # Send changes without waiting for a check, then require the
        # diagnostic for the last version and the repair that follows.
        for version in range(57, 121):
            edit(version, f'fn main() {{ let n: int = {version}; }}')
        edit(121, 'fn main() { let n: int = false; }')
        edit(120, 'fn main() {}')
        error, = diagnostics(121)
        assert error["code"] == "E0308" and "bool" in error["message"], error
        edit(122, 'fn main() {}')
        assert diagnostics(122) == []
        sample = "enum Job { Send(int) } fn main() { let x = Jbo::Send(2); }"
        edit(123, sample)
        errors = diagnostics(123)
        error, = errors
        assert error["code"] == "E0412", error
        action, = actions(errors)
        span = dict(start=position(sample, "Jbo"), end=position(sample, "Jbo", 3))
        change, = action["edit"]["changes"][uri]
        assert change == dict(range=span, newText="Job"), change
        edit(124, "Job", range=span)
        assert diagnostics(124) == []
        # Same-named package imports keep independent definitions,
        # references and local aliases. The dependency keys stay unchanged.
        for name in ("east", "west"):
            directory = folder / name
            directory.mkdir()
            (directory / "lib.rv").write_text(f"""module config;
/// Settings from {name}.
pub struct Settings(int number);
fn parse(int n) -> int {{ n }}
pub fn load(int n) -> Settings {{ Settings(parse(n)) }}
""")
        (folder / "RustV.toml").write_text('[dependencies]\neast = "east"\nwest = "west"\n')
        sample = """use local east.config as east;
use local west.config as west;
fn main() {
    let home: east.Settings = east.load(4);
    let away: west.Settings = west.load(7);
    print(int_text(home.number + away.number));
}"""
        edit(125, sample)
        assert diagnostics(125) == []
        for name, binding in [("east", "home"), ("west", "away")]:
            dest = (folder / name / "lib.rv").as_uri()
            hits = ask("workspace/symbol", dict(query=f"{name}.config.Settings"))
            assert {h["name"] for h in hits} == {"Settings", "number"}, hits
            assert {h["location"]["uri"] for h in hits} == {dest}, hits
            for token in ("Settings", "load", "config", "number"):
                prefix = binding if token == "number" else name
                pos = position(sample, f"{prefix}.{token}", len(prefix) + 1)
                params = dict(textDocument=doc, position=pos)
                found = ask("textDocument/definition", params)
                assert found and found["uri"] == dest, (name, token, found)
                if token == "Settings":
                    hover = ask("textDocument/hover", params)
                    assert f"Settings from {name}." in hover["contents"]["value"], hover
                    refs = ask("textDocument/references", dict(params, context=dict(includeDeclaration=True)))
                    assert len(refs) == 4 and {r["uri"] for r in refs} == {uri, dest}, refs
                    assert ask("textDocument/prepareRename", params) is None
            assert at_label("prepareRename", f"{name}.Settings")["placeholder"] == name
            changes = at_label("rename", f"{name}.Settings", newName="current")["changes"]
            assert list(changes) == [uri] and len(changes[uri]) == 3, changes
            assert changes[uri][0]["range"]["start"] == position(sample, f"as {name}", 3), changes
        edits = at_label("rename", "home.number", newName="local_cfg")["changes"]
        assert len(edits[uri]) == 2 and len(edits) == 1, edits
        edit(126, sample.replace("west.load", "east.load"))
        assert diagnostics(126)
        sample = """use std webapp as site;
use std http as net;
use local west.config as hidden;
fn demo(net.Request request) {
    let marker = "🌻 net.html_reply()"; site.query(request.query); // site.single
    let ok(parts) = site.query("") else { return; }; site.single(parts, "a"); hidden.load(1); net.unknown();
    net.html_reply(200, body);
}
fn local(int site) { site.query(code); }
"""
        edit(127, sample)
        def sdk_names(start, end, error=None):
            return ask("rustv/sdkReferences", dict(textDocument=doc, range=dict(start=start, end=end)), error=error)
        start = position(sample, "net.Request")
        end = position(sample, "", len(sample))
        names = sdk_names(start, end)
        assert names == dict(names=["http.Request", "webapp.query", "webapp.single", "http.html_reply"], more=False), names
        assert sdk_names(position(sample, "🌻"), position(sample, "site.single(parts", 8)) == dict(
            names=["webapp.query"], more=False)
        assert sdk_names(position(sample, "fn local"), end) == dict(names=[], more=False)
        assert sdk_names(start, start) == dict(names=[], more=False)
        sdk_names({}, end, error=-32602)
        names = ["trim", "trim_start", "trim_end", "ascii_lower", "drop_chars",
                 "char_count", "take_chars", "byte_len", "starts_with"]
        sample = "use std text as t; fn main() { " + "".join(f"t.{name}();" for name in names) + " }"
        edit(128, sample)
        limited = sdk_names(position(sample, ""), position(sample, "", len(sample)))
        assert limited == dict(names=["text." + name for name in names[:8]], more=True), limited
        edit(129, " " * 65537)
        sdk_names(dict(line=0, character=0), dict(line=0, character=65537), error=-32602)
        # An invalid match in a proposed edit should explain both the enum
        # selector and the arm syntax. Only published diagnostics can edit.
        sample = 'use std webapp as w;\r\nfn code(w.Status s)->int { match s {\r\n'
        wrong = ('w.Status.Found => 200,  // 🌙\r\n    w.Status.NotFound => 404,\r\n'
                 '    w.Status.MethodNotAllowed => 405,\r\n    w.Status.Options => 204,')
        right = ('w.Status::Found { 200 }  // 🌙\r\n    w.Status::NotFound { 404 }\r\n'
                 '    w.Status::MethodNotAllowed { 405 }\r\n    w.Status::Options { 204 }')
        before = sample + '    '
        after = '\r\n} }\r\nfn main() {}\r\n'
        clean = before + right + after
        bad = before + wrong + after
        edit(130, clean)
        assert diagnostics(130) == []
        preview = check_edit(bad, version=130)
        issue = preview["after"]["items"][0]["diagnostic"]
        assert 'w.Status::Found { ... }' in issue["message"] and "trailing comma" in issue["message"], issue
        # Recovery must keep east.config and west.config distinct. A
        # spurious duplicate from either dependency would hide this fix.
        assert preview["after"]["total"] == 1, preview
        assert "fix" not in preview and check_edit(bad, version=130, includeFix=False) == preview
        previous = list(pending)
        verified = check_edit(bad, version=130, includeFix=True)
        fix = verified.pop("fix")
        assert verified == preview and "w.Status" in fix["title"], (verified, fix)
        # Correcting the syntax can uncover a type error hidden by the first diagnostic.
        hidden = bad.replace("200,", '"wrong",')
        blocked = check_edit(hidden, version=130, includeFix=True)
        assert blocked["after"]["total"] == 1 and "fix" not in blocked, blocked
        assert check_edit(clean, version=130, includeFix=True)["after"]["total"] == 0
        assert not [r for r in pending[len(previous):] if r.get("params", {}).get("diagnostics")], pending[len(previous):]
        assert feature("codeAction", context=dict(diagnostics=[issue])) == []
        edit(131, bad)
        errors = diagnostics(131)
        actions = feature("codeAction", context=dict(diagnostics=errors))
        assert len(actions) == 1, (errors, actions)
        change, = actions[0]["edit"]["changes"][uri]
        assert change == fix["edit"], (change, fix)
        assert change == dict(newText=right, range=dict(start=position(bad, "w.Status.Found"),
                                                       end=position(bad, "204,", 4))), change
        edit(132, clean)
        assert feature("codeAction", context=dict(diagnostics=errors)) == []
        assert diagnostics(132) == []
        edit(133, bad.replace("200,", "if true { 200 } else { 201 },"))
        errors = diagnostics(133)
        assert errors and feature("codeAction", context=dict(diagnostics=errors)) == [], errors
        part = clean.replace("::Found", ".Found")
        edit(134, part)
        errors = diagnostics(134)
        action, = feature("codeAction", context=dict(diagnostics=errors))
        assert action["edit"]["changes"][uri] == [dict(newText="::", range=dict(
            start=position(part, ".Found"), end=position(part, ".Found", 1)))], action
        # Repeated members of a bare receiver rank first. Preserve the
        # original list and payload, ignoring a shadow, fields, strings,
        # comments and later uses. A fully typed name still wins.
        def members(version, earlier, prefix="", head=""):
            code = ('use std text as t;\n' + head + 'fn main() {\n' + earlier + '\n  t.' + prefix +
                    '/*caret*/(" x "); t.trim_start(" y ");\n}\n')
            edit(version, code)
            return ask("textDocument/completion", dict(textDocument=doc, position=position(code, "/*caret*/")))

        original = members(135, "")
        assert original and all("sortText" not in c for c in original)
        prior = ('t.trim_end("1"); t.strip_prefix("2",""); t.trim_end("3");\n'
                 'print("t.trim_start"); // t.trim_start\nlocal.t.trim_start();')
        recent = members(136, prior)
        assert [c["label"] for c in recent[:2]] == ["trim_end", "strip_prefix"], recent[:3]
        assert [c.get("sortText") for c in recent[:3]] == ["00", "01", None], recent[:3]
        assert sorted(recent, key=lambda c: c.get("sortText", c["label"])) == recent
        assert {c["label"]: {k: v for k, v in c.items() if k != "sortText"} for c in recent} == {
            c["label"]: c for c in original}
        assert len(original) == len(recent)
        assert members(137, prior, "TR")[0]["label"] == "trim_end"
        assert members(138, prior, "trim")[0]["label"] == "trim"
        shadow = 'struct Wrap(int trim_start);\nfn other(Wrap t) -> int { t.trim_start }\n'
        assert members(139, "", head=shadow) == original
        assert members(140, 't.trim_end("x");\n' + 'print("x");\n' * 240) == original
        assert members(141, "") == original
        assert members(142, prior, "TrIM")[0]["label"] == "trim"
        # Edit checks own their request snapshot, while a following
        # completion and SDK selection must resolve the newer text.
        base = ('use std text as t;\nfn main(){ let total=3; print(int_text(total)); '
                'print(t.trim_end("🌕 ")); print(t.trim("hi")); }')
        edit(143, base)
        assert diagnostics(143) == []
        send("rustv/checkEdit", dict(textDocument=dict(uri=uri, version=143), includeFix=True,
                                     text=base.replace("int_text(total)", "int_text(totla)")), id="review-143")
        live = base.replace("trim_end", "trim_start")
        edit(144, live)
        current = ask("textDocument/completion", dict(textDocument=doc, position=position(live, 'trim("hi")')))
        assert current[0]["label"] == "trim_start", current[:2]
        selected = sdk_names(position(live, "t.trim_start"), position(live, '("🌕'))
        assert selected == dict(names=["text.trim_start"], more=False), selected
        held = wait(lambda r: r.get("id") == "review-143")["result"]
        assert held["version"] == 143 and held["before"]["total"] == 0 and held["after"]["total"] == 1, held
        assert held["fix"]["edit"]["newText"] == "total", held
        assert diagnostics(144) == []
        edit(145, 'fn main() { let n =')
        shutdown()
    finally:
        if proc.poll() is None:
            proc.kill()
        proc.wait()


with tempfile.TemporaryDirectory(prefix="RustV catalog ") as tmp:
    folder = Path(tmp).resolve()
    manual = folder / "manual"
    exercise(folder, target="playground")
    if cli.target_only:
        print("Target warnings, SDK metadata, shadowing and import positions passed")
        sys.exit(0)
    exercise(folder, manual=manual)
    data = manual / "compiled/manual.js"
    data.parent.mkdir(parents=True)
    data.write_text("const MANUAL = invalid;", encoding="utf-8")
    exercise(folder, manual=manual)
    doc = dict(name="seq.map", args=["items", "transform"], types=["list<T>", "fn(T) -> U"],
               returns="list<U>", summary="Current documentation", browser=True)
    for version, description in [("0.0.0", ""), ((root / "VERSION").read_text().strip(),
                                               "\n\nCurrent documentation\n\nPlayground supported")]:
        saved = dict(version=version, api=[
            None, dict(doc, name="seq.foreign_name"), doc,
            dict(doc, name="iter.scan", summary="stale"),
            dict(doc, args=["sequence", "transform"], summary="renamed argument"),
            dict(doc, returns="list<T>", summary="different return type"),
        ], apiFields={"http.Response": {"bogus": "int"}})
        data.write_text("const MANUAL = " + json.dumps(saved) + ";", encoding="utf-8")
        exercise(folder, manual=manual, description=description)
print("Embedded signatures, auto-imports and fields passed with absent, broken, stale and matching manuals")
with tempfile.TemporaryDirectory(prefix="RustV editor # 🌙 ") as tmp:
    exercise(Path(tmp).resolve())
print("LSP search, verified project renames, UTF-16 navigation, unsaved diagnostics and formatting passed")
