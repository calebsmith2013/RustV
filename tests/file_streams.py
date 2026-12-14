"""Read bounded file streams and consume notifications from a real watcher."""
from pathlib import Path
import os
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
stages = sys.argv[1:] or [ROOT / "build" / f"rustv{i}" for i in range(3)]

with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    app = work / ("stream.exe" if os.name == "nt" else "stream")
    text = "seed\r\n🌱\n\nend"
    (work / "notes").write_bytes(text.encode())
    (work / "invalid").write_bytes(b"ok\n\xff\ntrailing")
    (work / "oversize").write_bytes(b"ok\n" + b"x" * 100_000)
    (work / "packet").write_bytes(b"abc\x00\xff")
    (work / "empty").write_bytes(b"")
    (work / "edits").mkdir()
    for driver in stages:
        subprocess.run([driver, "build", ROOT / "tests/file_streams.rv", "-o", app],
                       check=True, timeout=120)
        assert subprocess.check_output([app], cwd=work, text=True, timeout=25) == "streams\n"
        (work / "edits/note").unlink()

    doc = (ROOT / "docs/api/fs.md").read_text()
    example = work / "example.rv"
    for heading in ("Stream a file in the background", "Watch for edits"):
        body = doc.split(f"## {heading}\n", 1)[1]
        example.write_text(re.search(r"^\x60{3}rustv\n(.*?)^\x60{3}$", body, re.M | re.S)[1])
        subprocess.run([stages[-1], "build", example, "-o", app], check=True, timeout=120)
        if heading.startswith("Stream"):
            output = subprocess.check_output([app, "notes"], cwd=work, text=True, timeout=15)
            assert output == f"seed\n🌱\n\nend\n{len(text.encode())} bytes\n", output

print("Bounded reads, line limits, closing, invalid data, native edits and both guide examples passed")
