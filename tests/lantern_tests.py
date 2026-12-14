# SPDX-License-Identifier: GPL-3.0-only
"""Run the live preview's Pearlight exercises in an SDK without the engine."""
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
driver = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "build/rustv").resolve()


def run(*args, error=None):
    result = subprocess.run([driver, *args], cwd=work, capture_output=True,
                            encoding="utf-8", timeout=180)
    if error is None:
        assert result.returncode == 0, result
    else:
        assert result.returncode and error in result.stderr, result
    return result


with tempfile.TemporaryDirectory(prefix="RustV orchard ") as directory:
    work = Path(directory)
    game = work / "orchard"
    assert run("--lantern").stdout.strip() == "Lantern core"
    notice = run("new", "--lantern", "--template", "pearlight", "--with-demo", "--with-tests", game).stdout
    assert "rustv test " in notice and "rustv play " in notice and "--tests" in notice
    assert (game / "demo.json").is_file()
    # Keep the preview download, installed samples and guide in sync.
    flight = ROOT / "bootstrap/starter_tests/flight_test.rv"
    guide = (ROOT / "docs/lantern-web.md").read_text(encoding="utf-8")
    harvest = guide.split("### Check the harvest in Pearlight", 1)[1].split("```rustv\n", 1)[1].split("```", 1)[0]
    assert (game / "flight_test.rv").read_bytes() == flight.read_bytes()
    assert (game / "harvest_test.rv").read_text(encoding="utf-8") == harvest
    run("check", game)
    tests = run("test", game).stdout
    for expected in ("ok  test_arrival", "ok  test_harvest", "2 passed, 0 failed"):
        assert expected in tests, tests

    # Neither a direct call nor one in a task can return an invented result.
    # One failed case must not prevent a later case from running.
    (game / "display_test.rv").write_text('''use lantern as art;
fn test_display() { let window = art.window("orchard", 320, 180); }
fn draw() { let frame = art.frame(16, 16); }
fn test_draw() { spawn draw(); }
''', encoding="utf-8")
    failed = run("test", game, error="test suite failed")
    for name in ("window", "frame"):
        assert f"lantern.{name} requires the Lantern SDK" in failed.stderr, failed
    assert "panicked at" not in failed.stderr and "rustv play --tests" in failed.stderr, failed
    assert "ok  test_harvest" in failed.stdout and "2 passed, 2 failed" in failed.stdout, failed
    assert "1 passed, 0 failed" in run("test", game, "--filter", "harvest").stdout

    # The test-only interface must never make a native game build succeed.
    output = work / "game.exe"
    output.write_bytes(b"previous game")
    run("build", game, "-o", output, error="need the Lantern SDK")
    assert output.read_bytes() == b"previous game"
    print("Pearlight movement, scoring, filtered tests and engine boundaries passed")
