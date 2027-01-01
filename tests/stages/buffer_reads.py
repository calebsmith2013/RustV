# SPDX-License-Identifier: GPL-3.0-only
"""Verify direct text, byte and record reads preserve value semantics."""
from pathlib import Path
import subprocess
import tempfile

from module_examples import ROOT, STAGES, program

source = ROOT / "tests/programs/collections/buffer_reads.rv"
with tempfile.TemporaryDirectory(prefix="buffer snapshots ") as tmp:
    work = Path(tmp)
    module = work / "module.rs"
    previous = None
    for stage in STAGES:
        subprocess.run([stage, "emit-module", source, "-o", module], check=True)
        code = module.read_text(encoding="utf-8")
        assert previous in (None, code), stage
        previous = code

        def body(name):
            return code.split(f"fn rv_{name}(", 1)[1].split("\n}", 1)[0]

        for name in ("score", "sample"):
            assert "let p_item = RvList::element_ref(&" in body(name), body(name)
        for name in ("snapshot", "saved", "captured", "changed"):
            assert ".element(" in body(name), body(name)
        assert "match String::as_str(&p_row.p_label)" in body("literal_cases")
        assert "match String::as_str(&p_title)" in body("edit_body")
        assert "match String::as_str(&(Clone::clone(&p_title)))" in body("edit_guard")
        storage = body("text_storage")
        assert "rv_bytes(" not in storage and storage.count("rv_prefix(") == 1, storage
        assert storage.count("str::as_bytes(") >= 3 and "String::as_bytes(&(" in storage, storage
        assert "String::as_str(&p_row.p_label)" in storage, storage
        assert "String::as_str(RvList::element_ref(&p_names," in storage, storage
        temporary = body("measure_temporary")
        assert "String::len(&(" in temporary and temporary.count("rv_prefix(") == 1, temporary
        assert "rv_byte_len" not in temporary, temporary
        assert "Clone::clone" not in body("predicates"), body("predicates")
        assert "String::as_str(&p_item.p_label)" in body("score"), body("score")
        assert "rv_starts_with(Clone::clone(&p_title)" in code
        assert "rv_ends_with(Clone::clone(&p_page)" in code
    program(work, source, "buffer reads agree\n")
print("Verified borrowed buffer and record reads, escaping values and snapshot order")
