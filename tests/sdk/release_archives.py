# SPDX-License-Identifier: GPL-3.0-only
"""Compare the bytes and metadata of archives created in independent roots."""
import hashlib
import os
from pathlib import Path
import sys
import tarfile
import tempfile
import zipfile
from unittest.mock import patch

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(root / "tools"))
import sdk_archive
from sdk_component import distribute, package
from package_portable_release import archive_kit, sha256

fixture = {"bin/rustv": b"#!/bin/sh\n", "bin/rustv.exe": b"MZ" + bytes(range(256)) * 500,
           "files/" + "long " * 29 + "name": b"hello\n", "notes/\u2600.txt": b"",
           "modules/lib.rv": b"fn main() {}\n"}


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
            expected = 0o755 if item.filename.endswith(".exe") else 0o644
            assert item.create_system == 3 and (item.external_attr >> 16) & 0o777 == expected, item
    for name in ("sdk.tar.gz", "extra.tar.gz"):
        with tarfile.open(one / name) as archive:
            assert archive.getnames() == sorted(fixture)
            for item in archive:
                assert item.isfile() and item.uid == item.gid == item.mtime == 0
                with archive.extractfile(item) as data:
                    assert data.read() == fixture[item.name]
                # Windows chmod only changes the read-only attribute and
                # stat can synthesize execute bits for .exe files.
                executable = item.name.startswith("bin/")
                if os.name == "nt":
                    executable = bool(files[item.name].stat().st_mode & 0o111)
                expected = 0o755 if name == "sdk.tar.gz" and executable else 0o644
                assert item.mode == expected, (name, item.name, oct(item.mode), oct(expected))
    for line in (one / "extra.sha256").read_text(encoding="utf-8").splitlines():
        digest, name = line.split("  ", 1)
        expected = fixture[name] if name in fixture else (one / name).read_bytes()
        assert digest == hashlib.sha256(expected).hexdigest()
    # Merge the same kit and API reference through each host archive format.
    # Reject duplicate files before replacing a previously verified artifact.
    reference = one / "reference"
    (reference / "site").mkdir(parents=True)
    (reference / "site/index.html").write_bytes(b"RustV API")
    for target, platform, extension in (("x86_64-pc-windows-msvc", "windows-x86_64", ".zip"),
                                        ("aarch64-unknown-linux-gnu", "linux-arm64", ".tar.gz")):
        dist = one / platform
        archive_kit(one / "payload", reference, target, dist)
        kit = dist / f"rustv-{platform}-portable-sdk{extension}"
        expected = sha256(kit)
        assert (dist / "SHA256SUMS").read_text().splitlines() == [f"{expected}  {kit.name}"]
        if extension == ".zip":
            with zipfile.ZipFile(kit) as installed:
                assert installed.read("site/index.html") == b"RustV API"
        else:
            with tarfile.open(kit) as installed:
                assert installed.extractfile("site/index.html").read() == b"RustV API"
        try:
            archive_kit(one / "payload", one / "payload", target, dist)
        except ValueError as error:
            assert "duplicate archive entry" in str(error)
        else:
            raise AssertionError("overlapping kit and reference files")
        assert sha256(kit) == expected

        # Check each optional archive before replacing the clean base kit.
        root = dist / "input"
        root.mkdir()
        pins = root / "components"

        def assemble(kit, host, stage, work):
            assert kit == root and host == target and stage.parent == work
            (stage / "VERSION").write_bytes(b"test")
            (stage / "library.rlib").write_bytes(b"test library")

        lines = []
        for component in ("console", "http", "lantern"):
            name = f"rustv-{platform}-{component}.tar.gz"
            # Exercise the complete distribution step with a tiny fixture.
            with patch("sdk_component.inspect_kit") as inspect:
                distribute(root, target, dist, component, assemble)
                inspect.assert_called_once_with(root, target)
            lines.append(f"{sha256(dist / name)}  {name}")
            inventory = (pins / f"{component}.sha256").read_text().splitlines()
            assert inventory[0] == lines[-1] and len(inventory) == 3
        archive_kit(root, reference, target, dist)
        published = sha256(kit)
        assert (dist / "SHA256SUMS").read_text().splitlines() == [f"{published}  {kit.name}", *lines]
        (dist / name).write_bytes(b"changed")
        try:
            archive_kit(root, reference, target, dist)
        except ValueError as error:
            assert "digest mismatch" in str(error)
        else:
            raise AssertionError("mismatched component")
        assert sha256(kit) == published
    for bad in ["../escape", "/absolute", "notes\\name", "a//b", "a:stream", "bin/RustV", "."]:
        try:
            list(sdk_archive.inventory({**files, bad: files["bin/rustv"]}, False))
        except ValueError:
            pass
        else:
            raise AssertionError(f"accepted unsafe or duplicate path {bad}")
    print("Repeated tar.gz, ZIP, component builds and inventories, regular file modes and payloads passed")
