# SPDX-License-Identifier: GPL-3.0-only
"""Install the matching native and web component and compare both renderers."""
import base64
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

from lantern_pixels import rgba

ROOT = Path(__file__).resolve().parents[1]


def verify(kit, primary, dist, work):
    def call(*args, error="", env=None):
        result = subprocess.run([primary, *args], cwd=work, text=True, encoding="utf-8",
                                capture_output=True, timeout=200, env=env)
        assert (result.returncode != 0) == bool(error) and error in result.stderr, result
        return result.stdout

    components = kit / "components"
    name = (components / "lantern.sha256").read_text().splitlines()[0].split("  ")[1]
    installed = components / "lantern"
    if not installed.exists():
        assert "available" in call("sdk", "list")
        invalid = work / "bad component"
        invalid.mkdir()
        (invalid / name).write_bytes(b"not an archive")
        call("sdk", "add", "lantern", "--from", invalid, error="SHA-256 mismatch")
        assert not installed.exists() and not list(components.glob(".rustv-*"))
        call("sdk", "add", "lantern", "--from", dist)
        # Repeat installs recheck the local inventory without access to the source.
        call("sdk", "add", "lantern", "--from", invalid)
    assert "installed" in call("sdk", "list")
    assert "Verified installed" in call("sdk", "verify", "lantern")
    assert "LanternEngine" in call("--lantern")
    assert "3.4.14" in call("--sdl")
    modified = installed / "lantern-web/player.html"
    original = modified.read_bytes()
    try:
        modified.write_bytes(original + b"damage")
        call("sdk", "verify", "lantern", error="damaged Lantern file")
    finally:
        modified.write_bytes(original)
    assert not list(components.glob(".rustv-*"))
    # Both programs decode a typed JSON record and draw a known canvas.
    source = work / "paint.rv"
    source.write_text(r'''use std json;
use lantern;
json struct Paint(int color);
fn main() -> result<unit> {
    let ok(Paint::{color}): result<Paint> = json.decode("{\"color\":1459281}") else {
        return err("missing color");
    };
    let page = lantern.frame(64, 32)?;
    lantern.clear(page, color);
    print("ready");
    return ok(());
}
''', encoding="utf-8")
    png = work / "paint.png"
    call("preview", source, "-o", png)
    pixels = rgba(png.read_bytes(), 64, 32)
    assert pixels == bytes([0x16, 0x44, 0x51, 255]) * (64 * 32), pixels[:16]
    html = work / "paint.html"
    # A compiled browser export must not fall back to PATH rustc or rustup.
    env = dict(os.environ, PATH="", RUSTC="unavailable", CARGO_HOME=str(work / "no cargo"))
    # Exercise the same launch from a shell without rustup's loader paths.
    for key in ("DYLD_LIBRARY_PATH", "DYLD_FALLBACK_LIBRARY_PATH", "LD_LIBRARY_PATH"):
        env.pop(key, None)
    call("web", source, "-o", html, env=env)
    page = html.read_text(encoding="utf-8")
    data = base64.b64decode(re.search(r'^const RUSTV_GAME = "(.+)";$', page, re.M)[1], validate=True)
    assert data.startswith(b"\0asm") and "rustv-frontend" not in page
    script = '''const {compiledGame} = require(process.argv[1]);
const result = compiledGame(require("fs").readFileSync(0))({args: []});
require("assert").strictEqual(result.stdout, "ready\\n");
process.stdout.write(Buffer.from(result.frame.data));'''
    assert subprocess.check_output(["node", "-e", script, ROOT / "web/worker.js"],
                                   input=data, timeout=60) == pixels
    report = work / "inventory report.wasm"
    call("web", "--console", ROOT / "tests/portable_language.rv", "-o", report, env=env)
    run = '''const {compiledProgram} = require(process.argv[1]);
const result = compiledProgram(require("fs").readFileSync(0))({args: []});
require("assert").strictEqual(result.status, 0, result.error);
require("assert").strictEqual(result.frame, undefined);
process.stdout.write(result.stdout);'''
    assert subprocess.check_output(["node", "-e", run, ROOT / "web/worker.js"],
                                   input=report.read_bytes(), timeout=60) == b"milk 00->04, tea 02->05\n"
    call("web", "--console", ROOT / "tests/json_stream.rv", "-o", report, env=env)
    expected = "$.items[1].quantity: expected int, found text at line 1 column 68\n茶🍵 123 4\n"
    assert subprocess.check_output(["node", "-e", run, ROOT / "web/worker.js"],
                                   input=report.read_bytes(), timeout=60) == expected.encode("utf-8")
    for fixture, expected in (
        ("format_fields", "read 0\nread 1\n+12.5% ···12.5%\n".encode("utf-8")),
        ("matrix", b"det -4 fit 0.90 0.90\n"),
        ("stats_numeric", b"line 9 -2 sample 2\n"),
        ("unicode", "é 5 9\n".encode("utf-8")),
        ("csv_typed", b'CSV record 3 field "count": expected an integer\ntyped CSV ok\n'),
        ("borrowed_reads", b"11\n"),
        ("ordered_collections", b"stack and multimap ok\n"),
        ("graph", b"graph ok\n"),
        ("iter", b"start\npull 1\npull 2\npull 3\nstop\nlazy iterators ok\n"),
    ):
        call("web", "--console", ROOT / f"tests/{fixture}.rv", "-o", report, env=env)
        actual = subprocess.check_output(["node", "-e", run, ROOT / "web/worker.js"],
                                         input=report.read_bytes(), timeout=60)
        assert actual == expected, (fixture, actual)
    call("new", "--lantern", "--template", "pearlight", "--with-demo", "lantern game")
    project = work / "lantern game"
    call("preview", "--replay", project / "demo.json", project, "-o", "replay.png")
    assert (work / "replay.png").read_bytes().startswith(b"\x89PNG")
    call("package", "--compiled", "--replay", project / "demo.json", project, "-o", "game.html", env=env)
    assert 'const RUSTV_GAME = "' in (work / "game.html").read_text(encoding="utf-8")
    print("Verified optional Lantern installation, native replay, compiled web and 2,048 identical pixels")


if __name__ == "__main__":
    kit, dist = (Path(value).resolve() for value in sys.argv[1:])
    with tempfile.TemporaryDirectory(prefix="lantern installed ") as temp:
        verify(kit, kit / ("rustv.exe" if os.name == "nt" else "rustv"), dist, Path(temp))
