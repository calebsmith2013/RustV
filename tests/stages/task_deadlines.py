# SPDX-License-Identifier: GPL-3.0-only
"""Check operating system writes separately from deterministic clock replays."""
from pathlib import Path
import subprocess
import sys
import tempfile

from library_reference import ROOT, run_reference

drivers = [Path(arg).resolve() for arg in sys.argv[1:]] or [ROOT / f"build/rustv{i}" for i in range(3)]


def run(*args, fail=None):
    command = [driver, "test", *args]
    proc = subprocess.run(command, capture_output=True, text=True, cwd=work, timeout=150)
    if fail is not None:
        assert proc.returncode and fail in proc.stderr, (command, proc)
    else:
        assert proc.returncode == 0, (command, proc)
    return proc.stdout


for driver in drivers:
    with tempfile.TemporaryDirectory(prefix="deadline tests ") as directory:
        work = Path(directory)
        report = work / "report.txt"
        report.write_text("previous")
        assert "3 passed" in run(ROOT / "tests/programs/concurrency/task_deadlines.rv")
        assert report.read_text() == "published" and list(work.iterdir()) == [report]
        paused = ROOT / "tests/programs/concurrency/paused_clock.rv"
        assert "3 passed" in run("--virtual-time", paused)
        source = ROOT / "tests/programs/concurrency/task_clock.rv"
        trace = work / "schedule.txt"
        assert "4 passed" in run("--record-time", trace, source)
        text = trace.read_text()
        assert text.startswith("rustv-time-v1\n") and text.count("case test_") == 4
        assert text.count("select cancelled") == 2 and text.count("select left") == 1, text
        assert "30000 event delivering" in text and "advance 29999" in text, text
        count = 100 if driver == drivers[-1] else 2
        output = run("--replay-time", trace, "--repeat", str(count), source)
        assert output.count(f" {count} times") == 4 and "4 passed" in output
        run("--record-time", trace, source, fail="cannot create")
        assert trace.read_text() == text
        broken = work / "broken.trace"
        header = "rustv-time-v1\n"
        for data, error in [("", "expected a rustv-time-v1 trace"),
                            ("other\n", "expected a rustv-time-v1 trace"),
                            (header + "0 event first\n", "missing time trace case"),
                            (header + "case \n", "empty or duplicate case"),
                            (header + "case a\ncase b\ncase a", "empty or duplicate case"),
                            (header + "case a\n" + "x" * 1048576, "trace exceeds 1 MiB")]:
            broken.write_bytes(data.encode())
            run("--replay-time", broken, source, fail=error)
        broken.write_bytes(text.rstrip("\n").replace("\n", "\r\n").encode())
        assert "4 passed" in run("--replay-time", broken, "--repeat", "+1", source)
        run("--replay-time", broken, "--repeat", "10001", source, fail="choose 1 to 10000")
        run("--replay-time", broken, "--record-time", trace, source, fail="choose either")
        changed = work / "changed.rv"
        changed.write_text(source.read_text().replace("deliver(29999,", "deliver(90000,"))
        # The recorded step drives the actual scheduler even after a source edit.
        assert "1 passed" in run(changed, "--replay-time", trace, "--filter", "before")
        # Preserve the existing unsigned decimal replay grammar, including
        # a leading plus sign. A bad step must never advance the scheduler.
        trace.write_text(text.replace("advance 29999", "advance +0029999"))
        assert "1 passed" in run(changed, "--replay-time", trace, "--filter", "before")
        trace.write_text(text.replace("advance 29999", "advance 18446744073709551616"))
        run(changed, "--replay-time", trace, "--filter", "before", fail="time replay diverged")
        trace.write_text(text.replace("event delivering", "event late"))
        run(source, "--replay-time", trace, "--filter", "before", fail="time replay diverged")
        changed.write_text('''use std test;
fn test_failed() -> result<unit> {
    test.event("entered")?;
    err("intentional failure")
}
''')
        ordinary = work / "ordinary.rv"
        ordinary.write_text("use std test; fn test_no_clock() -> result<unit> { test.advance(0) }")
        run(ordinary, fail="use rustv test --virtual-time")
        failure = work / "failure.trace"
        run(changed, "--record-time", failure, fail="intentional failure")
        run(changed, "--replay-time", failure, fail="intentional failure")
        assert "event entered" in failure.read_text()
        run(changed, fail="use rustv test --virtual-time")
        run(changed, "--repeat", "2", fail="--repeat needs --replay-time")
        # A successful test cannot discard a trailing event from its replay.
        changed.write_text(changed.read_text().replace('err("intentional failure")', 'ok(())'))
        assert "1 passed" in run(changed, "--replay-time", failure)
        failure.write_text(failure.read_text() + "0 event skipped\n")
        run(changed, "--replay-time", failure, fail="time replay ended early after 1 event")
        run(changed, "--virtual-time", "--bench", fail="virtual time requires running tests")
        if driver == drivers[-1]:
            run_reference(driver, work, "task", {"Wait for readings or configuration": "Twice the reading is 68\n"})

print("Deadlines, staged publication, mixed queues, cancellation and 100 independent clock replays per case passed")
