# SPDX-License-Identifier: GPL-3.0-only
"""Check the full SDK engine adapters without launching a real engine."""
import hashlib
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES

SOURCE = ROOT / "tests/programs/runtime/engine_calls.rv"
sys.path.insert(0, str(ROOT / "tools"))
from contract_engines import install


def exercise(work, app):
    sdk = work / "fixture SDK"
    usr = sdk / "engines/usr"
    install(sdk)
    tools = usr / "bin"
    inventory = usr / "share/rustv-engine-packages.tsv"
    inventory.parent.mkdir()
    inventory.write_bytes(b"demo\t1\n")

    def call(action, issue=None):
        result = subprocess.run([app, sdk, action], cwd=work, timeout=20, text=True,
                                capture_output=True)
        if issue is None:
            assert result.returncode == 0, (action, result)
        else:
            assert result.returncode and issue in result.stderr, (action, result)
        return result.stdout

    assert call("profile") == "unavailable (requires bwrap and prlimit)\nnone\n"
    for name in ("bwrap", "prlimit", "pdftotext", "libreoffice", "ebook-convert"):
        binary = tools / name
        binary.touch()
        binary.chmod(0o600 if name == "ebook-convert" else 0o700)
    token = hashlib.sha1(inventory.read_bytes(), usedforsecurity=False).hexdigest()[:12]
    assert call("profile") == ("pdf=available, office=available, ebook=unavailable\n"
                                f"pdf-office-{token}\n")
    assert call("pdf") == "PDF\n"
    assert call("split") == "a" * 8191 + "雪\n"
    call("failed", "bundled document sandbox or converter exited with exit status: 17")
    call("bytes", "stream did not contain valid UTF-8")
    call("large", "document exceeds the output limit")
    assert call("rtf") == "RTF\n"
    call("timeout", "document conversion exceeded its timeout")
    call("capture")
    preview = work / "preview.png"
    assert preview.read_bytes() == b"\x89PNG\r\n\x1a\npayload"
    call("bad", "SDK display capture failed")
    assert preview.read_bytes() == b"\x89PNG\r\n\x1a\npayload"
    call("console")
    call("fresh")
    folder = work / "screen"
    assert not folder.exists()
    folder.mkdir(mode=0o700)
    held = folder / "held"
    held.write_bytes(b"busy")
    call("resume", "display directory is in use")
    assert held.read_bytes() == b"busy"
    held.unlink()
    call("resume")
    assert not folder.exists()


if __name__ == "__main__" and sys.platform == "linux":
    for driver in STAGES:
        with TemporaryDirectory(dir=ROOT / "build") as name:
            work = Path(name)
            app = work / "test"
            subprocess.run([driver, "build", SOURCE, "-o", app], check=True, timeout=180)
            exercise(work, app)
        print(driver.name, "checked document extraction, display sessions and safe screenshot replacement")
