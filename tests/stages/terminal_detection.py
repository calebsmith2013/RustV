# SPDX-License-Identifier: GPL-3.0-only
"""Check color policy and independent terminal streams with a portable client."""
from contextlib import ExitStack
import os
from pathlib import Path
import subprocess
import tempfile

from module_examples import STAGES, SUFFIX

CLIENT = r'''
use std terminal;
use std cli;
use std text;

fn level(terminal.Colors colors) -> int {
    if colors.truecolor {
        if colors.palette && colors.basic { return 3; }
        return 9;
    }
    if colors.palette {
        if colors.basic { return 2; }
        return 9;
    }
    if colors.basic { return 1; }
    0
}

fn main() {
    if list_len(args()) > 0 {
        let heading = "Every section title should fit within the current terminal columns";
        let spec = cli.command("notes", "", heading, list<cli.Argument>());
        let app = if list_len(args()) > 1 { cli.fixed_width(spec, 0) } else { spec };
        if let err(issue) = cli.parse(app, [path("--help")]) {
            print(text.first_segment(issue.message, "\n"));
        }
        return;
    }
    let out = level(terminal.stdout_colors());
    let err = level(terminal.stderr_colors());
    if let some(size) = terminal.size() {
        print(f"{out} {err} {size.columns} {size.rows}");
    } else {
        print(f"{out} {err} -");
    }
}
'''


def settings():
    yield {}, 0
    yield {"TERM": "xterm-256color"}, 0
    yield {"NO_COLOR": "1", "TERM": "dumb", "FORCE_COLOR": "3"}, 3
    yield {"CLICOLOR_FORCE": "1", "FORCE_COLOR": "false"}, 0
    yield {"CLICOLOR_FORCE": ""}, 1
    yield {"CLICOLOR_FORCE": "0"}, 0
    for forced, expected in [("", 1), ("1", 1), ("true", 1), ("+2", 2), ("003", 3),
                             ("99", 3), ("-1", 1), ("0", 0), ("false", 0),
                             ("FALSE", 1), ("+", 1), (str(2**64), 1)]:
        yield {"FORCE_COLOR": forced}, expected
    attached = {"IGNORE_IS_TERMINAL": "1"}
    for term, expected in [("dumb", 0), ("xterm-direct", 3), ("truecolor", 3),
                           ("screen-256color", 2), ("xterm-256", 2), ("xterm", 1),
                           ("cygwin", 0 if os.name == "nt" else 1), ("", 1)]:
        yield {**attached, "TERM": term}, expected
    for key, value, expected in [
        ("NO_COLOR", "", 0), ("NO_COLOR", "0", 1), ("FORCE_COLOR", "0", 1),
        ("COLORTERM", "24bit", 3), ("COLORTERM", "truecolor", 3),
        ("TERM_PROGRAM", "iTerm.app", 3), ("TERM_PROGRAM", "Apple_Terminal", 2),
        ("IGNORE_IS_TERMINAL", "0", 0),
    ]:
        yield {**attached, "TERM": "xterm", key: value}, expected
    for key, value in [("COLORTERM", ""), ("CI", "1"), ("CI", "true"), ("CI", "woodpecker"),
                       ("NODE", "/app//heroku/node/bin/node"), ("CLICOLOR", "")]:
        yield {**attached, key: value}, 1
    # The presence of a service variable is enough even if CI is false
    # and the variable would be disabled as an ordinary color override.
    services = (
        "APPVEYOR", "BITBUCKET_DEPLOYMENT", "BITRISE_IO", "BUDDY_WORKSPACE_ID",
        "BUILDER_OUTPUT", "BUILDKITE", "CIRCLECI", "CIRRUS_CI", "CI_NAME",
        "CODEBUILD_SRC_DIR", "DRONE", "DSARI", "GERRIT_PROJECT", "GITHUB_ACTION",
        "GITLAB_CI", "GITLAB_DEPLOYMENT", "GO_PIPELINE_NAME", "HUDSON_URL",
        "JENKINS_URL", "MAGNUM", "NETLIFY", "NEVERCODE", "NOW_BUILDER",
        "NOW_GITHUB_DEPLOYMENT", "RENDER", "SAIL_CI", "SEMAPHORE", "SHIPPABLE",
        "STRIDER", "SYSTEM_TEAMFOUNDATIONCOLLECTIONURI", "TASKCLUSTER_ROOT_URL",
        "TDDIUM", "TRAVIS", "WERCKER", "bamboo.buildKey",
    )
    for service in services:
        yield {**attached, "CI": "false", service: ""}, 1
        yield {**attached, "CI": "false", service: "0"}, 1
        yield {**attached, service + "_OTHER": "true"}, int(os.name == "nt")
    yield {**attached, "CLICOLOR": "0", "CI": "false"}, int(os.name == "nt")
    for key, value in [("CI", "TRUE"), ("CI", "woodpecker "), ("CI", "01"),
                       ("NODE", "/app/heroku/node/bin/node"), ("NODE", "//heroku/node/bin/node ")]:
        yield {**attached, key: value}, int(os.name == "nt")
    yield {**attached, "NO_COLOR": "1", "GITHUB_ACTION": "1"}, 0
    yield {"CI": "true", "GITLAB_CI": "1"}, 0


