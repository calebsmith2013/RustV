# SPDX-License-Identifier: GPL-3.0-only
"""Link commands with only the standalone kit's four local libraries."""
from pathlib import Path
import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import stdlib_progress

COMMAND = """fn main() -> result<int> {
    if math.count_ones(7) != 3 { return err("count"); }
    if random.int_at(42,0) != 0xbdd732262feb6e95 { return err("indexed draw"); }
    let upper = text.trim(" RUSTV ");
    if upper != "RUSTV" { return err("text"); }
    write_bytes("saved.bin", b"abc");
    print(upper);
    ok(7)
}
"""


def check(kit, work):
    # Copy the four libraries by name. Adding another search path to the
    # normal SDK must never hide a transitive dependency in this test.
    sdk = work / "kit"
    (sdk / "stdlib-deps").mkdir(parents=True)
    files = ("rustv", "sdk.version", "standalone.modules", "librustv_std.rlib",
             "librustv_modules.rlib", "stdlib-deps/librustv_temp.rlib",
             "stdlib-deps/librustv_sys.rlib")
    for name in files:
        try:
            os.link(kit / name, sdk / name)
        except OSError:
            shutil.copy2(kit / name, sdk / name)

    def run(*command, status=0, env=None):
        result = subprocess.run(command, capture_output=True, text=True, cwd=work, timeout=180, env=env)
        assert result.returncode == status, (command, result.returncode, result.stdout, result.stderr)
        return result

    modules = (sdk / "standalone.modules").read_text(encoding="utf-8").splitlines()
    assert modules and modules == sorted(set(modules))
    # An unused import alone cannot detect a missing function. Resolve
    # every public export, including the compiler's two site-aware calls.
    catalog = stdlib_progress.functions()
    exports = []
    for module in modules:
        for group in catalog[module].values():
            for name in group:
                function = name.split(".")[1]
                prefix = "" if name in ("error.here", "error.trace") else "rv_"
                exports.append(f"use rustv_modules::{module}::{prefix}{function} as _;\n")
    references = work / "public.rs"
    references.write_text("".join(exports), encoding="utf-8")
    run("rustc", "--edition=2021", "--emit=metadata", "--crate-type=lib", "-Aunused_imports",
        "--extern", f"rustv_modules={sdk / 'librustv_modules.rlib'}",
        "-L", f"dependency={sdk}", "-L", f"dependency={sdk / 'stdlib-deps'}", references)

    compiler = sdk / "rustv"
    source = work / "main.rv"
    app = work / "command"
    source.write_text("".join(f"use std {m};\n" for m in modules) + COMMAND, encoding="utf-8")
    run(compiler, "build", source, "-o", app)
    assert run(app, status=7).stdout == "RUSTV\n"
    assert (work / "saved.bin").read_bytes() == b"abc"

    callbacks = ROOT / "tests/programs/concurrency/callback_tasks.rv"
    shutil.copyfile(callbacks, source)
    run(compiler, "build", source, "-o", app)
    assert run(app).stdout.splitlines() == [f"joined {n}" for n in (3, 0, 1, 2)] + ["done"]

    # Check the adapters through a relocated four-library kit. The command
    # has no access to the full SDK or its transport dependencies.
    assert {"db", "env", "parallel", "syntax", "unicode", "url"} <= set(modules)
    shutil.copyfile(ROOT / "tests/programs/runtime/command_data.rv", source)
    run(compiler, "build", source, "-o", app)
    assert run(app).stdout == "Café / greet\n"

    for name, expected in (("command_pool", "file 2. 1"), ("task_jobs", "tasks"), ("task_scope", "scoped"),
                           ("task_pools", "pool scopes"), ("task_stats", "ok"),
                           ("parallel", "parallel iterators"), ("local_services", "utilities"),
                           ("standalone_syntax", "syntax")):
        shutil.copyfile(callbacks.with_name(name + ".rv"), source)
        run(compiler, "build", source, "-o", app)
        assert run(app).stdout.strip() == expected, name

    source.write_text("""use std log;
fn worker() {
    log.info("start");
    sleep(2);
    log.warn("end");
}
fn main() {
    log.error("root");
    spawn worker();
    spawn worker();
}
""", encoding="utf-8")
    run(compiler, "build", source, "-o", app)
    result = run(app)
    assert not result.stdout, result
    root, *lines = result.stderr.splitlines()
    assert root == "ERROR [task=main] root", result
    jobs = {}
    for line in lines:
        match = re.fullmatch(r"(INFO|WARN) \[task=([0-9]+)\] (start|end)", line)
        assert match, line
        level, label, message = match.groups()
        jobs.setdefault(label, []).append((level, message))
    assert len(jobs) == 2, jobs
    assert all(events == [("INFO", "start"), ("WARN", "end")] for events in jobs.values()), jobs

    shutil.copyfile(ROOT / "tests/programs/runtime/command_tools.rv", source)
    run(compiler, "build", source, "-o", app)
    archive = work / "sample.tar.zst"
    assert run(app, archive).stdout.strip() == "commands"
    assert archive.read_bytes().startswith(bytes.fromhex("28b52ffd"))

    shutil.copyfile(ROOT / "tests/programs/storage/standalone_files.rv", source)
    run(compiler, "build", source, "-o", app)
    saves = work / "saves"
    saves.mkdir(mode=0o700)
    env = dict(os.environ, RUSTV_STORAGE_DIR=str(saves))
    for flag in ("RUSTV_LANTERN_PREVIEW_FILE", "RUSTV_LANTERN_RECORD", "RUSTV_LANTERN_REPLAY"):
        env.pop(flag, None)
    assert run(app, env=env).stdout.strip() == "files"

    for module in ("test", "net", "encoding", "hash", "mysql", "postgres", "http"):
        for body in ("", "spawn sleep(1);"):
            source.write_text(f"use std {module}; fn main() {{ {body} }}", encoding="utf-8")
            issue = run(compiler, "check", source, status=1)
            assert "full RustV SDK" in issue.stderr, (module, body, issue.stderr)
    print(f"{len(modules)} imports, {len(exports)} exports, four libraries, child tasks and hosted exclusions passed")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="Standalone SDK ", dir=ROOT / "build") as folder:
        check(Path(sys.argv[1]).resolve(), Path(folder))
