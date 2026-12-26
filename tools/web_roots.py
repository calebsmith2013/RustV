# SPDX-License-Identifier: GPL-3.0-only
"""Regenerate the RustV TLS root data from a reviewed webpki-roots archive."""
import argparse
import ast
import hashlib
from pathlib import Path
import re
import struct
import tarfile

ROOT = Path(__file__).resolve().parents[1] / "core/net"
SOURCE = "webpki-roots-1.0.12"
DIGEST = "7265c9301c16a8711c992c2d8da90ee77ef54b1ed51482d6dfeb00dc756b1297"
ENTRY = re.compile(
    r'^  TrustAnchor \{\n'
    r'    subject: Der::from_slice\((b".*")\),\n'
    r'    subject_public_key_info: Der::from_slice\((b".*")\),\n'
    r'    name_constraints: (?:None|Some\(Der::from_slice\((b".*")\)\))\n'
    r'  \},$', re.M)


def anchors(source):
    """Retain order, duplicates and constraints. Reject changes to the upstream layout."""
    entries = list(ENTRY.finditer(source))
    if not entries or len(entries) != source.count("TrustAnchor {"):
        raise ValueError("unrecognized trust anchor format")
    table = bytearray(struct.pack("<H", len(entries)))
    for entry in entries:
        fields = [ast.literal_eval(value) if value else b"" for value in entry.groups()]
        if not fields[0] or not fields[1] or (entry[3] and not fields[2]):
            raise ValueError("empty trust anchor field")
        table.extend(struct.pack("<HHH", *map(len, fields)))
        table.extend(b"".join(fields))
    return table


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help=SOURCE + ".crate")
    parser.add_argument("--check", action="store_true", help="compare the existing data and license")
    args = parser.parse_args()
    with args.archive.open("rb") as source:
        if hashlib.sha256(source.read()).hexdigest() != DIGEST:
            parser.error("archive does not match the pinned digest")
        source.seek(0)
        with tarfile.open(fileobj=source, mode="r:gz") as archive:
            code = archive.extractfile(SOURCE + "/src/lib.rs").read().decode("utf-8")
            license_text = archive.extractfile(SOURCE + "/LICENSE").read()
    for filename, data in [("web_roots.bin", anchors(code)), ("LICENSE.roots.txt", license_text)]:
        path = ROOT / filename
        if args.check:
            if path.read_bytes() != data:
                parser.error(f"{path} differs from {SOURCE}")
        else:
            path.write_bytes(data)
        print(filename, len(data), hashlib.sha256(data).hexdigest())


if __name__ == "__main__":
    main()
