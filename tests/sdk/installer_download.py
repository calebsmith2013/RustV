#!/usr/bin/env python3
"""Check download options and publishing a verified kit without network access."""

import hashlib
import io
import os
from pathlib import Path
import platform
import shutil
import subprocess
import tarfile
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]


class InstallerDownload(unittest.TestCase):
    def test_powershell_publication(self):
        shell = shutil.which("pwsh") or shutil.which("powershell.exe")
        if not shell:
            self.skipTest("PowerShell unavailable")
        with tempfile.TemporaryDirectory() as work:
            subprocess.run([shell, "-NoProfile", "-NonInteractive", "-File",
                            ROOT / "tests/sdk/installer_publish.ps1", ROOT / "install.ps1", work],
                           check=True, timeout=60)

    @unittest.skipIf(os.name == "nt", "Unix installer")
    def test_curl_ignores_user_configuration(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            tools = root / "bin"
            tools.mkdir()
            curl = tools / "curl"
            curl.write_text('#!/bin/sh\nprintf "%s\\n" "$@" > "$CURL_ARGS"\nexit 1\n')
            curl.chmod(0o755)
            env = dict(os.environ, HOME=str(root), PATH=str(tools) + os.pathsep + os.defpath,
                       CURL_ARGS=str(root / "curl-args"))
            result = subprocess.run(
                ["sh", ROOT / "install.sh", "--prefix", root / "prefix", "--no-path"],
                env=env, capture_output=True, text=True,
            )
            self.assertNotEqual(result.returncode, 0)
            args = (root / "curl-args").read_text().splitlines()
            self.assertEqual(args[0], "-q")
            self.assertIn("--proto", args)
            self.assertIn("--proto-redir", args)

    @unittest.skipUnless(platform.system() in ("Linux", "Darwin")
                         and platform.machine() in ("x86_64", "amd64", "aarch64", "arm64"),
                         "supported Unix installation host")
    def test_extraction_ignores_tar_options(self):
        os_name = {"Linux": "linux", "Darwin": "macos"}[platform.system()]
        arch = {"x86_64": "x86_64", "amd64": "x86_64",
                "aarch64": "arm64", "arm64": "arm64"}[platform.machine()]
        name = f"rustv-{os_name}-{arch}-portable-sdk.tar.gz"
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            archive = root / name
            with tarfile.open(archive, "w:gz") as tar:
                for path, data, mode in [
                    ("rustv1", b"#!/bin/sh\necho 'rustv 0.0.9'\n", 0o755),
                    ("site/index.html", b"manual", 0o644),
                    ("toolchain/rust/bin/rustc", b"#!/bin/sh\nexit 0\n", 0o755),
                    ("toolchain/rust/bin/cargo", b"#!/bin/sh\nexit 0\n", 0o755),
                ]:
                    info = tarfile.TarInfo(path)
                    info.mode, info.size = mode, len(data)
                    tar.addfile(info, io.BytesIO(data))
            digest = hashlib.sha256(archive.read_bytes()).hexdigest()
            (root / "SHA256SUMS").write_text(f"{digest}  {name}\n")
            env = dict(os.environ, HOME=str(root), TAR_OPTIONS="--not-a-real-option")
            result = subprocess.run(
                ["sh", ROOT / "install.sh", "--from", root, "--release", "0.0.9",
                 "--prefix", root / "prefix", "--no-path"],
                env=env, capture_output=True, text=True,
            )
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)


if __name__ == "__main__":
    unittest.main()
