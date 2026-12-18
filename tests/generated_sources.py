# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the real Make rules with a tiny compiler and SDK in isolation."""
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
ENV = {k: v for k, v in os.environ.items() if k not in ("MAKEFLAGS", "MFLAGS", "MAKELEVEL")}


def runtime_inputs():
    # Keep the Make list complete when the native runtime gains another include.
    found = set()
    queue = [ROOT / "stdlib/lib.rs"]
    while queue:
        path = queue.pop()
        if path in found:
            continue
        found.add(path)
        for name in re.findall(r'include!\("([^"]+\.rs)"\)', path.read_text()):
            queue.append((path.parent / name).resolve())
    expected = {str(p.relative_to(ROOT)) for p in found if p.parent == ROOT / "bootstrap"}
    actual = subprocess.check_output(
        ["make", "-s", "-f", "Makefile", "-f", "-", "runtime-inputs"],
        cwd=ROOT, env=ENV, text=True, input="runtime-inputs:\n\t@echo $(RUNTIME_SOURCES)\n")
    assert set(actual.split()) == expected, (actual, expected)


def visual_interface(root):
    # The two outputs are hashed into sdk.version. A fresh temporary source
    # directory on each invocation must leave those hashes unchanged.
    build = root / "build"
    build.mkdir()
    (root / "tools").mkdir()
    shutil.copyfile(ROOT / "Makefile", root / "Makefile")
    (root / "tools/lantern_interface.py").write_text(
        """print('include!("lantern_api.rs"); pub const SOURCE: &str = file!();')\n""")
    (build / "lantern_api.rs").write_text("pub const API: &str = file!();\n")
    outputs = [build / f"librustv_visual_check.{ext}" for ext in ("rmeta", "rlib")]

    def compile_pair():
        subprocess.run(["make", "-s", "-o", "build/lantern_api.rs", "-o", "build/librustv_lantern.rlib",
                        "build/librustv_visual_check.rlib"], cwd=root, env=ENV, check=True, timeout=30)
        assert not list(build.glob(".rustv-interface.*"))
        return [path.read_bytes() for path in outputs]

    first = compile_pair()
    for path in outputs:
        path.unlink()
    assert compile_pair() == first
    assert all(b".rustv-interface." not in blob for blob in first)


def exercise(root):
    for folder in ("build", "core", "tools"):
        (root / folder).mkdir()
    shutil.copyfile(ROOT / "Makefile", root / "Makefile")
    source = root / "core/graph.rv"
    source.write_text("one")
    driver = root / "build/rustv0"
    driver.write_text("""#!/usr/bin/env python3
from pathlib import Path
import sys
source = Path(sys.argv[2])
assert sys.argv[1] == "emit-module" and sys.argv[3] == "-o"
with open("events", "a") as log:
    log.write("emit ")
value = source.read_text()
Path(sys.argv[4]).write_text(value)
if value == "fail":
    sys.exit(1)
if value == "edit":
    source.write_text("two")
""")
    driver.chmod(0o755)
    (root / "tools/build_std.py").write_text("""from pathlib import Path
import os
with open("events", "a") as log:
    log.write("build ")
for name in ("libcore.rlib", "sdk-deps.list"):
    dest = Path("build") / name
    dest.write_text(Path("build/graph.rs").read_text())
    os.utime(dest, (1, 1))  # Cargo can return an old library from its cache.
""")
    for name in ("sdl_slices.rs", "checksum.rs", "gitbox_training_text.rs"):
        (root / "build" / name).touch()
    runtime = root / "runtime.rs"
    runtime.touch()
    output = root / "build/graph.rs"
    compiled = root / "build/libcore.rlib"

    def make(expected, fail=False):
        log = root / "events"
        log.write_text("")
        command = ["make", "-s", "-j2", "build/libcore.rlib", "build/sdk-deps.list",
                   "RUST_HOST=test", "COMPILER_SOURCES=", "SDK_INPUTS=runtime.rs", "CORE_MODULES=build/graph.rs",
                   "SDK_ARTIFACTS=build/libcore.rlib build/sdk-deps.list", "GITBOX_STORAGE_RS="]
        for name in ("toolchain.id", "sdl_slices.rs", "checksum.rs", "gitbox_training_text.rs"):
            command.extend(["-o", "build/" + name])
        result = subprocess.run(command, cwd=root, env=ENV, text=True, capture_output=True, timeout=30)
        assert bool(result.returncode) == fail, result
        assert log.read_text().split() == expected.split(), (log.read_text(), expected, result)
        assert not list((root / "build").glob(".graph.rs.*"))

    make("emit build")
    before = output.stat()
    make("")
    driver.touch()
    make("emit")
    assert before.st_ino == output.stat().st_ino and before.st_mtime_ns == output.stat().st_mtime_ns
    make("")
    source.write_text("fail")
    make("emit", fail=True)
    make("emit", fail=True)
    assert output.read_text() == compiled.read_text() == "one"
    source.write_text("edit")
    make("emit build")
    assert compiled.read_text() == "edit"
    make("emit build")
    assert compiled.read_text() == "two"
    make("")
    runtime.touch()
    make("build")
    compiled.unlink()
    make("build")
    output.unlink()
    make("emit build")
    make("")


runtime_inputs()
with tempfile.TemporaryDirectory(prefix="RustV visual interface ") as work:
    visual_interface(Path(work))
with tempfile.TemporaryDirectory(prefix="RustV generated sources ") as work:
    exercise(Path(work))
print("Generated sources retain timestamps and recover from failures, concurrent edits and missing outputs")
