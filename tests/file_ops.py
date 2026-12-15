# SPDX-License-Identifier: GPL-3.0-only
"""Check file publication, native path handling, cleanup and conflicting edits."""
import os
from pathlib import Path
import stat
import subprocess
import tempfile

from library_reference import run_reference
from module_examples import ROOT, STAGES, SUFFIX


def check(app, root):
    source = root / "source"
    (source / "empty").mkdir(parents=True)
    (source / "inside").mkdir()
    (source / "script").write_bytes(b"run")
    (source / "script").chmod(0o755)
    (source / "inside" / "bytes").write_bytes(b"\x00\xffabc")
    name = os.fsdecode(b"native-\xff") if os.name == "posix" else "native-\u2603"
    (source / name).touch()
    (root / "binary").write_bytes(b"\xff")
    (root / "mode").write_bytes(b"before")
    (root / "mode").chmod(0o640)
    if os.name == "posix":
        (root / "bad").mkdir()
        (root / "bad" / "alias").symlink_to(source / "script")
        (root / "pipes").mkdir()
        os.mkfifo(root / "pipes" / "block")

    result = subprocess.run([app, root], text=True, capture_output=True, timeout=45)
    assert result.returncode == 0 and result.stdout == "files\n", result
    copied = root / "copy"
    assert (copied / "inside" / "bytes").read_bytes() == b"\x00\xffabc"
    assert (copied / "empty").is_dir() and (copied / name).read_bytes() == b""
    assert (source / "script").read_bytes() == (copied / "script").read_bytes() == b"run"
    assert (root / "mode").read_bytes() == b"after"
    assert (root / "binary").read_bytes() == b"\xff"
    assert (root / "text").read_bytes() == b"concurrent"
    for file in ("new-race", "existing-race"):
        assert (root / file).read_bytes() in (b"writer 1", b"writer 2")
    for path in ("leak", "pipe", "forbidden", "source/child", "again"):
        assert not (root / path).exists(), path
    retained = list(root.rglob(".rustv-*"))
    assert len(retained) == 1 and retained[0].is_dir() and not list(retained[0].iterdir()), retained
    if os.name == "posix":
        assert stat.S_IMODE((root / "mode").stat().st_mode) == 0o640
        assert stat.S_IMODE((copied / "script").stat().st_mode) == 0o700
        assert stat.S_IMODE(copied.stat().st_mode) & 0o077 == 0


def exchanged(app, root):
    # Replace a live directory at its original name. Neither an explicit
    # discard nor the final drop may remove someone else's directory.
    with subprocess.Popen([app, root, "exchange"], text=True, stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE) as child:
        original = Path(child.stdout.readline().strip())
        assert original.is_absolute() and original.parent == root, original
        original.rename(root / "moved")
        original.mkdir()
        sentinel = original / "sentinel"
        sentinel.write_bytes(b"keep")
        _, err = child.communicate("\n", timeout=20)
        assert child.returncode == 0, err
        assert sentinel.read_bytes() == b"keep"


with tempfile.TemporaryDirectory(prefix="RustV file transactions ") as tmp:
    work = Path(tmp)
    for index, driver in enumerate(STAGES):
        binary = work / ("test" + SUFFIX)
        subprocess.run([driver, "build", ROOT / "tests/file_ops.rv", "-o", binary], check=True, timeout=180)
        check(binary, work / f"files {index}")
        if os.name == "posix":
            exchanged(binary, work / f"files {index}")

    run_reference(STAGES[-1], work, "fs", {
        "Own a temporary directory": "kept true\nremoved true\n",
        "Publish a complete directory": "ready 2\n",
        "Copy files and trees": "4 bytes\n1 file in 1 directory\n",
        "Edit a text file transactionally": "changed true\nblue\n",
    })

print("Bounded copies, temporary ownership, atomic publication and racing text edits passed")
