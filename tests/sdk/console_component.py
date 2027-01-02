# SPDX-License-Identifier: GPL-3.0-only
"""Compare native word_count with a standalone HTML file and raw WebAssembly."""
import base64
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def verify(kit, primary, dist, work):
    components = kit / "components"
    assert not (components / "lantern").exists()
    assert not (components / "http").exists()
    pin = (components / "console.sha256").read_text()
    archive = dist / pin.splitlines()[0].split("  ")[1]
    assert "lantern_engine" not in pin
    source = ROOT / "examples/word_count.rv"
    native = work / ("word_count" + primary.suffix)
    html, raw = work / "count.html", work / "count.wasm"

    def call(*args, error="", env=None):
        result = subprocess.run([primary, *args], text=True, encoding="utf-8",
                                cwd=work, env=env, capture_output=True, timeout=240)
        assert (result.returncode != 0) == bool(error) and error in result.stderr, result
        return result.stdout

    installed = components / "console"
    if not installed.exists():
        assert "console  available" in call("sdk", "list")
        call("web", "--console", source, "-o", raw, error="sdk add console")
        assert not raw.exists()
        invalid = work / "wrong console"
        invalid.mkdir()
        (invalid / archive.name).write_bytes(b"wrong archive")
        call("sdk", "add", "console", "--from", invalid, error="SHA-256 mismatch")
        assert not installed.exists()
        call("sdk", "add", "console", "--from", dist)
    assert "console  installed" in call("sdk", "list")
    assert "Verified installed" in call("sdk", "verify", "console")
    assert not list(components.glob(".rustv-*"))
    assert {p.name for p in (installed / "lib").iterdir()} == {
        "librustv_web.rlib"
    }

    call("build", source, "-o", native)
    env = dict(os.environ, PATH="", CARGO_HOME=str(work / "no Cargo"))
    for key in ("LD_LIBRARY_PATH", "DYLD_LIBRARY_PATH", "RUSTV_SDK", "RUSTC"):
        env.pop(key, None)
    arguments = ["pear fig pear\t雪\u2003fig a,b"]
    call("web", "--console", source, "-o", html, "--", *arguments, env=env)
    raw_source = source
    if sys.platform.startswith("linux"):
        # Keep native paths intact while passing only UTF-8 flags to the backend.
        directory = work / os.fsdecode(b"console-\xff")
        directory.mkdir()
        raw_source = directory / source.name
        raw_source.write_bytes(source.read_bytes())
        raw = directory / raw.name
    call("web", "--console", raw_source, "-o", raw, env=env)
    if raw_source != source:
        assert set(raw.parent.iterdir()) == {raw_source, raw}
    page = html.read_text(encoding="utf-8")
    options = json.loads(re.search(r"^const RUSTV_INPUT = (.+);$", page, re.M)[1])
    assert options["console"] and [base64.b64decode(s).decode() for s in options["args"]] == arguments
    inline = base64.b64decode(re.search(r'^const RUSTV_GAME = "(.+)";$', page, re.M)[1], validate=True)
    assert inline == raw.read_bytes()
    for flags, error in [
        (["--console", "-O", "-O"], "duplicate -O"),
        (["--console", "-O3", "-O3"], "duplicate -O3"),
        (["--console", "-O", "-O3"], "choose either -O or -O3"),
        (["--simd", "--console", "--simd"], "duplicate --simd"),
        (["--playground", "--console", "--simd"], "needs a compiled --console"),
        (["-O3"], "needs a compiled --console"),
        (["-O"], "needs a compiled --console"),
        (["--playground", "--console", "-O"], "needs a compiled --console"),
    ]:
        call("web", *flags, source, "-o", html, env=env, error=error)
        assert html.read_text(encoding="utf-8") == page
    fast = work / "optimized.wasm"
    call("web", "--console", source, "-O", "-o", fast, env=env)
    optimized = fast.read_bytes()
    assert optimized != inline, "the optimized build matched the default binary"
    # The second -O is program input. It is outside the compiler's option list.
    fast_page = work / "optimized.html"
    call("web", "-O", "--console", source, "-o", fast_page, "--", "-O", env=env)
    document = fast_page.read_text(encoding="utf-8")
    initial = json.loads(re.search(r"^const RUSTV_INPUT = (.+);$", document, re.M)[1])
    assert [base64.b64decode(s).decode() for s in initial["args"]] == ["-O"]
    code = re.search(r'^const RUSTV_GAME = "(.+)";$', document, re.M)[1]
    assert base64.b64decode(code, validate=True) == optimized
    speed = work / "speed.wasm"
    call("web", "--console", "-O3", source, "-o", speed, env=env)
    vector = work / "vector.html"
    call("web", "--simd", "--console", source, "-O3", "-o", vector, "--", "--simd", "-O3", env=env)
    vector_html = vector.read_text(encoding="utf-8")
    options = json.loads(re.search(r"^const RUSTV_INPUT = (.+);$", vector_html, re.M)[1])
    assert [base64.b64decode(s).decode() for s in options["args"]] == ["--simd", "-O3"]
    payload = re.search(r'^const RUSTV_GAME = "(.+)";$', vector_html, re.M)[1]
    vector_program = base64.b64decode(payload, validate=True)
    run = """const {compiledProgram} = require(process.argv[1]);
const {status, stdout, stderr, error} = compiledProgram(require("fs").readFileSync(0))(
    {args:JSON.parse(process.argv[2]), stdin:""});
if (error) throw new Error(error);
process.stdout.write(JSON.stringify([status, stdout, stderr]));"""
    for args in [arguments, ["word word"], [""], [], ["one", "two"]]:
        reference = subprocess.run([native, *args], cwd=work, capture_output=True,
                                   text=True, encoding="utf-8", timeout=60)
        assert reference.returncode == (0 if len(args) == 1 else 2), reference
        for program in [inline, optimized, speed.read_bytes(), vector_program]:
            actual = json.loads(subprocess.check_output(
                ["node", "-e", run, ROOT / "web/worker.js", json.dumps(args)],
                cwd=work, input=program, timeout=60))
            assert actual == [reference.returncode, reference.stdout, reference.stderr], (args, actual, reference)
    # Graphical exports must require the matching Lantern component and
    # leave a previous successful output intact.
    visual = work / "drawing.rv"
    visual.write_text('use lantern; fn main() -> result<unit> { let f = lantern.frame(8, 8)?; '
                      'lantern.clear(f, 42); ok(()) }\n')
    call("web", visual, "-o", raw, error="sdk add lantern")
    assert raw.read_bytes() == inline
    subprocess.run(["node", ROOT / "tests/browser/station_console.cjs", primary], cwd=work,
                   check=True, timeout=600)
    print("Console-only kit matched native output and exit status on five inputs. Byte sizes",
          json.dumps({key: path.stat().st_size for key, path in
                      (("download", archive), ("native", native), ("html", html), ("wasm", raw), ("optimized", fast))}))


if __name__ == "__main__":
    kit = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory(prefix="RustV console ") as tmp:
        verify(kit, kit / ("rustv1.exe" if os.name == "nt" else "rustv1"),
               Path(sys.argv[2]).resolve(), Path(tmp))
