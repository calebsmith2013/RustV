# SPDX-License-Identifier: GPL-3.0-only
"""Run every downloadable exercise in its starter and solved forms."""
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
DRIVER = Path(os.environ.get("RUSTV_DOCS_SDK", BUILD)).resolve() / ("rustv1.exe" if os.name == "nt" else "rustv1")
SITE = BUILD / "site"
script = (SITE / "compiled/manual.js").read_text(encoding="utf8")
lessons = json.loads(script.split(" = ", 1)[1].strip().removesuffix(";"))["lessons"]
answers = (ROOT / "tests/lesson_solutions.rv").read_text(encoding="utf8")


def invoke(command, folder):
    return subprocess.run([DRIVER, command, folder], cwd=folder, capture_output=True,
                          encoding="utf8", timeout=120)


total = 0
for lesson in lessons:
    checks = lesson.get("checks")
    if not checks:
        continue
    key = lesson["id"]
    with tempfile.TemporaryDirectory(prefix=f"Lesson {key} ") as tmp:
        folder = Path(tmp)
        with zipfile.ZipFile(SITE / f"read/programs/{key}-tests.zip") as archive:
            assert archive.testzip() is None
            archive.extractall(folder)
        start = invoke("test", folder)
        assert start.returncode and "FAILED  test_" in start.stderr and "test suite failed" in start.stderr, (key, start)
        assert re.search(r"\.rv:\d+:\d+: expected ", start.stderr), (key, start)
        assert "panicked at" not in start.stderr, (key, start)
        main = folder / "main.rv"
        pattern = re.compile(rf'^fn {checks["name"]}\(.*?^}}', re.M | re.S)
        solution = pattern.search(answers).group()
        edited, n = pattern.subn(lambda _: solution, main.read_text(encoding="utf8"))
        assert n == 1
        main.write_text(edited, encoding="utf8")
        passed = invoke("test", folder)
        count = len(checks["cases"])
        assert passed.returncode == 0 and f"{count} passed, 0 failed" in passed.stdout, (key, passed)
        result = invoke("run", folder)
        assert result.returncode == 0 and result.stdout == lesson["goal"], (key, result)
        total += count
        print(key, count, "native checks passed")
assert total
print(total, "native function checks in downloaded projects passed")
