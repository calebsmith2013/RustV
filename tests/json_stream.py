# SPDX-License-Identifier: GPL-3.0-only
"""Check typed errors and every byte boundary of a record containing multibyte text."""
from pathlib import Path
from tempfile import TemporaryDirectory

from library_reference import run_reference
from module_examples import ROOT, STAGES, run

with TemporaryDirectory(prefix="RustV json ") as directory:
    work = Path(directory)
    for stage in STAGES:
        output = run(work, ROOT / "tests/json_stream.rv", stage)
        assert output == "$.items[1].quantity: expected int, found text at line 1 column 68\n茶🍵 123 4\n", output
    run_reference(STAGES[-1], work, "json", {
        "Read and change a nested value": 'stock/box {"stock/box":[5]}\n',
        "Read records one at a time": "4 4 11 8\n",
        "Feed a stream in chunks": "123 4 0\n",
        "Exchange JSON Lines": "milk\n",
    })
print("JSON paths, typed streams, chunk boundaries and four reference examples passed")
