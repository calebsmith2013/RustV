# SPDX-License-Identifier: GPL-3.0-only
"""Check or regenerate the public key exclusions and required webpki notice."""
import argparse
import hashlib
from pathlib import Path
import re
import tarfile

ROOT = Path(__file__).resolve().parents[1]
SOURCE = "rustls-webpki-0.103.17"
DIGEST = "e3a0760a887c14823fca5a1c970b01d47c328c696c0c64829d1df50e8f853fd5"


def exclusions(archive):
    """Refuse unknown layouts before writing the table consumed by cert_usage.rv."""
    directory = SOURCE + "/src/data/distrusted/"
    members = sorted(p for p in archive.getnames() if p.startswith(directory) and p.endswith(".spki.der"))
    code = archive.extractfile(SOURCE + "/src/verify_cert.rs").read().decode("utf-8")
    block = code.split("const DISTRUSTED_SPKIS:", 1)[1].split("];", 1)[0]
    used = re.findall(r'include_bytes!\("data/distrusted/([\w.]+)"\)', block)
    if len(members) != 8 or sorted(directory + p for p in used) != members:
        raise ValueError("review the upstream list and RustV table layout")
    chunks = [archive.extractfile(p).read() for p in members]
    if len(set(chunks)) != len(chunks) or any(len(chunk) != 118 for chunk in chunks):
        raise ValueError("unexpected public key set or size")
    return b"".join(chunks)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help=SOURCE + ".crate")
    parser.add_argument("--check", action="store_true", help="compare the existing table without rewriting")
    args = parser.parse_args()
    with args.archive.open("rb") as source:
        if hashlib.sha256(source.read()).hexdigest() != DIGEST:
            parser.error("archive does not match the reviewed version")
        source.seek(0)
        with tarfile.open(fileobj=source, mode="r:gz") as archive:
            table = exclusions(archive)
            notice = archive.extractfile(SOURCE + "/LICENSE").read()
    if notice not in (ROOT / "CREDITS.md").read_bytes():
        parser.error("include the upstream license in the distributed credits")
    target = ROOT / "core/net/distrusted_spki.bin"
    if args.check:
        if table != target.read_bytes():
            parser.error("public key exclusions differ from the reviewed list")
    else:
        target.write_bytes(table)
    print(SOURCE, len(table), hashlib.sha256(table).hexdigest())


if __name__ == "__main__":
    main()
