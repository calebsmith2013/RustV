"""Build the Linux SDK with a private document runtime from a clean Debian image."""
import os
from pathlib import Path
import subprocess
import tarfile
import tempfile

# Machine identities and package-manager state are regenerated per installation.
private_state = {
    "etc/hostname", "etc/hosts", "etc/resolv.conf", "etc/machine-id",
    "etc/shadow", "etc/shadow-", "etc/gshadow", "etc/gshadow-", "etc/passwd-", "etc/group-",
    "var/lib/dbus/machine-id", "var/lib/systemd/random-seed",
    "var/lib/dpkg/lock", "var/lib/dpkg/lock-frontend",
}

# pdfdetach is not used by RustV's PDF conversion and is affected by
# CVE-2026-131842 in the Debian version shipped by the 0.0.9 full SDK.
# RustV programs come from this build, even if a future image includes
# another program under one of the same names.
helpers = ("rustv-lfs", "rustv-lfs-ssh", "rustv-desktop")
excluded_engine_files = {f"{prefix}/{name}" for prefix in ("usr/bin", "bin")
                         for name in ("pdfdetach", *helpers)}

root = Path(__file__).resolve().parents[1]
build = root / "build"
with tempfile.TemporaryDirectory(dir=build) as temp:
    work = Path(temp)
    image_tar = work / "engine.tar"
    subprocess.run(["docker", "buildx", "build", "--pull", "--no-cache", "--platform", "linux/amd64",
                    "--output", f"type=tar,dest={image_tar}", root / "tools/document-engines"], check=True)
    target = work / "sdk.tar.gz"
    with tarfile.open(target, "w:gz", compresslevel=2) as out:
        with tarfile.open(build / "rustv-linux-sdk.tar.gz", "r|gz") as sdk:
            for member in sdk:
                out.addfile(member, sdk.extractfile(member) if member.isfile() else None)
        with tarfile.open(image_tar, "r|") as engine:
            for member in engine:
                name = member.name.removeprefix("./").rstrip("/")
                top = name.split("/", 1)[0]
                if top not in {"usr", "etc", "var", "bin", "sbin", "lib", "lib64", "tmp", "work", "dev", "proc"}:
                    continue
                if member.isdev() or name in private_state or name in excluded_engine_files or name.startswith((
                    "var/log/", "etc/ssl/private/", "etc/ssh/ssh_host_",
                )):
                    continue
                data = engine.extractfile(member) if member.isfile() else None
                member.name = "engines/" + name
                if member.islnk():
                    member.linkname = "engines/" + member.linkname.removeprefix("./")
                # tarfile already decoded the PAX fields onto the member. Rebuild
                # them on output so long names keep their new paths and the SDK
                # never inherits container xattrs such as file capabilities.
                member.pax_headers = {}
                # SDK installs are unprivileged and mounted read-only inside the sandbox.
                member.mode &= 0o1777
                out.addfile(member, data)
        for name in helpers:
            helper = build / name
            entry = tarfile.TarInfo("engines/usr/bin/" + name)
            entry.size = helper.stat().st_size
            entry.mode = 0o755
            with helper.open("rb") as program:
                out.addfile(entry, program)
        # Leave empty mount points for the networked Git client. No build-host
        # names or resolver configuration enter the installed runtime.
        for path in ("etc/hosts", "etc/resolv.conf"):
            entry = tarfile.TarInfo("engines/" + path)
            entry.mode = 0o644
            out.addfile(entry)
    os.replace(target, build / "rustv-linux-full-sdk.tar.gz")
