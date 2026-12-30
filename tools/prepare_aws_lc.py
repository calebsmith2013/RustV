# SPDX-License-Identifier: GPL-3.0-only
"""Verify the pinned native provider and its generated declarations."""
import hashlib
from pathlib import Path
import shutil
import tempfile

from prepare_libgit2 import fingerprint, unpack
from vendor_sdk import install

ARCHIVE = "aws-lc.tar.xz"
SIZE = 4552732
DIGEST = "f60d09860c5784854cce0879f3e5620152f13774745d9fae1e1a6fe69282f7d5"
TREE = "1b5d3bce65c5eda290b53aef21730cab6e2213295111287ce4a480262b0a23b4"


def prepare(root, build, *, bundle=True):
    """Publish a complete verified tree under a short target-independent name."""
    archive = root / "stdlib/aws_lc_driver" / ARCHIVE
    if archive.is_symlink() or not archive.is_file() or archive.stat().st_size != SIZE:
        raise ValueError("invalid AWS-LC source archive")
    data = archive.read_bytes()
    if hashlib.sha256(data).hexdigest() != DIGEST:
        raise ValueError("modified AWS-LC source archive")
    build.mkdir(parents=True, exist_ok=True)
    stage = build / ("lc-" + TREE[:16])
    if not stage.exists():
        with tempfile.TemporaryDirectory(dir=build) as tmp:
            source = Path(tmp) / "tree"
            source.mkdir()
            unpack(data, source, "provider", "AWS-LC")
            provider = source / "provider"
            (provider / "builder/prebuilt-nasm.sh").chmod(0o755)
            for headers in ("aws-lc/include", "generated-include", "include"):
                shutil.copytree(provider / headers, source / "headers", dirs_exist_ok=True)
            if fingerprint(source, "AWS-LC") != TREE:
                raise ValueError("unexpected AWS-LC sources")
            try:
                source.rename(stage)
            except OSError:
                if not stage.is_dir():
                    raise
    if fingerprint(stage, "AWS-LC") != TREE:
        raise ValueError("modified AWS-LC build inputs")
    install(build / "aws_lc.id", (stage.name + "\n").encode("ascii"))
    config = archive.with_name("configuration.txt").read_text(encoding="ascii").strip()
    install(build / "aws_lc.conf", (config + "\n").encode("ascii"))
    if not bundle:
        return stage, []
    destination = build / "sources/aws-lc"
    if destination.is_symlink():
        raise ValueError("unexpected AWS-LC bundle link")
    destination.mkdir(parents=True, exist_ok=True)
    files = {ARCHIVE: data, "NOTICE.txt": archive.with_name("NOTICE.txt").read_bytes(),
             "LICENSE": (stage / "provider/LICENSE").read_bytes(),
             "LICENSE.aws-lc": (stage / "provider/aws-lc/LICENSE").read_bytes()}
    checks = "".join(f"{hashlib.sha256(body).hexdigest()}  {name}\n" for name, body in files.items())
    files["SHA256SUMS"] = checks.encode()
    for name, body in files.items():
        install(destination / name, body)
    return stage, [destination / name for name in files]


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[1]
    output = root / "build"
    output.mkdir(exist_ok=True)
    prepare(root, output, bundle=False)
