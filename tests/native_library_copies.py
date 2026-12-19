# SPDX-License-Identifier: GPL-3.0-only
"""Check independent native pack copies with and without system cloning."""
from pathlib import Path
import subprocess
import sys
import tempfile
from unittest.mock import patch

sys.path.insert(0, str(Path(sys.argv[1] if len(sys.argv) > 1 else "tools").resolve()))
import native_libraries as exporter


def check(base):
    source = base / "source pack"
    files = source / "host"
    files.mkdir(parents=True)
    old = source / "workspace"
    old.mkdir()
    (old / "previous.rlib").write_bytes(b"obsolete")
    external = files / "libhost.rlib"
    external.write_bytes(b"external")
    archive = base / "-local library.rlib"
    archive.write_bytes(b"workspace")

    target = base / "next pack"
    exporter.copy_libraries(source, target)
    assert not (target / "workspace").exists()
    exporter.copy_entries([archive], target / "workspace")
    for path, folder in [(external, "host"), (archive, "workspace")]:
        result = target / folder / path.name
        assert not path.samefile(result)
        original = path.read_bytes()
        path.write_bytes(b"changed")
        assert result.read_bytes() == original
        result.write_bytes(b"independent")
        assert path.read_bytes() == b"changed"
    exporter.copy_entries([], base / "empty")
    assert not list((base / "empty").iterdir())
    try:
        exporter.copy_entries([archive, archive], base / "duplicate")
    except ValueError as error:
        assert "ambiguous workspace library filename" in str(error)
    else:
        raise AssertionError("duplicate archive names accepted")
    assert not (base / "duplicate").exists()


with tempfile.TemporaryDirectory(prefix="RustV library copies ") as folder:
    root = Path(folder)
    check(root / "native")
    with patch.object(exporter, "clone_command", return_value=None):
        check(root / "fallback")

with patch.object(exporter.shutil, "which", return_value="/bin/cp"):
    with patch.object(sys, "platform", "darwin"):
        assert exporter.clone_command() == ["/bin/cp", "-cR"]
    with patch.object(sys, "platform", "linux"):
        with patch.object(exporter.subprocess, "run") as run:
            run.return_value = subprocess.CompletedProcess([], 0, b"--reflink[=WHEN]")
            assert exporter.clone_command() == ["/bin/cp", "-R", "--reflink=auto"]
            run.return_value = subprocess.CompletedProcess([], 0, b"-R copy recursively")
            assert exporter.clone_command() is None
            run.side_effect = OSError("unavailable")
            assert exporter.clone_command() is None
    with patch.object(sys, "platform", "win32"):
        assert exporter.clone_command() is None
with patch.object(exporter.shutil, "which", return_value=None):
    assert exporter.clone_command() is None

print("native library copy checks passed")
