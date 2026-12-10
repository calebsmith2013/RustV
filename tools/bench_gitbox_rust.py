"""Compare verified, edited Gitbox builds in isolated source and target directories."""

import argparse
import json
import os
from pathlib import Path
import random
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

PIN = "ff387de951073b07bfa2bad1928157477d58687b"
ORIGINAL = "gitbox is GPL-3.0-only free software."


def timed(command, directory, env):
    start = time.perf_counter_ns()
    subprocess.run(command, cwd=directory, env=env, check=True)
    return (time.perf_counter_ns() - start) / 1e9


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sdk", type=Path)
    parser.add_argument("upstream_checkout", type=Path)
    parser.add_argument(
        "--work-dir", type=Path, help="parent for disposable build directories"
    )
    parser.add_argument("--samples", type=int, default=7)
    profiles = ("rustv", "rustv_incremental", "cargo_dev", "cargo_dev_debug0")
    parser.add_argument("--profiles", choices=profiles, nargs="+", default=profiles,
                        help="build profiles to measure (default: all four)")
    parser.add_argument("--revision", default=PIN, help="full upstream Git revision for the comparison")
    args = parser.parse_args()
    if len(args.revision) != 40 or any(c not in "0123456789abcdef" for c in args.revision):
        parser.error("--revision requires a full lowercase hexadecimal Git commit")
    if args.samples < 1:
        parser.error("--samples must be positive")
    sdk = args.sdk.resolve()
    rustc = subprocess.check_output(["rustc", "-V"], text=True).strip()
    if rustc != (sdk / "sdk.version").read_text().splitlines()[0]:
        parser.error("use the same rustc version as the installed SDK")
    with tempfile.TemporaryDirectory(dir=args.work_dir) as directory:
        work = Path(directory).resolve()
        rs = work / "upstream"
        subprocess.run(
            [
                "git",
                "clone",
                "-q",
                "--no-checkout",
                "--no-hardlinks",
                args.upstream_checkout.resolve(),
                rs,
            ],
            check=True,
        )
        subprocess.run(["git", "-C", rs, "checkout", "-q", "--detach", args.revision], check=True)
        rv = work / "port"
        shutil.copytree(sdk / "ports/gitbox", rv)
        rv_files = sorted(rv.glob("*.rv"))
        names = list(dict.fromkeys(args.profiles))
        edits = {name: [] for name in names}
        first, unchanged = {}, {}
        rust_source, rustv_source = rs / "src/app.rs", rv / "main.rv"
        sources = {p: p.read_text() for p in (rust_source, rustv_source)}
        assert all(value.count(ORIGINAL) == 1 for value in sources.values())
        for iteration in range(args.samples + 1):
            order = list(names)
            if iteration:
                random.Random(iteration).shuffle(order)
            for name in order:
                target = work / name
                target.mkdir(exist_ok=True)
                marker = f"Benchmark {name} edit {iteration}"
                if name.startswith("cargo"):
                    source = rust_source
                    cwd = rs
                    binary = target / "debug/gitbox"
                    env = dict(os.environ)
                    for key in (
                        "CARGO_INCREMENTAL",
                        "RUSTFLAGS",
                        "CARGO_ENCODED_RUSTFLAGS",
                        "RUSTC_WRAPPER",
                        "RUSTC_WORKSPACE_WRAPPER",
                        "RUSTC",
                    ):
                        env.pop(key, None)
                    for key in list(env):
                        if key.startswith("CARGO_PROFILE_DEV_"):
                            del env[key]
                    if name.endswith("debug0"):
                        env["CARGO_PROFILE_DEV_DEBUG"] = "0"
                    command = [
                        "cargo",
                        "build",
                        "-q",
                        "--bin",
                        "gitbox",
                        "--locked",
                        "--offline",
                        "--target-dir",
                        target,
                    ]
                else:
                    source, cwd = rustv_source, rv
                    binary = target / "gitbox"
                    env = {"HOME": str(work), "PATH": ""}
                    if name.endswith("incremental"):
                        env["RUSTV_INCREMENTAL_DIR"] = str(target / "incremental")
                    command = [sdk / "rustv1", "build", *rv_files, "-o", binary]
                source.write_text(sources[source].replace(ORIGINAL, marker))
                elapsed = timed(command, cwd, env)
                result = subprocess.check_output(
                    [binary, "donate"], cwd=cwd, env=env, text=True
                )
                assert result.splitlines()[0] == marker
                if iteration == 0:
                    first[name] = elapsed
                    print(
                        f"{name} first build {elapsed:.3f}s",
                        file=sys.stderr,
                        flush=True,
                    )
                else:
                    edits[name].append(elapsed)
                if iteration == args.samples:
                    unchanged[name] = [timed(command, cwd, env) for _ in range(args.samples)]
        tiny = {"rustv": [], "rustc": []}
        for iteration in range(args.samples + 1):
            order = list(tiny)
            random.Random(iteration).shuffle(order)
            for name in order:
                marker = f"Hello {iteration}"
                binary = work / f"hello-{name}"
                if name == "rustv":
                    source = work / "hello.rv"
                    source.write_text('fn main() { print("' + marker + '"); }\n')
                    command = [sdk / "rustv1", "build", source, "-o", binary]
                else:
                    source = work / "hello.rs"
                    source.write_text('fn main() { println!("' + marker + '"); }\n')
                    command = ["rustc", "--edition=2021", source, "-o", binary]
                elapsed = timed(command, work, os.environ)
                assert subprocess.check_output([binary], text=True).strip() == marker
                if iteration:
                    tiny[name].append(elapsed)
        print(
            json.dumps(
                {
                    "commit": args.revision,
                    "rustc": rustc,
                    "samples": args.samples,
                    "first_build_s": first,
                    "edited_build_s": edits,
                    "edited_median_s": {
                        n: statistics.median(v) for n, v in edits.items()
                    },
                    "unchanged_s": {n: v[0] for n, v in unchanged.items()},
                    "unchanged_build_s": unchanged,
                    "unchanged_median_s": {
                        n: statistics.median(v) for n, v in unchanged.items()
                    },
                    "hello_edits_s": tiny,
                    "hello_median_s": {
                        n: statistics.median(v) for n, v in tiny.items()
                    },
                },
                indent=2,
            )
        )


if __name__ == "__main__":
    main()
