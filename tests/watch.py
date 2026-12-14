# SPDX-License-Identifier: GPL-3.0-only
"""Watch a real project through edits and errors, and verify command packaging."""
import os
from pathlib import Path
from queue import Queue, Empty
import subprocess
import sys
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[1]
driver = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "build/rustv").resolve()

with tempfile.TemporaryDirectory(prefix="RustV watch ") as tmp:
    root = Path(tmp)

    def run(*args, fail=None, cwd=root):
        result = subprocess.run([driver, *args], cwd=cwd, capture_output=True, text=True, timeout=180)
        if fail is None:
            assert result.returncode == 0, (args, result)
        else:
            assert result.returncode and fail in result.stderr, (args, fail, result)
        return result.stdout

    run("new", "pond")
    pond = root / "pond"
    run("new", "--lib", "music")
    library = root / "music/lib.rv"
    manifest = pond / "RustV.toml"
    manifest.write_text(manifest.read_text() + '\n[dependencies]\nlib = "../music"\n')
    (pond / "main.rv").write_text('fn main() { print(int_text(double(21))); }')
    run("watch", "--lib", "--once", "music")
    assert "42" in run("watch", "run", "pond", "--once")
    run("watch", "--interval", "0", fail="polling interval")
    run("watch", "build", "--lib", fail="usage")
    run("package", "--native", "pond")
    binary = pond / ".rustv/dist" / ("pond.exe" if os.name == "nt" else "pond")
    assert subprocess.check_output([binary], text=True) == "42\n"
    run("package", "--native", "pond", "-o", library, fail="aliases")
    assert "fn double" in library.read_text()
    run("play", "--port", "99999", fail="port")
    run("play", "--once", "--port", "9000", fail="usage")
    run("play", "--compiled", "--native", fail="usage")
    assert "--tests" in run("play", "--help")
    for flag in ["--compiled", "--native", "--once"]:
        run("play", flag, "--tests", fail="live playground")
    run("package", "--tests", fail="live playground")
    run("package", "pond", "-o", "bad.pdf", fail=".html")
    run("package", "--native", "--replay", "file", fail="usage")
    run("new", "--lantern", "visual")
    visual = root / "visual"
    if (driver.parent / "site/index.html").is_file() or os.environ.get("RUSTV_DOCS"):
        run("play", "--once", "--no-open", "visual")
        run("package", cwd=visual)
        page = visual / ".rustv/dist/visual.html"
        first = page.read_bytes()
        assert first == (visual / ".rustv/build/visual.html").read_bytes()
        assert b"@@OPTIONS@@" not in first and b"connect-src 'none'" in first
        source = visual / "main.rv"
        source.write_text("fn main() { @; }")
        run("package", cwd=visual, fail="unexpected")
        assert page.read_bytes() == first
        source.write_text("fn main() {}")
        run("package", cwd=visual, fail="web builds need")
        assert page.read_bytes() == first

    fixtures = pond / "tests/fixtures"
    fixtures.mkdir(parents=True)
    fixture = fixtures / "score.txt"
    fixture.write_text("42")
    case = pond / "tests/score.rv"
    case.write_text('''use std test;
fn test_score() -> result<unit> {
    test.equal(test.fixture("score.txt")?, int_text(double(21)));
    return ok(());
}
''')
    lines = Queue()
    log = []

    def drain(stream):
        for line in stream:
            lines.put(line.rstrip())
        lines.put(None)

    def wait_for(marker):
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            try:
                line = lines.get(timeout=max(0.01, deadline - time.monotonic()))
            except Empty:
                break
            if line is None:
                break
            log.append(line)
            if marker in line:
                return
        raise AssertionError((marker, log[-18:]))

    watch = subprocess.Popen([driver, "watch", "test", "--interval", "75"], cwd=pond,
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    try:
        threading.Thread(target=drain, args=(watch.stdout,), daemon=True).start()
        wait_for("Passed")
        fixture.write_text("43")
        wait_for("FAILED  test_score")
        wait_for("Failed")
        library.write_text("fn double(int value) -> int { return value * 2 + 1; }\n")
        wait_for("Passed")
        before = manifest.read_text()
        manifest.write_text("invalid TOML")
        wait_for("Failed")
        manifest.write_text(before)
        wait_for("Passed")
        second = pond / "bonus.test.rv"
        second.write_text("fn test_bonus() -> bool { return true; }")
        wait_for("2 passed, 0 failed")
        wait_for("Passed")
        second.unlink()
        wait_for("1 passed, 0 failed")
        wait_for("Passed")
    finally:
        watch.terminate()
        watch.wait(timeout=15)
    print(driver.name, "watch recovery, manifests, dependencies, fixtures, source discovery and packaging passed")
