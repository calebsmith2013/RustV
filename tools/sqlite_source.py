# SPDX-License-Identifier: GPL-3.0-only
"""Prepare the pinned SQLite amalgamation without a registry or a network."""

import hashlib
import lzma
from pathlib import Path

from vendor_sdk import install


ROOT = Path(__file__).resolve().parents[1]
ARCHIVE = ROOT / "stdlib/sqlite_driver/sqlite3.c.xz"
COMPRESSED = "c7228351615975d9c8c690683de218196fed58f31551e637684506c7deb9ab7e"
SOURCE = "0c657666d819f261cc4007526ad57e1669de9949df7a8ea847aa284a2bf0ee52"


def archive_bytes(archive=ARCHIVE):
    """Check the exact input used by the SDK source bundle."""
    if archive.is_symlink() or not archive.is_file() or archive.stat().st_size != 1747176:
        raise ValueError("invalid SQLite source archive")
    data = archive.read_bytes()
    if hashlib.sha256(data).hexdigest() != COMPRESSED:
        raise ValueError("modified SQLite source archive")
    return data


def prepare(build, archive=ARCHIVE):
    """Verify both representations before replacing a previous build input."""
    source = lzma.decompress(archive_bytes(archive), format=lzma.FORMAT_XZ)
    if hashlib.sha256(source).hexdigest() != SOURCE:
        raise ValueError("unexpected SQLite amalgamation")
    build.mkdir(parents=True, exist_ok=True)
    install(build / "sqlite3.c", source)


if __name__ == "__main__":
    prepare(ROOT / "build")
