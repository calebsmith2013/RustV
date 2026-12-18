# SPDX-License-Identifier: GPL-3.0-only
"""Run a standard library program on each stage and as a synchronous Rust module."""
import os
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
STAGES = [Path(p).resolve() for p in sys.argv[1:]] or [ROOT / "build" / f"rustv{i}" for i in range(3)]
SUFFIX = ".exe" if os.name == "nt" else ""


def run(work, source, driver=None, *, args=()):
    app = work / ("example" + SUFFIX)
    subprocess.run([driver or STAGES[-1], "build", source, "-o", app], check=True, timeout=180)
    return subprocess.check_output([app, *args], encoding="utf-8", timeout=30)


def program(work, source, expected, *, fallible=True):
    emitted = []
    for stage in STAGES:
        output = run(work, source, stage)
        assert output == expected, (stage, source, output, expected)
        if len(STAGES) == 3:
            host = work / "host.rs"
            subprocess.run([stage, "emit-sync", source, "-o", host], check=True, timeout=45)
            emitted.append(host.read_bytes())
    if emitted:
        assert len(set(emitted)) == 1, source
        with host.open("a", encoding="utf-8") as file:
            # Only a result-returning main needs the host to check for failure.
            check = ".unwrap()" if fallible else ""
            file.write(f"\nfn main() {{ rustv::rv_main(){check}; }}\n")
        app = work / ("host" + SUFFIX)
        subprocess.run(["rustc", "--edition=2021", "-A", "warnings", host, "-o", app],
                       check=True, timeout=120)
        assert subprocess.check_output([app], encoding="utf-8", timeout=30) == expected


def examples(work, module, minimum):
    doc = (ROOT / f"docs/api/{module}.md").read_text(encoding="utf-8")
    pairs = re.findall(r"^```rustv playground\n(.*?)^```\n\n```text\n(.*?)^```$", doc, re.M | re.S)
    assert len(pairs) >= minimum, (module, len(pairs))
    for example, expected in pairs:
        source = work / "main.rv"
        source.write_text(example, encoding="utf-8")
        output = run(work, source)
        assert output == expected, (module, example, output, expected)
    return len(pairs)
