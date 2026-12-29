# SPDX-License-Identifier: GPL-3.0-only
"""Check projected field reads and snapshots across a later mutation."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import program, run, STAGES, SUFFIX


def translate(source):
    emitted = set()
    for stage in STAGES:
        subprocess.run([stage, "emit-module", source, "-o", module], check=True, timeout=60)
        emitted.add(module.read_text(encoding="utf-8"))
    assert len(emitted) == 1, source
    return emitted.pop()


with TemporaryDirectory(prefix="RustV indexed reads ") as folder:
    work = Path(folder)
    module = work / "items.rs"
    source = (Path(__file__).resolve().parents[1] / "programs/collections/indexed_reads.rv")
    code = translate(source)
    inspect = code.split("fn rv_inspect(", 1)[1].split("\n}", 1)[0]
    assert ".element(" not in inspect and "Clone::clone" not in inspect, inspect
    assert "RvList::element_ref(&p_rows,p_i).p_label.p_id" in inspect
    assert 'RvRead::rv_text_byte_at("雪",p_i)' in inspect
    assert 'RvRead::rv_text_byte_at("雪",3u64)' in inspect
    assert "RvRead::rv_text_byte_at(String::as_str(RvList::element_ref(&p_words,p_i))," in inspect
    assert "Clone::clone(&RvList::element_ref(&p_values,p_i).p_payload)" in code
    assert "RvList::element_ref(&p_table,0u64).0" in code
    assert "match String::as_str(RvList::element_ref(&p_words,p_i))" in code
    assert ".element(0u64)).rv_title()" in code
    assert "(Clone::clone(&p_rows)).element(" in code
    assert "rv_text_byte_at((p_words).element(2u64)" in code
    assert code.count("RvList::element_ref(&p_parts,") == 6
    assert "(p_checked).element(0u64)" in code
    assert "(Clone::clone(&p_checked)).element(" in code
    assert code.count("rv_text_join(") == 2
    program(work, source, "indexed reads agree\n")

    # Masked offsets can borrow the list or array. A callback in the
    # index must still observe the collection as it was before the call.
    source = source.with_name("grouped_index.rv")
    code = translate(source)
    assert "let p_value = (p_table).element(" in code
    assert "let p_left = (p_words).element(" in code
    assert "let p_right = (p_words).element(" in code
    assert "let p_shifted = (p_words).element(" in code
    assert "let p_before = (Clone::clone(&p_values)).element(" in code
    program(work, source, "grouped reads agree\n")

    source = source.with_name("local_lists.rv")
    code = translate(source)
    for local in ("values", "records", "labels", "names", "words", "groups", "part"):
        assert f"let mut p_{local} = Vec::<" in code, local
    for shared in ("kept", "modified", "outer", "saved", "rows", "taken", "sent"):
        assert f"let mut p_{shared} = RvList::<" in code, shared
    assert "RvList::slice_ref(&p_records,p_j).p_label" in code
    assert "Vec::push(&mut p_values,arg)" in code
    assert "Vec::len(&p_labels)" in code
    assert "RvList::from_vec(p_values)" in code
    assert "return RvList::from_vec(p_labels);" in code
    assert "RvList::from_vec(__items)" in code
    program(work, source, "local lists ok\n")

    # A local vector and a shared list must check the same bounds.
    bounds = work / "bounds.rv"
    bounds.write_text("""fn main() {
    let mut xs = list<int>();
    push(xs, 7);
    let past = xs[1];
    print(int_text(past));
}
""", encoding="utf-8")
    assert "RvList::slice_ref(&p_xs,1u64)" in translate(bounds)
    app = work / ("bounds" + SUFFIX)
    subprocess.run([STAGES[-1], "build", bounds, "-o", app], check=True, timeout=180)
    result = subprocess.run([app], capture_output=True, timeout=30)
    assert result.returncode and b"list index out of bounds" in result.stderr, result

    # Only the selected JSON node needs to escape. Preserve a snapshot
    # of the entire input if computing the key can replace that input.
    source = work / "json.rv"
    source.write_text(r'''use std json as data;
fn key(mut fn() -> text read) -> text { read() }
fn field(list<data.Value> values, list<text> keys) -> option<data.Value> {
    data.get(values[0], keys[0])
}
fn main() -> result<unit> {
    let mut items = [data.parse("{\"n\":7}")?];
    let labels = ["n"];
    let seven = data.value(7)?;
    if field(items, labels) != some(seven) { return err("key"); }
    let empty = data.parse("{}")?;
    let old = data.get(items[0], key(|| { items[0] = empty; "n" }));
    if old != some(seven) || field(items, labels) != none() { return err("snapshot"); }
    ok(())
}
''', encoding="utf-8")
    code = translate(source)
    assert "Value::get(RvList::element_ref(&p_values,0u64), String::as_str(RvList::element_ref(" in code
    assert "rustv_modules::json::rv_get(" in code
    assert run(work, source) == ""
print("Checked indexed field, text, binary and JSON reads, nested values and snapshots")
