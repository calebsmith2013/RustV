"""Prepare the SDK's checkout and SSH trust patches from the exact Cargo.lock archive."""

import hashlib
import os
from pathlib import Path, PurePosixPath
import shutil
import subprocess
import tarfile
import tempfile
import tomllib


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def prepare(root, build):
    lock = tomllib.loads((root / "stdlib/Cargo.lock").read_text())
    package, = [p for p in lock["package"] if p["name"] == "libgit2-sys"]
    if package["version"] != "0.18.8+1.9.7":
        raise ValueError("review the RustV patches for this libgit2-sys version")
    name = "libgit2-sys-" + package["version"]
    patches = [root / "tools/patches" / name for name in
               ("libgit2-worktree-mode.patch", "libgit2-known-hosts.patch")]
    sources = build / "sources" / name
    sources.mkdir(parents=True, exist_ok=True)
    archive = sources / (name + ".crate")
    if not archive.is_file():
        cache = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/cache"
        matches = list(cache.glob("*/" + archive.name))
        if not matches:
            host, = [line[6:] for line in (build / "toolchain.id").read_text().splitlines() if line.startswith("host: ")]
            subprocess.run(["cargo", "fetch", "--locked", "--target", host,
                            "--manifest-path", root / "stdlib/Cargo.toml"], check=True)
            matches = list(cache.glob("*/" + archive.name))
        original = next((p for p in matches if digest(p) == package["checksum"]), None)
        if original is None:
            raise ValueError(f"missing {name} archive with the SDK's locked SHA-256 in {cache}")
        with tempfile.NamedTemporaryFile(dir=sources, delete=False) as output, original.open("rb") as source:
            shutil.copyfileobj(source, output)
        os.replace(output.name, archive)
    if digest(archive) != package["checksum"]:
        raise ValueError(f"{archive} differs from the locked checksum")
    archive.chmod(0o644)

    revision = hashlib.sha256((package["checksum"] + "".join(map(digest, patches))).encode()).hexdigest()[:20]
    stage = build / "patched" / (name + "-" + revision)
    if not stage.is_dir():
        stage.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=stage.parent) as tmp:
            with tarfile.open(archive) as contents:
                # This pinned crate contains only regular files. Check paths
                # explicitly so extraction also works with early Python 3.11.
                for member in contents.getmembers():
                    path = PurePosixPath(member.name)
                    if not member.isfile() or path.parts[:1] != (name,) or ".." in path.parts:
                        raise ValueError(f"unexpected crate member {member.name!r}")
                contents.extractall(tmp)
            source = Path(tmp) / name
            subprocess.run(["git", "apply", "--no-index", *patches], cwd=source, check=True,
                           env={**os.environ, "GIT_CEILING_DIRECTORIES": tmp})
            try:
                source.rename(stage)
            except OSError:
                if not stage.is_dir():
                    raise

    # Ship the unmodified source archive and the precise change with every SDK.
    bundled = [Path(shutil.copyfile(patch, sources / patch.name)) for patch in patches]
    copying = sources / "COPYING"
    shutil.copyfile(stage / "libgit2/COPYING", copying)
    checksums = sources / "SHA256SUMS"
    checksums.write_text("".join(f"{digest(p)}  {p.name}\n" for p in [archive, *bundled]))
    for path in [*bundled, copying, checksums]:
        path.chmod(0o644)
    return stage, [archive, *bundled, copying, checksums]
