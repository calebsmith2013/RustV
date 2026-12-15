# SPDX-License-Identifier: GPL-3.0-only
"""Compare RustV fixed-column CSV with Python and check atomic file behavior."""
import csv
from pathlib import Path
import random
import subprocess
import tempfile

from library_reference import run_reference
from module_examples import ROOT, STAGES, SUFFIX, run


with tempfile.TemporaryDirectory(prefix="RustV typed records ") as tmp:
    work = Path(tmp)
    app = work / ("record" + SUFFIX)
    (work / "bad.csv").write_bytes(b"name,count\nbroken,oops\nafter,7\n")
    for driver in STAGES:
        assert run(work, ROOT / "tests/csv_typed.rv", driver) == (
            'CSV record 3 field "count": expected an integer\ntyped CSV ok\n')
        subprocess.run([driver, "build", ROOT / "tests/csv_records.rv", "-o", app],
                       check=True, timeout=180)
        assert subprocess.check_output([app], cwd=work, timeout=30) == (
            b'CSV record 2 field "count": expected an integer\n')
        assert (work / "typed.csv").read_bytes() == b'name,count\n"green\ntea",3\nmilk,4\n'
        assert (work / "plain.csv").read_bytes() == b"pear,12\n"
        for body, message in (
            ("csv struct Empty();", "at least one column"),
            ("csv struct Bad(list<int> items);", "CSV field items"),
            ("fn main() { let items = csv.columns::<A, B>(); }", "typed CSV expects 1"),
        ):
            source = work / "bad.rv"
            source.write_text(f"use std csv;\n{body}\n", encoding="utf-8")
            result = subprocess.run([driver, "emit-module", source, "-o", work / "bad.rs"],
                                    capture_output=True, text=True, timeout=30)
            assert result.returncode and message in result.stderr, (driver, result)

    run_reference(STAGES[-1], work, "csv", {
        "Decode named columns": "item count region\ntea 3\nmilk 7\nsaved\n",
        "Use a different delimiter": "30\n",
        "Stream typed records": "10 sold\n",
    })

    # Reordered headers, extra columns, embedded quotes, CRLF and Unicode.
    rng = random.Random(1035)
    rows = []
    with (work / "source.csv").open("w", encoding="utf-8", newline="") as out:
        data = csv.writer(out)
        data.writerow(["amount", "unused", "note", "name"])
        for index in range(512):
            text = "".join(rng.choices('A, BC\r\n"茶🌱\t', k=rng.randrange(20)))
            note = str(index) if rng.getrandbits(1) else ""
            amount = str(rng.randrange(2**64))
            data.writerow([amount, "extra", note, text])
            rows.append([text, amount, note])

    project = work / "project"
    project.mkdir()
    module = project / "stock.rv"
    module.write_text("module stock;\nuse std csv;\npub csv struct Row(text name, int amount, option<text> note);\n",
                      encoding="utf-8")
    main = project / "main.rv"
    main.write_text("""use std csv;
use local stock;
fn main() -> result<unit> {
    let spec = csv.dialect();
    let input = csv.reader(some(path("source.csv")), spec)?;
    let output = csv.writer(some(path("result.csv")), spec)?;
    while let some(item) = csv.read_record::<stock.Row>(input)? {
        csv.write_record(output, item)?;
    }
    csv.finish(output)
}
""", encoding="utf-8")
    subprocess.run([STAGES[-1], "build", project, "-o", app], check=True, timeout=180)
    subprocess.run([app], cwd=work, check=True, timeout=30)
    with (work / "result.csv").open(encoding="utf-8", newline="") as out:
        assert list(csv.reader(out)) == [["name", "amount", "note"], *rows]
print("CSV schemas, diagnostics, indexed streams, failed writes and 512 cross-language rows passed")
