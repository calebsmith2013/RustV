# SPDX-License-Identifier: GPL-3.0-only
"""Native entry paths, including work scheduled in another file or callback."""
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, SUFFIX

SIMPLE = """use std math;
fn main() -> result<int> {
    let say = print;
    let warn = stderr;
    if list_len(args()) > 0 { return err("stop"); }
    say("first");
    let pause = sleep;
    pause(2);
    warn("middle");
    write_bytes("check.bin", b"ready");
    say("last");
    ok(math.count_ones(7))
}
"""
CHILD = """fn child() { sleep(3); print("child"); }
fn launch() { spawn child(); }
"""
TABLE = (ROOT / "tests/programs/concurrency/task_stats.rv").read_text(encoding="utf-8")
PARENT = 'fn main() { launch(); print("joined"); }\n'


def probe(driver, root, *command):
    # Inspect both the complete translation and the exact argument boundaries.
    if os.name != "posix" or driver.parent != ROOT / "build" or (driver.parent / "backend").exists():
        return None
    shim = root / "rustc"
    shim.write_text('#!/bin/sh\nprintf "%s\\000" "$@" > "$RUSTV_PROBE_FLAGS"\n'
                    'cat > "$RUSTV_PROBE_INPUT"\n', encoding="utf-8")
    shim.chmod(0o755)
    target, flags = root / "application.rs", root / "backend.flags"
    for path in (target, flags):
        path.unlink(missing_ok=True)
    env = dict(os.environ, RUSTV_PROBE_INPUT=str(target), RUSTV_PROBE_FLAGS=str(flags),
               PATH=os.pathsep.join([str(root), os.environ["PATH"]]))
    env.pop("RUSTV_INCREMENTAL_DIR", None)
    subprocess.run([driver, *command], check=True, cwd=root, env=env, timeout=30)
    return target.read_text(encoding="utf-8"), os.fsdecode(flags.read_bytes()).rstrip("\0").split("\0")


def archives(driver, root):
    # Imported libraries follow the SDK order even when the file lists them in reverse.
    source = root / "libraries.rv"
    source.write_text("use std parquet; use std audio; use std math; fn main() {}\n", encoding="utf-8")
    result = probe(driver, root, "build", "-O", source, "-o", root / "optimized")
    if result is None:
        return
    _, flags = result
    expected = ["rustv_std", "rustv_modules", "rustv_audio", "rustv_parquet"]
    names = [flags[i + 1] for i, value in enumerate(flags) if value == "--extern"]
    assert names == [f"{name}={driver.parent / f'lib{name}.rlib'}" for name in expected], (driver, names)
    start = flags.index("-Copt-level=3")
    assert flags[start:start + 3] == ["-Copt-level=3", "-Coverflow-checks=yes", "-Cstrip=debuginfo"]
    assert not any(value.startswith("-Zthreads=") for value in flags)


def selection(driver, root, *sources, serial=False, parallel=False):
    result = probe(driver, root, "check", *sources)
    if result is None:
        return
    code, flags = result
    assert "-Copt-level=3" not in flags and "-Cstrip=debuginfo" not in flags
    expected = "use rustv_std::prelude::" + ("serial::" if serial else "parallel::" if parallel else "") + "*;"
    assert expected in code, (driver, sources, code[:200])


def frontend_workers(driver, root, *sources):
    """Count frontend workers separately for each application cache slot."""
    cache = root / (driver.name + "-cache")
    args = (*sources, "-o", root / "threads")
    usual = probe(driver, root, "build", *args)
    if usual is None:
        return

    def workers(flags):
        choices = [int(s.split("=")[1]) for s in flags if s.startswith("-Zthreads=")]
        assert len(choices) <= 1
        return choices[0] if choices else 1

    full = workers(usual[1])
    assert 1 <= full <= 8
    for extra in [(), ("-O",)]:
        for expected in [min(4, full), 1]:
            _, flags = probe(driver, root, "build", *extra, "--incremental-dir", cache, *args)
            assert workers(flags) == expected, flags
            assert "-Ccodegen-units=" + ("16" if extra else "128") in flags
            assert any(s.startswith("incremental=") for s in flags)
    assert not list(cache.rglob("rustv-module.rs"))


def run(app, *args):
    result = subprocess.run([app, *args], capture_output=True, cwd=app.parent, timeout=20)
    return result.returncode, result.stdout, result.stderr


