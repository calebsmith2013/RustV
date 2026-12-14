# SPDX-License-Identifier: GPL-3.0-only
"""Keep desktop tests isolated from real notification services and clipboards."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from module_examples import ROOT, STAGES, SUFFIX, run

STUB = r'''#!/usr/bin/python3
import json
from pathlib import Path
import sys

tool = Path(sys.argv[0]).name
Path("request").write_text(json.dumps([tool, *sys.argv[1:]]))
if tool == "notify-send":
    raise SystemExit(0)
if tool == "wl-copy" or "-in" in sys.argv or "--input" in sys.argv:
    Path("clip").write_bytes(sys.stdin.buffer.read())
else:
    sys.stdout.buffer.write(Path("clip").read_bytes())
'''


def linux(work, exe):
    folder = work / "desktop helpers"
    folder.mkdir(exist_ok=True)
    env = dict(os.environ, PATH=str(folder), DISPLAY="", WAYLAND_DISPLAY="", LC_ALL="C.UTF-8")

    def request(*args, fail=False):
        result = subprocess.run([exe, *args], env=env, cwd=work, capture_output=True, timeout=25)
        assert (result.returncode != 0) == fail, (args, result.stderr)
        if fail:
            assert result.stderr, args
        return result.stdout

    def install(*tools):
        for program in tools:
            target = folder / program
            target.write_text(STUB)
            target.chmod(0o755)

    def check(*expected):
        assert json.loads((work / "request").read_text()) == list(expected), expected

    request("paste", fail=True)
    env["DISPLAY"] = ":isolated"
    request("copy", "no helper", fail=True)
    request("notice", "no helper", "test", fail=True)
    title = '--help "title"'
    body = 'a <b>rock & roll</b>\n$(touch unexpected)'
    value = 'one\ntwo 🧶\n"quoted" $HOME\n\n'
    install("notify-send")
    request("notice", title, body)
    check("notify-send", "--app-name=RustV", "--", title,
          'a &lt;b&gt;rock &amp; roll&lt;/b&gt;\n$(touch unexpected)')
    assert not (work / "unexpected").exists()
    install("xsel")
    request("copy", value)
    check("xsel", "--clipboard", "--input")
    assert request("paste") == value.encode() + b"\n"
    check("xsel", "--clipboard", "--output")
    install("xclip")
    request("copy", "")
    check("xclip", "-selection", "clipboard", "-in")
    assert request("paste") == b"\n"
    check("xclip", "-selection", "clipboard", "-out")
    env["WAYLAND_DISPLAY"] = "wayland-isolated"
    install("wl-copy", "wl-paste")
    request("copy", value)
    check("wl-copy", "--type", "text/plain;charset=utf-8")
    assert request("paste") == value.encode() + b"\n"
    check("wl-paste", "--no-newline", "--type", "text")
    clip = work / "clip"
    for invalid in (b"\xff", b"x" * (1024 * 1024 + 1)):
        clip.write_bytes(invalid)
        request("paste", fail=True)
    # A helper that is installed but reports an error must not silently
    # fall through to a different desktop's clipboard.
    (folder / "wl-paste").write_text("#!/bin/sh\nexit 2\n")
    clip.write_bytes(b"other")
    request("paste", fail=True)
    for path in folder.iterdir():
        path.unlink()


with tempfile.TemporaryDirectory(prefix="RustV desktop ") as directory:
    work = Path(directory).resolve()
    for driver in STAGES:
        assert run(work, ROOT / "tests/desktop_actions.rv", driver) == "desktop input checks passed\n"
        if sys.platform.startswith("linux"):
            linux(work, work / ("example" + SUFFIX))
        print(f"{driver.name} passed desktop checks on {sys.platform}")
    docs = (ROOT / "docs/api/system.md").read_text(encoding="utf-8")
    for example in re.findall(r"^```rustv\n(.*?)^```$", docs, re.M | re.S):
        source = work / "guide.rv"
        source.write_text(example, encoding="utf-8")
        assert run(work, source) == "Use copy, paste or notify.\n"
