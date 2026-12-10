"""Time end-to-end Gitbox builds and real source edits with an installed SDK."""

import argparse
from pathlib import Path
import shutil
import statistics
import subprocess
import tempfile
import time

parser = argparse.ArgumentParser()
parser.add_argument("sdk", type=Path)
parser.add_argument("--samples", type=int, default=7)
args = parser.parse_args()
if args.samples < 1:
    parser.error("--samples must be positive")
sdk = args.sdk.resolve()


def milliseconds(samples):
    median = statistics.median(samples)
    return f"{median:.0f} ms median ({min(samples):.0f}–{max(samples):.0f} ms)"


with tempfile.TemporaryDirectory() as temp:
    work = Path(temp)
    src = work / "src"
    shutil.copytree(sdk / "ports/gitbox", src, ignore=shutil.ignore_patterns("storage"))
    output = work / "gitbox"
    env = {"PATH": "", "HOME": str(work)}
    main = src / "main.rv"
    original = main.read_text()
    command = [sdk / "rustv1", "build", *sorted(src.glob("*.rv")), "-o", output]
    for incremental in (False, True):
        if incremental:
            env["RUSTV_INCREMENTAL_DIR"] = str(work / "incremental")
        samples = []
        for i in range(args.samples + 1):
            marker = f"Build {incremental} {i}"
            main.write_text(
                original.replace("gitbox is GPL-3.0-only free software.", marker)
            )
            start = time.perf_counter()
            subprocess.run(command, check=True, env=env)
            samples.append(1000 * (time.perf_counter() - start))
            assert (
                subprocess.check_output(
                    [output, "donate"], env=env, text=True
                ).splitlines()[0]
                == marker
            )
        print(
            f"{'incremental' if incremental else 'full'} build, first {samples[0]:.0f} ms, subsequent edits {milliseconds(samples[1:])}",
            flush=True,
        )
    print(f"application {output.stat().st_size:,} bytes")
