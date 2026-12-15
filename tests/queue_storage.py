# SPDX-License-Identifier: GPL-3.0-only
"""Check queue storage reuse with a host type that counts clones."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, SUFFIX

SOURCE = ROOT / "core/collections.rv"

with TemporaryDirectory(prefix="RustV queue storage ") as directory:
    work = Path(directory)
    output = work / "collections.rs"
    modules = set()
    for driver in STAGES:
        subprocess.run([driver, "emit-sync", SOURCE, "-o", output], check=True, timeout=90)
        modules.add(output.read_bytes())
    assert len(modules) == 1
    output.write_bytes(modules.pop() + b"\n" + Path(__file__).with_suffix(".rs").read_bytes())
    app = work / ("queue" + SUFFIX)
    subprocess.run(["rustc", "--edition=2021", "-Dwarnings", output, "-o", app],
                   check=True, timeout=120)
    subprocess.run([app], check=True, timeout=60)
