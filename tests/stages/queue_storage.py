# SPDX-License-Identifier: GPL-3.0-only
"""Check queue storage reuse with a host type that counts clones."""
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, SUFFIX

SOURCE = ROOT / "core/collections/collections.rv"
HOST = ROOT / "core/runtime/shared_dispatch.rv"
TIMERS = ROOT / "core/runtime/timer_queue.rv"

with TemporaryDirectory(prefix="RustV queue storage ") as directory:
    work = Path(directory)
    output = work / "collections.rs"
    modules = set()
    for driver in STAGES:
        subprocess.run([driver, "emit-sync", SOURCE, HOST, TIMERS, "-o", output], check=True, timeout=90)
        modules.add(output.read_bytes())
    assert len(modules) == 1
    probe = ROOT / "tests/programs/concurrency/queue_storage.rv"
    host = subprocess.check_output([STAGES[0], "project", "lower", probe], timeout=90)
    output.write_bytes(modules.pop() + b"\n" + host)
    app = work / ("queue" + SUFFIX)
    subprocess.run(["rustc", "--edition=2021", "-Dwarnings", output, "-o", app],
                   check=True, timeout=120)
    subprocess.run([app], check=True, timeout=60)
