"""Native channel semantics, including the text API from 0.0.2."""
from pathlib import Path
import os
import re
import subprocess
import sys
import tempfile

from library_reference import run_reference

ROOT = Path(__file__).resolve().parents[2]
stages = sys.argv[1:] or [ROOT / "build" / f"rustv{i}" for i in range(3)]


def run(driver, inputs, app, expected):
    subprocess.run([driver, "build", inputs, "-o", app], check=True, timeout=120)
    def one_cpu():
        os.sched_setaffinity(0, {min(os.sched_getaffinity(0))})

    for setup in [None, one_cpu] if hasattr(os, "sched_setaffinity") else [None]:
        result = subprocess.run(
            [app], check=True, capture_output=True, text=True, timeout=20,
            preexec_fn=setup,
        )
        assert result.stdout == expected, (driver, setup, result)


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    app = work / ("app.exe" if os.name == "nt" else "app")
    source = work / "main.rv"
    for driver in stages:
        source.write_text("""use std task;
fn once(int n) -> result<int> { ok(n) }
fn run() -> result<int> {
    let mut count = 0;
    let first = task.retry(2,0,0,once)?;
    let second = task.retry_until(task.cancellation(),2,0,0,once)?;
    task.retry(2,0,0,|n| -> result<int> { count += 1; ok(first+count) })
}
""")
        generated = work / "retry.rs"
        subprocess.run([driver, "emit-module", source, "-o", generated], check=True, timeout=30)
        output = generated.read_text()
        for call in ("rv_retry", "rv_retry_until"):
            assert f"rustv_modules::task::{call}(" in output, (driver, call)
        assert output.count("rustv_modules::__rustv_attempts!(") == 1, driver
        run(driver, ROOT / "tests/programs/concurrency/task_channels.rv", app, "channels\n")
        run(driver, ROOT / "tests/programs/concurrency/task_scope.rv", app, "scoped\n")
        run(driver, ROOT / "tests/programs/concurrency/task_jobs.rv", app, "tasks\n")
        run(driver, ROOT / "tests/programs/concurrency/task_pools.rv", app, "pool scopes\n")
        for snippet, message in (
            ("fn bad() { task.cance(task.cancellation()); }", "did you mean `cancel`"),
            ("fn bad(task.Scope<int> s, fn(int) -> result<int> f) { task.fork(s, 1, f); }", "need an owned function"),
            ("fn bad(task.Scope<int> s) { task.fork(s, 1, |n| ok(true)); }", "expected `int`, found `bool`"),
            ("fn bad() { task.map_limit([1], 1); }", "expects 3 arguments"),
            ("fn bad() { task.submit(task.group(), 1, |a,b| a); }", "must take 1 argument"),
            ("fn bad(fn(int) -> int f) { task.parallel_map([1], f); }", "need an owned function"),
            ("fn bad(fn(int) -> int f) { task.map_limit([1], 2, |a| f(a)); }", "cannot capture borrowed callback f"),
            ("fn bad() { let mut x = 0; task.submit(task.group(), 1, |n| { x += n; }); }", "immutable binding x"),
        ):
            source.write_text("use std task;\n" + snippet + "\n")
            error = subprocess.run([driver, "emit-module", source, "-o", work / "out.rs"],
                                   capture_output=True, text=True, timeout=30)
            assert error.returncode and message in error.stderr, (driver, snippet, error)
        source.write_text("""use std task;
fn main() -> result<unit> {
    let queue: task.Channel<int> = task.channel_of(1)?;
    task.send(queue.sender, "not a number")?;
    return ok(());
}
""")
        error = subprocess.run([driver, "check", source], capture_output=True, text=True, timeout=90)
        assert error.returncode and "main.rv:4" in error.stderr and "expected `int`, found `text`" in error.stderr, error
    doc = (ROOT / "docs/api/task.md").read_text()
    examples = re.findall(r"^\x60{3}rustv\n(.*?)^\x60{3}$", doc, re.M | re.S)
    for code, expected in zip(examples[:3], ["ready\nno more messages\n", "Owls score 3 through Amal\n",
                                           "Round over\nnext round\n"], strict=True):
        source.write_text(code)
        run(stages[-1], source, app, expected)

    run_reference(stages[-1], work, "task", {
        "Stop a branch of work": "preview stopped\nsaved 14\n",
        "Bound parallel work": "total 15\ntotal 6\ntotal 24\n",
        "Reuse a worker pool": "2 workers, squares 1 4 9\n2 workers, squares 16 25 36\n",
        "Finish or cancel a group": "pending 1\ncompleted 0\nread 20\n",
        "Retry temporary failures": "ready after 2\nskipped\n",
    })

print("Queues, cancellation, job groups, bounded maps, retries, selection and task examples passed")
