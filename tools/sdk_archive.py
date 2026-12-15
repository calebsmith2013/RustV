# SPDX-License-Identifier: GPL-3.0-only
"""Deterministic SDK archives. Stream large toolchain files one at a time."""
import gzip
from pathlib import PurePosixPath
import shutil
import stat
import tarfile
import zipfile


def inventory(items, executable):
    seen = set()
    for name, path in sorted(items.items()):
        relative = PurePosixPath(name)
        if (not relative.parts or relative.is_absolute() or ".." in relative.parts
                or str(relative) != name or any(c in name for c in "\n\r\\:\0")
                or name.casefold() in seen):
            raise ValueError(f"unsupported or duplicate SDK path {name!r}")
        seen.add(name.casefold())
        meta = path.lstat()
        if not stat.S_ISREG(meta.st_mode):
            raise ValueError(f"expected a regular file for {name!r}")
        mode = 0o755 if executable and meta.st_mode & 0o111 else 0o644
        yield name, path, meta.st_size, mode


def tar_gz(archive, items, *, executable=True):
    # Suppress gzip's original filename and timestamp as well as the tar
    # metadata. Independent copies and hard links get identical payloads.
    with archive.open("wb") as raw:
        with gzip.GzipFile(fileobj=raw, filename="", mode="wb", mtime=0, compresslevel=6) as compressed:
            with tarfile.open(fileobj=compressed, mode="w|") as stream:
                for name, path, size, mode in inventory(items, executable):
                    entry = tarfile.TarInfo(name)
                    entry.size, entry.mode = size, mode
                    with path.open("rb") as source:
                        stream.addfile(entry, source)


def windows_zip(archive, items):
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as stream:
        for name, path, size, _ in inventory(items, False):
            # ZipInfo defaults to the earliest ZIP timestamp, 1980-01-01.
            entry = zipfile.ZipInfo(name)
            entry.file_size = size
            entry.compress_type = zipfile.ZIP_DEFLATED
            entry.create_system = 3
            mode = 0o755 if name.lower().endswith(".exe") else 0o644
            entry.external_attr = (stat.S_IFREG | mode) << 16
            with path.open("rb") as source, stream.open(entry, "w") as output:
                shutil.copyfileobj(source, output, 1024 * 1024)
