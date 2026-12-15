"""Run the public command, hash and stream APIs on real byte streams and paths."""
from pathlib import Path
import os
import re
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]

guide = (ROOT / "docs/capabilities.md").read_text(encoding="utf-8")
catalog = guide.split("| Task | Standard modules |", 1)[1].split("\n\n", 1)[0]
documented = sorted(re.findall(r"\[(\w+)\]\(api/\1\.md\)", catalog))

with tempfile.TemporaryDirectory() as tmp:
    work = Path(tmp)
    data = work / os.fsdecode(b"test-\xff")
    data.write_bytes(b"one\r\n\nlast")
    for name in ["rustv0", "rustv1"]:
        driver = ROOT / "build" / name
        modules = subprocess.check_output([driver, "--modules"], text=True).splitlines()
        assert modules == sorted(set(modules)), (name, modules)
        assert modules == documented, (name, modules, documented)
        assert {"binary", "cli", "graph", "hash", "http", "io", "iter", "ranges", "unicode"} <= set(modules), modules
        app = work / "test"
        subprocess.run([driver, "build", ROOT / "tests/sdk_cli.rv", "-o", app], check=True)
        result = subprocess.run([app, data], input=b"\0\xffA\0B", capture_output=True, timeout=15)
        assert (result.returncode, result.stdout, result.stderr) == (0, b"A\0B", b""), result
        subprocess.run([driver, "build", ROOT / "examples/checksum.rv", "-o", app], check=True)
        got = subprocess.check_output([app, "-b"], input=b"")
        assert got == b"af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262\n"
        assert subprocess.check_output([app, "-b", data]) == subprocess.check_output(
            [app, "-b", "-"], input=data.read_bytes())
        help_msg = subprocess.check_output([app, "--help"])
        assert b"Usage: checksum" in help_msg and b"--bare" in help_msg
        bad = subprocess.run([app, "--oops"], capture_output=True)
        assert bad.returncode == 2 and not bad.stdout and b"--oops" in bad.stderr, bad