def run(program, variables, ttys=None, args=()):
    # Keep runtime essentials and omit terminal and CI variables from the runner.
    env = {k: v for k, v in os.environ.items() if k.upper() in {"PATH", "SYSTEMROOT", "WINDIR"}}
    streams = dict(stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    readers = {}
    with ExitStack() as cleanup:
        if ttys:
            import fcntl
            import pty
            import struct
            import termios
            for name, (columns, rows) in ttys.items():
                master, slave = pty.openpty()
                cleanup.callback(os.close, master)
                cleanup.callback(os.close, slave)
                fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, columns, 0, 0))
                streams[name] = slave
                readers[name] = master
        result = subprocess.run([program, *args], env={**env, **variables}, **streams, timeout=20, check=True)
        data = result.stdout
        if data is None:
            import select
            assert select.select([readers["stdout"]], [], [], 2)[0]
            data = os.read(readers["stdout"], 256)
        return data.decode("ascii").strip()


def test(folder):
    source = folder / "detect.rv"
    program = folder / ("detect" + SUFFIX)
    source.write_text(CLIENT, encoding="utf-8")
    cases = list(settings())
    for driver in STAGES:
        subprocess.run([driver, "build", source, "-o", program], check=True, timeout=180)
        for values, expected in cases:
            output = run(program, values)
            assert output == f"{expected} {expected} -", (driver, values, output, expected)
        if os.name == "posix":
            env = {"TERM": "xterm-256color"}
            narrow = {"stderr": (30, 20)}
            title = "Every section title should fit within the current terminal columns"
            assert run(program, env, narrow, ["help"]) == "Every section title should fit"
            assert run(program, env, narrow, ["help", "unwrapped"]) == title
            for streams, expected in [
                ({"stdout": (81, 21)}, "2 0 81 21"),
                ({"stderr": (82, 22)}, "0 2 82 22"),
                ({"stdin": (83, 23)}, "0 0 83 23"),
                ({"stdout": (81, 21), "stderr": (82, 22), "stdin": (83, 23)}, "2 2 81 21"),
                ({"stdout": (0, 12), "stderr": (82, 22)}, "2 2 82 22"),
                ({"stderr": (12, 0), "stdin": (83, 23)}, "0 2 83 23"),
                ({"stdin": (0, 0)}, "0 0 -"),
            ]:
                output = run(program, env, streams)
                assert output == expected, (driver, streams, output, expected)
        print(driver.name, len(cases), "color policies and terminal streams passed")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as tmp:
        test(Path(tmp).resolve())
