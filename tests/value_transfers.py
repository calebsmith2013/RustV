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
    source = ROOT / "tests/value_transfers.rv"
    for mode in ("emit-sync", "emit-module"):
        code, = set(emitted(driver, source, mode) for driver in STAGES)
        for call in ("rv_append(p_rows,3u64)", "rv_last(4u64,p_rows)", "p_add(p_rows,p_i)",
                     "rv_checked(p_rows,false)", "(p_log).rv_add(6u64)", "rv_suffix(p_line,",
                     "Result::Ok(p_items)", "return p_items;"):
            assert call in code, (mode, call)
        for call in ("rv_checked(Clone::clone(&p_rows),true)", "rv_maybe(Clone::clone(&p_rows))",
                     "rv_repeat(Clone::clone(&p_rows),Clone::clone(&p_rows))",
                     "rv_append(Clone::clone(&p_again),8u64)",
                     "rv_append(Clone::clone(&p_rows),(RvList::len(&p_rows)",
                     "rv_suffix(Clone::clone(&p_line),Clone::clone(&p_line))"):
            assert call in code, (mode, call)
    program(work, source, "transfers ok\n")
print("Local transfers, escaped aliases, duplicate inputs, callbacks and partial assignments passed")
