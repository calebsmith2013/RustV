# SPDX-License-Identifier: GPL-3.0-only
"""Generate typed references for callable standard exports. Never invoke them."""
import argparse
from collections import defaultdict
from pathlib import Path
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
# Special forms, constructors and in-place operations require call syntax.
CALL_ONLY = set("""
await_rust borrow byte_replace embed_bytes embed_text err list list_dedup list_extend
list_insert list_pop list_remove list_replace list_reverse list_sort list_sort_unstable
list_split_off list_swap list_swap_remove list_truncate map map_clear map_set map_take
none ok owned push put rust_result sdk_path set set_clear set_insert set_remove some
sorted_by sorted_with text_append text_clear text_push_codepoint
""".split())


def catalog():
    modules = defaultdict(list)
    for row in (ROOT / "bootstrap/standard.api").read_text(encoding="utf-8").splitlines():
        if not row or row.startswith("#"):
            continue
        module, name, *fields = row.split("\t")
        if name[0].isupper() or module.startswith("sdk/"):
            continue
        if module == "core" and name in CALL_ONLY:
            continue
        if fields[0].startswith("<"):
            fields.pop(0)
        # Most parameters accept an integer. Const lengths and stream
        # interfaces need concrete witnesses, including in nested results.
        if module == "streams":
            concrete = {"R": "streams.Memory", "W": "streams.Sink"}
        elif module == "core" and name.startswith("array_"):
            concrete = {"N": "4"}
        else:
            concrete = {}
        fallback = "SampleRow" if module == "csv" else "int"
        output, *args = [re.sub(r"\b[A-Z]\b", lambda m: concrete.get(m[0], fallback),
                                 t.replace("mut fn", "fn")) for t in fields]
        target = name if module == "core" else f"{module}.{name}"
        if target == "csv.columns":
            target += "::<SampleRow>"
        modules[module].append(f"let value_{name}: fn({', '.join(args)}) -> {output} = {target};")
    return modules


def source(modules):
    heads = [f"use std {module};" for module in modules if module not in {"core", "lantern"}]
    heads.extend(["use lantern;", "csv struct SampleRow(int count);"])
    bodies = [f"fn check_{module}() {{\n" + "\n".join(lines) + "\n}" for module, lines in modules.items()]
    return "\n".join([*heads, *bodies, "fn main() {}", ""])


def check(drivers, engine):
    modules = catalog()
    embedded = modules.pop("engine")
    with tempfile.TemporaryDirectory(prefix="RustV reference catalog ") as tmp:
        work = Path(tmp)
        native = work / "native.rv"
        native.write_text(source(modules), encoding="utf-8")
        host = work / "host.rv"
        host.write_text("use lantern engine;\nfn main() {\n" + "\n".join(embedded) + "\n}\n",
                        encoding="utf-8")
        compiled = work / "callbacks.rs"
        emissions = set()
        for driver in drivers:
            subprocess.run([driver, "check", "--fast", native], check=True, timeout=180)
            subprocess.run([driver, "emit-sync", host, "-o", compiled], check=True, timeout=90)
            emissions.add(compiled.read_bytes())
        assert len(emissions) == 1
        subprocess.run([drivers[-1], "check", native], check=True, timeout=240)
        if engine:
            subprocess.run(["rustc", "--edition=2021", "--crate-type=lib", "--emit=metadata",
                            "-A", "warnings", "--extern", f"lantern_engine={engine / 'liblantern_engine.rlib'}",
                            "-L", engine, compiled, "-o", work / "callbacks.rmeta"],
                           check=True, timeout=180)
        print(f"Checked {sum(map(len, modules.values()))} native function references and "
              f"{'compiled' if engine else 'translated'} {len(embedded)} engine references")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("drivers", type=Path, nargs="*")
    cli.add_argument("--engine", type=Path, help="Lantern host libraries for a backend check")
    args = cli.parse_args()
    check(args.drivers or [ROOT / "build" / f"rustv{i}" for i in range(3)], args.engine)
