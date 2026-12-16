# SPDX-License-Identifier: GPL-3.0-only
"""Check copy elision and snapshots when a later argument mutates the input."""
from pathlib import Path
import subprocess
import tempfile

from library_reference import run_reference
from module_examples import ROOT, STAGES, program


with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    source = ROOT / "tests/borrowed_reads.rv"
    generated = work / "module.rs"
    expected = None
    for stage in STAGES:
        subprocess.run([stage, "emit-module", source, "-o", generated], check=True)
        module = generated.read_text(encoding="utf-8")
        assert expected in (None, module)
        expected = module
        for name in ("byte_at", "whitespace_width", "list_get", "list_first", "list_last",
                     "list_contains", "map_get", "map_contains", "map_len", "set_contains", "set_len"):
            assert f"RvRead::rv_{name}(&p_page." in module, name
        for name, target in [("byte_at", "data"), ("list_get", "names"),
                             ("map_get", "table"), ("set_contains", "colors")]:
            assert f"rv_{name}(Clone::clone(&p_{target})," in module, name
        assert module.count("RvList::element_ref(&p_page.p_names,") == 2
        assert module.count("RvList::element_ref(&p_words,") == 3
        assert "(p_words).element(0u64)" in module
        assert "(Clone::clone(&p_words)).element(" in module
        assert '[String::as_str(&p_key),"雪",String::as_str(&p_row.0)].join(":")' in module
        assert "RvList::<String>::as_slice(&p_page.p_names).join(String::as_str(&p_row.0))" in module
        assert "rv_text_join(Clone::clone(&p_names)," in module
        assert "Box::pin(rv_fixed(" not in module
        assert "Box::pin(rv_index(" in module
        assert "Clone::clone(&p_sought)" not in module
        assert "Clone::clone(&p_pick)" not in module
        assert "Clone::clone(&p_a)" not in module
        assert 'String::push_str(&mut p_title,":")' in module
        assert "String::push_str(&mut p_title,String::as_str(&p_row.0))" in module
        assert "String::push_str(&mut p_title,String::as_str(&p_key))" in module
        assert "let text = Clone::clone(&p_title)" in module
        assert module.count("let suffix = String::as_str(RvList::element_ref(&p_labels,") == 2
    program(work, source, "11\n")

    text_bytes = ROOT / "tests/text_bytes.rv"
    for stage in STAGES:
        subprocess.run([stage, "emit-module", text_bytes, "-o", generated], check=True)
        module = generated.read_text(encoding="utf-8")
        assert "RvRead::rv_text_byte_at(&p_label.p_name,p_i)" in module
        assert "rv_text_byte_at(Clone::clone(&p_word)," in module
    program(work, text_bytes, "UTF-8 bytes ok\n")
    run_reference(STAGES[-1], work, "core", {"Inspect the UTF-8 bytes of text": "195\n169\n256\n"})

    shadow = work / "shadow.rv"
    shadow.write_text("""
fn byte_at(int i, int n) -> int { if i == 0 { n } else { byte_at(i - 1, n + 1) } }
fn text_byte_at(text s, int n) -> int { n + 1 }
fn map_len(text s) -> int { 3 }
fn set_len(int n) -> bool { n == 5 }
fn text_join(list<text> parts, text sep) -> text { "user" }
fn main() -> result<unit> {
    let i = 2;
    let s = "word";
    let n = byte_at(i, 3);
    if text_byte_at(s, 2) != 3 || !set_len(n) || map_len(s) != 3 { return err("shadowed"); }
    if text_join([s, s], "-") != "user" { return err("join shadowed"); }
    ok(())
}
""", encoding="utf-8")
    program(work, shadow, "")

print("Direct byte, list, set and map reads preserve snapshots, recursion and shadowing")
