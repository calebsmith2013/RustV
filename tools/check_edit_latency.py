# SPDX-License-Identifier: GPL-3.0-only
"""Replay 468 editor edits per compiler and check every development sample."""
from argparse import ArgumentParser, Namespace
from pathlib import Path
from tempfile import TemporaryDirectory

from bench_edits import project, trial
from compare_frontend import editor


def compare(current, reference=None):
    pair = [reference, current] if reference else [current]
    reports = []
    for definitions, order in ((False, pair), (False, pair[::-1]),
                               (True, pair[::-1]), (True, pair)):
        for driver in order:
            with TemporaryDirectory(prefix="RustV editor timing ") as tmp:
                args = Namespace(rounds=39, frontend=False, definitions=definitions, functions=16,
                                 completions=False)
                entry = project(Path(tmp).resolve(), 12, args.functions)
                result = trial(driver.resolve(), entry, args)
                reports.append(dict(compiler=str(driver), files=12, functions=args.functions,
                                    frontend=False, definitions=definitions, milliseconds=result))
    return reports


def misses(reports, driver, limit):
    samples = [(kind, elapsed) for report in reports if report["compiler"] == str(driver)
               for kind, group in report["milliseconds"].items() if kind != "open" for elapsed in group]
    if len(samples) != 468:
        raise ValueError(f"expected 468 edits per compiler, got {len(samples)}")
    return [(kind, elapsed) for kind, elapsed in samples if elapsed > limit]


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("current", type=Path)
    parser.add_argument("--reference", type=Path)
    parser.add_argument("--limit", type=float, default=50, help="milliseconds per edit")
    args = parser.parse_args()
    if not 0 < args.limit < float("inf"):
        parser.error("supply a positive finite time in milliseconds")
    if args.current == args.reference:
        parser.error("use different driver paths")
    reports = compare(args.current, args.reference)
    print("\n".join(editor(reports)))
    failed = misses(reports, args.current, args.limit)
    print(f"{len(failed)} of 468 edits exceeded {args.limit:g} ms on {args.current}")
    for kind, elapsed in failed:
        print(f"  {kind} took {elapsed:.3f} ms")
    return bool(failed)


if __name__ == "__main__":
    raise SystemExit(main())