with TemporaryDirectory(prefix="RustV entry ") as tmp:
    root = Path(tmp).resolve()
    main, other = root / "main.rv", root / "jobs.rv"
    app = root / ("app" + SUFFIX)
    for driver in STAGES:
        archives(driver, root)
        main.write_text(SIMPLE, encoding="utf-8")
        selection(driver, root, main, serial=True)
        subprocess.run([driver, "build", main, "-o", app], check=True, timeout=120)
        payload = root / "check.bin"
        assert run(app) == (3, b"first\nlast\n", b"middle\n")
        assert payload.read_bytes() == b"ready"
        payload.unlink()
        assert run(app, "fail") == (1, b"", b"Error: stop\n")
        assert not payload.exists()

        # An unused function in a separate source still counts. Reorder
        # the files so the main function cannot reset whole-program state.
        main.write_text('fn main() { print("only main"); }', encoding="utf-8")
        other.write_text(CHILD, encoding="utf-8")
        frontend_workers(driver, root, main, other)
        selection(driver, root, main, other, parallel=True)
        selection(driver, root, other, main, parallel=True)
        for module in ("db", "env", "syntax", "url", "unicode", "parallel", "encoding",
                       "archive", "cli", "compression", "csv", "docopt", "dotenv", "fs", "io",
                       "json", "process", "qr", "raster", "regex", "sdl", "storage", "streams",
                       "system", "terminal", "test", "toml", "wav"):
            main.write_text(f"use std {module}; fn main() {{}}", encoding="utf-8")
            workers = module in ("parallel", "io", "fs")
            selection(driver, root, main, serial=not workers, parallel=workers)
            selection(driver, root, main, other, parallel=True)

        services = ROOT / "tests/programs/concurrency/local_services.rv"
        selection(driver, root, services, serial=True)
        selection(driver, root, services, other, parallel=True)
        # The portable installer exercises the utilities too. Syntax is
        # available to the source-built and standalone SDKs.
        syntax = services.with_name("standalone_syntax.rv")
        selection(driver, root, syntax, serial=True)
        selection(driver, root, syntax, other, parallel=True)
        subprocess.run([driver, "build", services, "-o", app], check=True, timeout=120)
        assert run(app) == (0, b"utilities\n", b"")
        main.write_text('use std log; fn main() { log.debug("root"); }', encoding="utf-8")
        selection(driver, root, main, serial=True)
        selection(driver, root, main, other, parallel=True)
        subprocess.run([driver, "build", main, "-o", app], check=True, timeout=120)
        assert run(app) == (0, b"", b"DEBUG [task=main] root\n")
        main.write_text("use std parallel; fn main() {}", encoding="utf-8")
        selection(driver, root, main, parallel=True)
        selection(driver, root, ROOT / "tests/programs/runtime/command_data.rv", serial=True)
        selection(driver, root, ROOT / "tests/programs/runtime/command_tools.rv", serial=True)
        selection(driver, root, ROOT / "tests/programs/formats/parquet_browser.rv", serial=True)
        main.write_text("use std audio; fn main() {}", encoding="utf-8")
        selection(driver, root, main, serial=True)
        selection(driver, root, main, other, parallel=True)
        selection(driver, root, ROOT / "tests/programs/concurrency/command_pool.rv", parallel=True)
        selection(driver, root, ROOT / "tests/programs/storage/standalone_files.rv", parallel=True)
        main.write_text(PARENT, encoding="utf-8")
        other.write_text(CHILD, encoding="utf-8")
        selection(driver, root, other, main, parallel=True)
        subprocess.run([driver, "build", main, other, "-o", app], check=True, timeout=120)
        assert run(app) == (0, b"child\njoined\n", b"")
        selection(driver, root, ROOT / "tests/programs/concurrency/callback_tasks.rv", parallel=True)
        # The table implementation can start parallel jobs at 1,024 rows
        # even when the program has no explicit task import or spawn.
        main.write_text(TABLE, encoding="utf-8")
        selection(driver, root, main, parallel=True)
        selection(driver, root, main, other, parallel=True)
        subprocess.run([driver, "build", main, "-o", app], check=True, timeout=120)
        assert run(app) == (0, b"ok\n", b"")
        main.write_text("use std task; "+PARENT, encoding="utf-8")
        selection(driver, root, main, other, parallel=True)
        main.write_text("use std task; fn main() { let jobs: task.Group<int> = task.group(); }", encoding="utf-8")
        selection(driver, root, main, parallel=True)
        main.write_text("use std io; use std task; fn main() {}", encoding="utf-8")
        selection(driver, root, main, parallel=True)
        main.write_text("use std io; fn main() { io.stdin_terminal(); }", encoding="utf-8")
        selection(driver, root, main, parallel=True)
        # Worker scheduling is independent of standalone kit availability.
        for imports in ("use lantern as art;", "use sdk local_http;",
                        "use sdk local_http; use lantern as art;"):
            main.write_text(imports + " fn main() {}", encoding="utf-8")
            selection(driver, root, main, parallel=True)
            selection(driver, root, main, other, parallel=True)
        for module in ("net", "http", "hash", "desktop", "document"):
            main.write_text(f"use std {module}; fn main() {{}}", encoding="utf-8")
            selection(driver, root, main, parallel=True)
            selection(driver, root, other, main, parallel=True)
        main.write_text("use std io; use std net; fn main() {}", encoding="utf-8")
        selection(driver, root, main, parallel=True)
        main.write_text('fn main() { print("spawn is just text"); }', encoding="utf-8")
        selection(driver, root, main, serial=True)

print("Serial and parallel entry in both kits, console writes, timers, blocking I/O and exit status passed")
