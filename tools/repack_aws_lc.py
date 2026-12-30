# SPDX-License-Identifier: GPL-3.0-only
"""Reproduce the pinned SDK provider archive from the published crate."""
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import sys
import tarfile

SOURCE = "82ec955e13eec806cd038e664fd67b891ed5df90d973b525ce6b61464f0e2563"


def repack(path, output):
    """Keep upstream build files, licenses, native code and generated ABI declarations."""
    data = path.read_bytes()
    if sha256(data).hexdigest() != SOURCE:
        raise ValueError("unexpected aws-lc-sys 0.48.0 input")
    with tarfile.open(fileobj=BytesIO(data), mode="r:gz") as source, \
         tarfile.open(output, "x:xz", format=tarfile.GNU_FORMAT, preset=6) as dest:
        for member in sorted(source, key=lambda m: m.name):
            name = member.name.removeprefix("aws-lc-sys-0.48.0/")
            if not (name in {"CMakeLists.txt", "LICENSE"}
                    or name.startswith(("aws-lc/", "generated-include/", "include/", "builder/prebuilt-nasm"))
                    or name == "src/universal_crypto.rs"):
                continue
            if not member.isfile():
                raise ValueError(f"unexpected source entry {name}")
            item = tarfile.TarInfo("provider/" + name)
            item.size = member.size
            item.mode = 0o755 if name == "builder/prebuilt-nasm.sh" else 0o644
            with source.extractfile(member) as file:
                dest.addfile(item, file)


if __name__ == "__main__":
    repack(Path(sys.argv[1]), Path(sys.argv[2]))
