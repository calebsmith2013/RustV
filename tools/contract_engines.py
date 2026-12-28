# SPDX-License-Identifier: GPL-3.0-only
"""A private, inert Linux SDK engine loader for worker tests."""
import sys

# Stand in for the SDK loader. Inspect its argv only. In particular, a
# display device name is never used to open or mount an actual device.
LOADER = r'''
import json
from pathlib import Path
import sys

args = sys.argv[1:]
assert args[0] == "--library-path" and args[2].endswith("/usr/bin/bwrap")
assert "--unshare-all" in args and "--die-with-parent" in args
assert args[args.index("--cap-drop") + 1] == "ALL"
if "/usr/bin/prlimit" in args:
    assert "--fsize=33554432" in args and "--cpu=120" in args
    offset = args.index("document-extract") + 1
    converter = args[offset:]
    source = args[args.index("--ro-bind", args.index("--ro-bind") + 1) + 1]
    data = Path(source).read_bytes()
    if data == b"%PDF-failed":
        sys.exit(17)
    if data == b"%PDF-bytes":
        sys.stdout.buffer.write(b"\xff")
        sys.exit(0)
    if data == b"%PDF-large":
        for _ in range(32):
            sys.stdout.buffer.write(b"x" * 1048576)
        sys.stdout.buffer.write("雪".encode())
        sys.exit(0)
    if data == b"%PDF-split":
        sys.stdout.buffer.write(b"a" * 8191 + "雪".encode())
        sys.exit(0)
    if data == b"%PDF-wait":
        import time
        time.sleep(3)
    if data.startswith(b"%PDF"):
        assert converter == ["/usr/bin/pdftotext", "-enc", "UTF-8", "-nopgbrk",
                             "/work/document.pdf", "/work/document.txt"]
        print("PDF", end="")
    else:
        assert data == b"{\\rtf1}" and converter[0] == "/usr/bin/libreoffice"
        assert "--headless" in converter and converter[-1] == "/work/document.rtf"
        print("RTF", end="")
elif args[-1] == "snapshot":
    assert args[-4:-2] == ["--", "/usr/bin/rustv-desktop"]
    assert args[args.index("RUSTV_FRAMEBUFFER") + 1] == ""
    sys.stdout.buffer.write(b"\x89PNG\r\n\x1a\npayload" if args[-2] == "capture" else b"bad")
else:
    assert args[-4:-2] == ["--", "/usr/bin/rustv-desktop"]
    framebuffer = args[args.index("RUSTV_FRAMEBUFFER") + 1]
    if args[-1] == "interactive":
        assert framebuffer == "/dev/fb23"
        assert args[args.index("RUSTV_KEYBOARD") + 1] == "/dev/input/event4"
    else:
        assert args[-1] == "virtual" and framebuffer == ""
        folder = Path(args[args.index("--bind") + 1])
        assert folder.is_dir() and folder.stat().st_mode & 0o077 == 0
    print('{"ready":true}', flush=True)
    print("send", flush=True)
    assert json.loads(sys.stdin.readline()) == ["line", "two\nlines", "\U0001f319"]
    print("done", flush=True)
'''


def install(sdk):
    usr = sdk / "engines/usr"
    loader = usr / "lib/x86_64-linux-gnu/ld-linux-x86-64.so.2"
    loader.parent.mkdir(parents=True)
    loader.write_text(f"#!{sys.executable}\n" + LOADER)
    loader.chmod(0o700)
    (usr / "bin").mkdir(exist_ok=True)
    (usr / "bin/rustv-desktop").touch()
