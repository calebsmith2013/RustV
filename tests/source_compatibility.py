# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the compatibility runner with a small working tree and deliberate regressions."""
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest import TestCase
from unittest.mock import patch

from module_examples import ROOT, STAGES

sys.path.insert(0, str(ROOT / "tools"))
import check_compatibility as compat

check = TestCase()
with tempfile.TemporaryDirectory(prefix="RustV compatibility ") as name:
    work = Path(name)
    tree = work / "source"
    tree.mkdir()
    (tree / "VERSION").write_bytes((ROOT / "VERSION").read_bytes())
    (tree / "good.rv").write_text("fn main() { print(\"ok\"); }")
    (tree / "incomplete.rv").write_text("fn main() {")
    (tree / "part.rv").write_text("fn read(Entry item) -> int { item.count }")
    args = (STAGES[0], STAGES, tree, work, True)
    report = compat.replay(*args)
    assert report["checked"] == ["good.rv", "part.rv"], report
    assert report["skipped"] == ["incomplete.rv"], report
    assert report["lint_rejections"] == ["part.rv"], report
    assert not report["failures"], report

    invoke = compat.invoke

    def inconsistent(driver, root, *command):
        if driver == STAGES[1] and command[0] == "emit-module" and command[1] == "good.rv":
            return subprocess.CompletedProcess(command, 1, b"", b"rustv: regression")
        result = invoke(driver, root, *command)
        if driver == STAGES[2]:
            if command[0] == "emit-module" and command[1] == "part.rv":
                command[-1].write_bytes(b"unexpected code")
            elif command[0] == "lint" and command[-1] == "good.rv":
                result.stdout = b'[{"code":"extra"}]'
        return result

    with patch.object(compat, "invoke", inconsistent):
        errors = compat.replay(*args)["failures"]
    assert len(errors) == 3, errors
    assert "good.rv rejected by" in errors[0] and "regression" in errors[0], errors
    assert "good.rv produced different lint" in errors[1], errors
    assert "part.rv emitted different code" in errors[2], errors

    # A crashing compiler cannot shrink the list of accepted samples.
    crash = subprocess.CompletedProcess([], 101, b"", b"thread panicked")
    with patch.object(subprocess, "run", return_value=crash), check.assertRaises(RuntimeError):
        invoke(STAGES[0], tree, "emit-module", "good.rv")

    (tree / "VERSION").write_text("0.0.0")
    with check.assertRaisesRegex(ValueError, "Expected reference"):
        compat.replay(*args)

print("Source replay detected compiler rejections, output changes, lint differences and stale references")
