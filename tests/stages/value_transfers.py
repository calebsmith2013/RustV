# SPDX-License-Identifier: GPL-3.0-only
"""Ordinary argument snapshots remain visible across repeated and failed calls."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program


def emitted(driver, source, mode):
    output = work / "generated.rs"
    subprocess.run([driver, mode, source, "-o", output], check=True, timeout=60)
    return output.read_text(encoding="utf-8")


with TemporaryDirectory(prefix="RustV value transfer ") as folder:
    work = Path(folder)
    source = ROOT / "tests/programs/language/value_transfers.rv"
    for mode in ("emit-sync", "emit-module"):
        code, = set(emitted(driver, source, mode) for driver in STAGES)
        # emit-module builds records directly. The synchronous backend
        # calls their constructors, with the same argument ownership.
        duplicate, nested = (("rv_Pair(Clone::clone(&p_label),p_label)", "rv_Pair(p_front,")
                             if mode == "emit-sync" else
                             ("rv_Pair { p_first: Clone::clone(&p_label),p_second: p_label }",
                              "rv_Pair { p_first: p_front,"))
        for call in ("rv_append(p_rows,3u64)", "rv_last(4u64,p_rows)", "p_add(p_rows,p_i)",
                     "rv_add_unit(p_batch,2u64,())", "rv_add_unit(p_input.p_rows,p_n,())",
                     "rv_repeat(Clone::clone(&p_input.p_rows),p_input.p_rows)", "rv_split(p_input)",
                     "rv_checked(p_rows,false)", "(p_log).rv_add(6u64)", "rv_suffix(p_line,",
                     "rv_append(p_computed,RvAdd::rv_plus(p_i,1u64))", "rv_last((p_n / 2u64),p_computed)",
                     "Result::Ok(p_items)", "return p_items;",
                     duplicate, "rv_Message::v_Value(p_label)",
                     "(rv_Message::v_Value(p_label),RvAdd::rv_plus(p_pos,1u64),)",
                     "(RvAdd::rv_plus(p_left,Clone::clone(&p_right)),p_right,)",
                     "let __arg_1 = Clone::clone(&p_suffix); let __arg_0 = Clone::clone(&p_original);",
                     "(p_first,p_last,)", "rv_append(p_items,p_value)", "rv_append(p_items,7u64)",
                     nested, "rv_suffix(p_back,", "rv_suffix(Clone::clone(&p_saved),",
                     "rv_repeat(Clone::clone(&p_items),"):
            assert call in code, (mode, call)
        for call in ("rv_consume_queue(p_reserved,p_id)", "rv_consume_queue(Clone::clone(&p_saved),p_id)",
                     "rv_paired(Clone::clone(&p_original),Clone::clone(&p_original))",
                     "rv_consume_queue(Clone::clone(&p_shared),p_i)"):
            assert call in code, (mode, call)
        for name in ("available", "response", "rejected"):
            assert f"= (p_{name}) else" in code, (mode, name)
        for name in ("original_queue", "fallback", "repeated"):
            assert f"= (Clone::clone(&p_{name})) else" in code, (mode, name)
        # Only a simple subscript independent of the overwritten value
        # can accompany the move. A local try still needs the old list.
        assert code.count("rv_append(p_indexed,") == 1, mode
        assert code.count("rv_append(Clone::clone(&p_indexed),") == 1, mode
        assert "rv_checked(Clone::clone(&p_indexed)," in code, mode
        assert any("rv_last(" in row and ",p_indexed)" in row for row in code.splitlines()), mode
        assert code.count("rv_checked(p_computed,") == 2, mode
        assert "rv_suffix(Clone::clone(&p_prefix)," in code, mode
        # Independent variant fields allow a move. Repeated arguments
        # and a failed call inside a local try must preserve the input.
        assert code.count("rv_revise(p_history,") == 3, mode
        assert code.count("rv_revise(Clone::clone(&p_history),") == 2, mode
        # A complete byte literal does not read the local named b. A
        # local try block can still observe b if the call fails.
        assert code.count("rv_byte_step(p_b,") == 2, mode
        assert code.count("rv_byte_step(Clone::clone(&p_b),") == 1, mode
        # The async adapter lends the original list on each invocation.
        # The call must still snapshot its contents before appending.
        captured = "(*p_again)" if mode == "emit-module" else "p_again"
        for call in ("rv_checked(Clone::clone(&p_rows),true)", "rv_maybe(Clone::clone(&p_rows))",
                     "rv_repeat(Clone::clone(&p_rows),Clone::clone(&p_rows))",
                     f"rv_append(Clone::clone(&{captured}),8u64)",
                     "rv_append(Clone::clone(&p_rows),(RvList::len(&p_rows)",
                     "rv_suffix(Clone::clone(&p_line),Clone::clone(&p_line))"):
            assert call in code, (mode, call)
    program(work, source, "transfers ok\n")

    source = (Path(__file__).resolve().parents[1] / "programs/language/return_imports.rv")
    for mode in ("emit-sync", "emit-module"):
        code, = set(emitted(driver, source, mode) for driver in STAGES)
        # Imported calls can consume their last input. A local method or
        # a field sharing a module alias must still preserve its receiver.
        for call in ("text::rv_view(p_value)", "text::rv_view(p_source)",
                     "text::rv_view(p_label)", "text::rv_view(Clone::clone(&p_line))",
                     "bytes::rv_utf8_lossy(p_data)",
                     "rv_join(Clone::clone(&p_left.p_value))",
                     "rv_join(Clone::clone(&p_right.p_value))",
                     "rv_join(Clone::clone(&p_other.p_utf8.p_value))"):
            assert call in code, (mode, call)
    program(work, source, "import transfers ok\n")

    source = ROOT / "tests/programs/language/branch_transfers.rv"
    for mode in ("emit-sync", "emit-module"):
        code, = set(emitted(driver, source, mode) for driver in STAGES)
        # The guard borrows the payload until the selected arm owns it.
        # Locals from an enclosing block still need their snapshots.
        for name in ("packet", "input", "row", "later"):
            assert f"match p_{name} " in code, (mode, name)
        for name in ("saved", "prior", "original", "captured_packet"):
            assert f"match Clone::clone(&p_{name})" in code, (mode, name)
        for fragment in ("rv_wrap(Clone::clone(&p_payload))", "Result::Ok(p_payload)",
                         "rv_wrap(p_other)", "Result::Err(p_problem)",
                         "rv_wrap(Clone::clone(&p_item))", ",p_item,)",
                         "rv_wrap(p_local)", "rv_wrap(Clone::clone(&p_outer))",
                         "rv_wrap(Clone::clone(&p_lasting))", "rv_wrap(Clone::clone(&p_message))"):
            assert fragment in code, (mode, fragment)
    program(work, source, "branch transfers ok\n")

    source = (Path(__file__).resolve().parents[1] / "programs/language/write_inputs.rv")
    for mode in ("emit-sync", "emit-module"):
        code, = set(emitted(driver, source, mode) for driver in STAGES)
        # Only the last complete input can move. The loop owns "group"
        # each iteration but needs the previous "words" for the next one.
        for transfer in ("let mut p_items = p_initial;", "let arg = p_payload;",
                         "let arg = p_extras;", "let args = (p_key,p_label);",
                         "let arg = p_group;", "let arg = p_item;"):
            assert transfer in code, (mode, transfer)
        for name in ("root", "word", "words", "label", "copy", "name"):
            assert f"let arg = Clone::clone(&p_{name});" in code, (mode, name)
        assert "let mut p_other = Clone::clone(&p_original);" in code
    program(work, source, "write inputs ok\n")
print("Local transfers, escaped aliases, duplicate inputs, callbacks and partial assignments passed")
