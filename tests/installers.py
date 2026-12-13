# SPDX-License-Identifier: GPL-3.0-only
"""Install a release archive into an isolated prefix and test the installed SDK."""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile

from portable_release import qualify, ROOT
sys.path.insert(0, str(ROOT / "tools"))
from package_portable_release import HOSTS


def exercise(dist, target):
    windows = os.name == "nt"
    platform = HOSTS[target]
    version = (ROOT / "VERSION").read_text().strip()
    filename = f"rustv-{platform}-portable-sdk" + (".zip" if windows else ".tar.gz")

    def install(source, prefix, *, result=None):
        if windows:
            command = [shutil.which("pwsh") or "powershell.exe", "-NoProfile", "-NonInteractive",
                       "-File", ROOT / "install.ps1", "-From", source, "-InstallRoot", prefix, "-NoPath"]
        else:
            command = ["sh", ROOT / "install.sh", "--from", source, "--prefix", prefix]
        run = subprocess.run(command, capture_output=True, text=True, timeout=600)
        if result is None:
            assert run.returncode == 0, (run.stdout, run.stderr)
            assert f"rustv {version}" in run.stdout
        else:
            assert run.returncode != 0 and result in run.stderr, (run.stdout, run.stderr)

    with tempfile.TemporaryDirectory(prefix="rustv installation ") as tmp:
        work = Path(tmp)
        prefix = work / "user tools"
        bad = work / "corrupt"
        bad.mkdir()
        (bad / filename).write_bytes(b"incomplete download")
        shutil.copyfile(dist / "SHA256SUMS", bad / "SHA256SUMS")
        install(bad, prefix, result="Checksum mismatch")
        assert not list(prefix.rglob(".install-*"))
        assert not list(prefix.rglob("rustv1*"))
        (bad / "SHA256SUMS").write_bytes(b"")
        install(bad, prefix, result="Missing or ambiguous checksum")
        install(dist, prefix)
        installed = prefix if windows else prefix / "share/rustv"
        kit = installed / f"{version}-{platform}"
        driver = kit / "rustv1.exe" if windows else prefix / "bin/rustv1"
        assert driver.is_file() and (kit / "site/index.html").is_file()
        marker = kit / "keep local changes.txt"
        marker.write_text("unchanged")
        install(dist, prefix)
        assert marker.read_text() == "unchanged"
        if not windows:
            busy = work / "other" / "bin"
            busy.mkdir(parents=True)
            (busy / "rustv1").write_text("user file")
            install(dist, busy.parent, result="A file already exists")
            assert (busy / "rustv1").read_text() == "user file"
        assert subprocess.check_output([driver, "run", kit / "hello.rv"], text=True,
                                       timeout=120) == "Hello, RustV!\n"
        library = work / ("glide.lib" if windows else "glide.a")
        subprocess.run([driver, "build-lib", ROOT / "examples/embedded/glide.rv", "-o", library],
                       cwd=work, check=True, timeout=180)
        assert library.is_file() and library.stat().st_size > 1000
        qualify(kit, target)
        print(f"{platform} passed portable installation, checksum failures and repeat installation")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: python tests/installers.py RELEASE_DIRECTORY HOST")
    exercise(Path(sys.argv[1]).resolve(), sys.argv[2])
