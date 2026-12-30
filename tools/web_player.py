"""Construct the one-file player for both compiler and playground exports."""
from pathlib import Path
import base64
import io
import json
import re
import zipfile

ROOT = Path(__file__).resolve().parents[1]
WEB = ROOT / "web"
DOCS = ROOT / "docs"


def encode(data):
    return base64.b64encode(data).decode("ascii")


def licenses(folder, engine):
    data = io.BytesIO()
    contents = {
        "RustV-LICENSE.txt": (ROOT / "LICENSE").read_bytes(),
        "RustV-RUNTIME-EXCEPTION.md": (ROOT / "RUNTIME-EXCEPTION.md").read_bytes(),
        "RustV-CREDITS.md": (ROOT / "CREDITS.md").read_bytes(),
        "SDL-LICENSE.txt": (ROOT / "stdlib/sdl/LICENSE.txt").read_bytes(),
        "SDL-rotate-LICENSE.txt": (ROOT / "stdlib/sdl/LICENSE.rotate.txt").read_bytes(),
        "SDL-yuv2rgb-LICENSE.txt": (ROOT / "stdlib/sdl/LICENSE.yuv2rgb.txt").read_bytes(),
        "third-party.txt": (folder / "third-party.txt").read_bytes(),
    }
    if engine:
        contents["LanternEngine.txt"] = engine.encode()
    if (folder / "rust-library.html").exists():
        contents["rust-library.html"] = (folder / "rust-library.html").read_bytes()
    with zipfile.ZipFile(data, "w") as archive:
        for name, body in contents.items():
            # Fixed timestamps keep repeated builds byte-identical.
            archive.writestr(zipfile.ZipInfo(name), body, compress_type=zipfile.ZIP_DEFLATED)
    return encode(data.getvalue())


def template(worker, notices, engine=None, *, compiled=False):
    symbols = re.search(r'(?s)<svg class="symbols".*?</svg>', (DOCS / "index.html").read_text())
    if not symbols:
        raise ValueError("missing player icons")
    html = (WEB / "player.html").read_text()
    for key, value in {
        "MARK": encode((DOCS / "assets/mark.svg").read_bytes()),
        "SYMBOLS": symbols.group(0),
        "STYLE": (WEB / "player.css").read_text(),
        "TARGET": "RustV · WebAssembly" if compiled or engine else "RustV · Playground",
        "NOTICES": licenses(notices, engine),
        "WORKER": json.dumps(worker).replace("<", r"\u003c"),
        "LIVE": (DOCS / "live.js").read_text(),
        "HOST": (DOCS / "project.js").read_text() + (WEB / "player.js").read_text(),
    }.items():
        if "@@" + key + "@@" not in html:
            raise ValueError(f"missing player field {key}")
        html = html.replace("@@" + key + "@@", value)
    if html.lower().count("</script") != 1 or re.findall(r"@@[A-Z]+@@", html) != ["@@PROGRAM@@", "@@OPTIONS@@"]:
        raise ValueError("invalid web player template")
    return html
