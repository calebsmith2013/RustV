# SPDX-License-Identifier: GPL-3.0-only
"""Verify native Git sources and the SDK patches for an offline build."""
import hashlib
from io import BytesIO
import os
from pathlib import Path, PurePosixPath
import subprocess
import tarfile
import tempfile

from vendor_sdk import install


SOURCES = {
    "libgit2.tar.xz": (1360908, "65476f4a622dbd5392792fc74d50eb1f6379801c31113c0a5c73d038bcf7d44b"),
    "libssh2.tar.xz": (377348, "ddf4f925110a37300950b16d21b0a480e2ddfbeadeb61055df0fc8a8293ad208"),
}
PATCHES = ("libgit2-worktree-mode.patch", "libgit2-known-hosts.patch",
           "libgit2-rustv-http.patch", "libgit2-rustv-regex.patch",
           "libgit2-rustv-index.patch", "libgit2-rustv-zstream.patch",
           "libgit2-rustv-args.patch", "libgit2-rustv-options.patch")
TREE = "3bfcdcaef7108bd618368c28afeacec24275fcf4cd3f9bc70a4e0afbc4b991d5"


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def fingerprint(tree, label="Git engine"):
    """Check the exact staged sources, including patch results and headers."""
    if tree.is_symlink() or not tree.is_dir():
        raise ValueError(f"expected a valid {label} source directory")
    proof = hashlib.sha256()
    for path in sorted(tree.rglob("*"), key=lambda p: p.relative_to(tree).as_posix()):
        if path.is_symlink():
            raise ValueError(f"unexpected {label} source link")
        if path.is_dir():
            continue
        if not path.is_file():
            raise ValueError(f"unexpected {label} input")
        proof.update(path.relative_to(tree).as_posix().encode("utf-8") + b"\0")
        proof.update(bytes.fromhex(digest(path)))
    return proof.hexdigest()


def inputs(root):
    """Include both original sources and exact patches in the frozen build."""
    for name in (*SOURCES, "NOTICE.txt", "zlib.h", "rustv_git_http.h", "rustv_git_regex.h"):
        yield root / "stdlib/git_driver" / name
    for name in PATCHES:
        yield root / "tools/patches" / name


def unpack(data, directory, project, label="Git engine"):
    """Read only regular files under this project's pinned prefix."""
    with tarfile.open(fileobj=BytesIO(data), mode="r:xz") as archive:
        for member in archive:
            path = PurePosixPath(member.name)
            if (not member.isfile() or path.parts[:1] != (project,) or ".." in path.parts
                    or "\\" in member.name or ":" in member.name):
                raise ValueError(f"unexpected {label} archive member {member.name!r}")
            file = directory.joinpath(*path.parts)
            file.parent.mkdir(parents=True, exist_ok=True)
            with archive.extractfile(member) as source, file.open("xb") as output:
                output.write(source.read())


def prepare(root, build, *, bundle=True):
    """Build in a private tree and publish it only after source verification."""
    files = {}
    for path in inputs(root):
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"invalid Git engine input {path.name}")
        if path.name in SOURCES and path.stat().st_size != SOURCES[path.name][0]:
            raise ValueError(f"invalid Git engine archive size {path.name}")
        data = path.read_bytes()
        if path.name in SOURCES and hashlib.sha256(data).hexdigest() != SOURCES[path.name][1]:
            raise ValueError(f"modified Git engine archive {path.name}")
        files[path.name] = data
    revision = hashlib.sha256(("git-engine-v1\n" + TREE).encode("ascii"))
    for name in PATCHES:
        revision.update(hashlib.sha256(files[name]).digest())
    key = revision.hexdigest()
    base = build / "git-engine"
    if base.is_symlink():
        raise ValueError("unexpected Git engine build link")
    base.mkdir(parents=True, exist_ok=True)
    stage = base / key
    if not stage.exists():
        with tempfile.TemporaryDirectory(dir=base) as tmp:
            source = Path(tmp) / "tree"
            source.mkdir()
            for name in SOURCES:
                unpack(files[name], source, name.split(".")[0])
            env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
            env.update(GIT_CEILING_DIRECTORIES=tmp, GIT_CONFIG_GLOBAL=os.devnull,
                       GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_NOGLOBAL="1")
            for name in PATCHES:
                subprocess.run(["git", "apply", "--no-index", "-"], input=files[name],
                               cwd=source, env=env, check=True)
            if fingerprint(source) != TREE:
                raise ValueError("unexpected patched Git engine sources")
            try:
                source.rename(stage)
            except OSError:
                if not stage.is_dir():
                    raise
    if fingerprint(stage) != TREE:
        raise ValueError("modified Git engine build inputs")
    install(build / "git_engine.id", (key + "\n").encode("ascii"))
    install(build / "git_zlib.h", files["zlib.h"])
    install(build / "rustv_git_http.h", files["rustv_git_http.h"])
    install(build / "rustv_git_regex.h", files["rustv_git_regex.h"])
    if not bundle:
        return stage, []
    destination = build / "sources/git-engine"
    if destination.is_symlink():
        raise ValueError("unexpected Git engine bundle link")
    destination.mkdir(parents=True, exist_ok=True)
    for name, data in files.items():
        install(destination / name, data)
    for name, license_file in [("libgit2", "COPYING"), ("libssh2", "COPYING")]:
        license_name = f"{name}-{license_file}"
        files[license_name] = (stage / name / license_file).read_bytes()
        install(destination / license_name, files[license_name])
    checks = "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in files.items())
    install(destination / "SHA256SUMS", checks.encode("utf-8"))
    return stage, [destination / name for name in (*files, "SHA256SUMS")]


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[1]
    prepare(root, root / "build")
