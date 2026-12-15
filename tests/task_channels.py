"""Native channel semantics, including the text API from 0.0.2."""
from pathlib import Path
import os
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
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
        run(driver, ROOT / "tests/task_channels.rv", app, "channels\n")
        run(driver, ROOT / "tests/task_scope.rv", app, "scoped\n")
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

print("Typed and text queues, closed readers, cancellation, selection and three task examples passed")
