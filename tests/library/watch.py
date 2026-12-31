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

ROOT = Path(__file__).resolve().parents[2]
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
    assert "--incremental-dir" in run("watch", "--help")
    run("watch", "--lib", "--once", "music")
    assert "42" in run("watch", "run", "pond", "--once")
    run("watch", "--once", "pond", "--locked", fail="Run rustv lock first")
    run("watch", "run", "pond", "--filter", "test", fail="usage")
    run("watch", "test", "--filter", fail="expected a value")
    run("watch", "--incremental-dir", "", fail="usage")
    run("watch", "--once", "pond", "--incremental-dir", "check cache ✓")
    assert any(p.is_file() for p in (root / "check cache ✓").rglob("*"))
    run("watch", "--interval", "0", fail="polling interval")
    for interval in ("+0050", "60000"):
        run("watch", "--interval", interval, "--fast", "--once", "pond")
    for interval in ("-50", "60001", "1_00"):
        run("watch", "--interval", interval, fail="polling interval")
    run("watch", "--interval", "50", "--interval", "60", fail="duplicate --interval")
    run("watch", "--fast", "--incremental-dir", "ignored", "--once", "pond", fail="usage")
    assert not (root / "ignored").exists()
    if os.name != "nt":
        cache = root / os.fsdecode(b"watch-\xff")
        run("watch", "--once", "pond", "--incremental-dir", cache, fail="UTF-8 incremental directory")
        assert not cache.exists()
        reader, writer = os.pipe()
        os.close(reader)
        with os.fdopen(writer, "wb") as pipe:
            closed = subprocess.run([driver, "watch", "--fast", "--once", "pond"], cwd=root,
                                    stdout=pipe, stderr=subprocess.PIPE, timeout=30)
        assert closed.returncode and closed.stderr and b"panicked" not in closed.stderr, closed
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
    run("watch", "test", "pond", "--filter", "absent", "--once", fail="no cases matched")
    # Files above the small-asset threshold must still detect same-size
    # source edits even if the timestamp never changes.
    padded = "fn double(int value) -> int { return value * 2 + 0; }\n//" + "x" * (128 * 1024)
    library.write_text(padded)
    run("lock", "pond")
    assert "1 passed" in run("watch", "test", "pond", "--filter", "score", "--locked", "--once")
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

    watch = subprocess.Popen([driver, "watch", "test", "--interval", "75", "--locked",
                              "--incremental-dir", ".rustv/test cache"], cwd=pond,
                             stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    try:
        threading.Thread(target=drain, args=(watch.stdout,), daemon=True).start()
        wait_for("Passed")
        assert any(p.is_file() for p in (pond / ".rustv/test cache").rglob("*"))
        for path in (library, fixture):
            os.utime(path, (time.time() - 3600,) * 2)
        try:
            unexpected = lines.get(timeout=0.6)
        except Empty:
            pass
        else:
            raise AssertionError(("recompiled on a timestamp-only change", unexpected))
        fixture.write_text("43")
        wait_for("FAILED  test_score")
        wait_for("Failed")
        modified = library.stat().st_mtime_ns
        replacement = library.with_suffix(".tmp")
        replacement.write_text(padded.replace("+ 0", "+ 1"))
        os.utime(replacement, ns=(modified, modified))
        replacement.replace(library)
        wait_for("out of date")
        wait_for("Failed")
        run("lock", "pond")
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
    print(driver.name, "watch recovery, locks, filtering, incremental checks, large edits, fixtures and packaging passed")
