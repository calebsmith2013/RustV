# SPDX-License-Identifier: GPL-3.0-only
"""Check scheduling, failures and per-command deadlines without starting compilers."""
from concurrent.futures import Future
from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
import subprocess
import sys
from unittest.mock import patch

import compiler_fuzz as fuzz


class Task(Future):
    def result(self):
        assert self.done(), "waited for an unfinished task before submitting its partner"
        return super().result()


class Pool:
    def __init__(self):
        self.tasks = []

    def submit(self, run, seed):
        task = Task()
        self.tasks.append(task)
        run(seed, task)
        return task


def ordered():
    for jobs in (1, 2, 5):
        for size in (0, 1, 2 * jobs - 1, 2 * jobs, 2 * jobs + 1, 29):
            pool = Pool()
            first = 401
            seeds = range(first, first + size)

            def finish(seed, task):
                # Complete the first pair in reverse order.
                if seed == first and size > 1:
                    return
                task.set_result(seed * 2)
                if seed == first + 1:
                    pool.tasks[0].set_result(first * 2)

            results = fuzz.case_results(pool, seeds, finish, jobs)
            for i, seed in enumerate(seeds):
                assert next(results) == (seed, seed * 2)
                assert len(pool.tasks) == min(i + 2 * jobs, size)
            assert next(results, None) is None


def failure():
    pool = Pool()
    error = subprocess.TimeoutExpired("rustv", 10)

    def fail_first(seed, task):
        if seed == 0:
            task.set_exception(error)

    try:
        next(fuzz.case_results(pool, range(100000), fail_first, 3))
    except subprocess.TimeoutExpired as exc:
        assert exc is error
    else:
        raise AssertionError("a timed out input was counted as a result")
    assert len(pool.tasks) == 6 and all(task.cancelled() for task in pool.tasks[1:])


def deadlines():
    for bad in ("-1", "0", "3601", "1.5"):
        with patch.object(sys, "argv", ["fuzz", "--timeout", bad]), redirect_stderr(StringIO()):
            try:
                fuzz.main()
            except SystemExit as exc:
                assert exc.code == 2
            else:
                raise AssertionError(f"accepted timeout {bad}")

    def command(args, **options):
        observed.append(options["timeout"])
        if args[1].startswith("emit-"):
            assert args[-2] == "-o"
            args[-1].write_bytes(b"lowered")
        return subprocess.CompletedProcess(args, 0, b'{"ok":true,"diagnostics":[]}', b"")

    for limit in (None, 1, 47, 3600):
        for flag, generator in (("", "generate"), ("--fields", "generate_fields"),
                                ("--floats", "generate_float"), ("--records", "generate_record")):
            observed = []
            argv = ["fuzz", "--native", "--jobs", "1", "--cases", "1", "--seed", "0"]
            if flag:
                argv.append(flag)
            if limit:
                argv.extend(["--timeout", str(limit)])
            with patch.object(sys, "argv", argv), patch.object(fuzz, "DEFAULT_DRIVERS", [Path("driver")]), \
                    patch.object(fuzz, generator, return_value=("// seed 0\nfn sample() {}\n", None)), \
                    patch.object(subprocess, "run", side_effect=command), redirect_stdout(StringIO()):
                fuzz.main()
            assert observed == [limit or 10] * (2 if flag else 1) + [limit or 60], observed


if __name__ == "__main__":
    ordered()
    failure()
    deadlines()
    print("Compiler fuzzer case order, queue limits, cancellation and command timeouts passed")
