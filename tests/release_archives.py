# SPDX-License-Identifier: GPL-3.0-only
"""Compare the bytes and metadata of archives created in independent roots."""
import hashlib
import os
from pathlib import Path
import sys
import tarfile
import tempfile
import zipfile

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root / "tools"))
import sdk_archive
from build_lantern_component import package

fixture = {"bin/rustv": b"#!/bin/sh\n", "bin/rustv.exe": b"MZ" + bytes(range(256)) * 500,
           "files/" + "long " * 29 + "name": b"hello\n", "notes/\u2600.txt": b"",
           "modules/lib.rs": b"fn main() {}\n"}


def create(work, stamp, names):
    stage = work / "payload"
    items = {}
    for name in names:
        path = stage / name
        path.parent.mkdir(exist_ok=True, parents=True)
        path.write_bytes(fixture[name])
        path.chmod(0o755 if name.startswith("bin/") else 0o644)
        os.utime(path, (stamp, stamp))
        items[name] = path
    sdk_archive.windows_zip(work / "sdk.zip", items)
    sdk_archive.tar_gz(work / "sdk.tar.gz", items)
    package(stage, work / "extra.tar.gz", work / "extra.sha256")
    return items


with tempfile.TemporaryDirectory(prefix="RustV archive inputs ") as temp:
    one, two = Path(temp) / "one", Path(temp) / "other"
    files = create(one, 946684800, fixture)
    create(two, 1700000000, reversed(fixture))
    for name in ("sdk.tar.gz", "sdk.zip", "extra.tar.gz", "extra.sha256"):
        assert (one / name).read_bytes() == (two / name).read_bytes(), name
    with zipfile.ZipFile(one / "sdk.zip") as archive:
        assert archive.namelist() == sorted(fixture)
        for item in archive.infolist():
            assert archive.read(item) == fixture[item.filename]
            assert item.date_time == (1980, 1, 1, 0, 0, 0)
            assert item.compress_type == zipfile.ZIP_DEFLATED
    for name in ("sdk.tar.gz", "extra.tar.gz"):
        with tarfile.open(one / name) as archive:
            assert archive.getnames() == sorted(fixture)
            for item in archive:
                assert item.isfile() and item.uid == item.gid == item.mtime == 0
                with archive.extractfile(item) as data:
                    assert data.read() == fixture[item.name]
                executable = os.name != "nt" and name == "sdk.tar.gz" and item.name.startswith("bin/")
                assert item.mode == (0o755 if executable else 0o644)
    for line in (one / "extra.sha256").read_text(encoding="utf-8").splitlines():
        digest, name = line.split("  ", 1)
        expected = fixture[name] if name in fixture else (one / name).read_bytes()
        assert digest == hashlib.sha256(expected).hexdigest()
    for bad in ["../escape", "/absolute", "notes\\name", "a//b", "a:stream", "bin/RustV", "."]:
        try:
            list(sdk_archive.inventory({**files, bad: files["bin/rustv"]}, False))
        except ValueError:
            pass
        else:
            raise AssertionError(f"accepted unsafe or duplicate path {bad}")
    print("Repeated tar.gz, ZIP, Lantern inventories, regular file modes and payloads passed")
