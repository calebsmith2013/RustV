# SPDX-License-Identifier: GPL-3.0-only
"""Audit each locked SDK graph against the same advisory database snapshot."""
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
LOCKFILES = ("stdlib/Cargo.lock", "tools/rust-import/Cargo.lock",
             "playground/Cargo.lock", "web/Cargo.lock", "web/console/Cargo.lock", "ports/gitbox/compat/Cargo.lock",
             "stdlib/vendor/graphics.lock")


def main():
    failures = []
    for i, path in enumerate(LOCKFILES):
        args = ["cargo", "audit", "--file", path]
        if i:
            args.append("--no-fetch")
        if subprocess.run(args, cwd=ROOT).returncode:
            failures.append(path)
    if failures:
        raise SystemExit("Audit failed for " + ", ".join(failures))


if __name__ == "__main__":
    main()
