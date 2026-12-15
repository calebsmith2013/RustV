# SPDX-License-Identifier: GPL-3.0-only
"""A standalone driver must not use a native SDK or create scratch files."""
from pathlib import Path
import os
import shutil
import subprocess
from tempfile import TemporaryDirectory

from module_examples import STAGES


def check(driver, *args, error=None):
    run = subprocess.run([driver, "check", "--fast", *args], cwd=project, env=env,
                         text=True, capture_output=True, timeout=15)
    if error is None:
        assert run.returncode == 0 and not run.stderr and not run.stdout, (args, run)
    else:
        assert run.returncode == 1 and error in run.stderr, (args, error, run)
    return run.stderr


with TemporaryDirectory(prefix="RustV standalone ") as folder:
    root = Path(folder)
    project = root / "app"
    project.mkdir()
    main = project / "main.rv"
    lib = project / "lib.rv"
    lib.write_text("""use std iter;
trait Count { fn count(self) -> int; }
struct Boxed(int n);
impl Count for Boxed { fn count(self) -> int { self.n } }
fn value<T: Count>(T item) -> int { item.count() }
fn sum(int n) -> int { iter.fold(iter.range(0, n), 0, |a, b| a + b) }
""")
    source = "fn main() { print(int_text(sum(value(Boxed(20))))); }"
    empty = str(root / "missing")
    env = dict(os.environ, PATH="", RUSTV_RAW_ERRORS="1", TMPDIR=empty, TMP=empty, TEMP=empty)
    for i, stage in enumerate(STAGES):
        driver = root / f"driver{i}{stage.suffix}"
        shutil.copy2(stage, driver)
        main.write_text(source)
        check(driver)
        check(driver, "--lib", lib)
        check(driver, main, lib)
        check(driver, lib, error="expected fn main")
        check(driver, "--fast", error="usage:")
        check(driver, "--lib", "--lib", error="usage:")
        for bad, error in [
            ('let a: text = sum(4);', "expected `text`, found `int`"),
            ('value("oops");', "text: Count"),
            ('let s: Txet = "s";', "unknown type Txet"),
            ('let v = Boxed(3).bad;', "unknown field bad"),
            ('let v = valu(Boxed(22));', "did you mean `value`?"),
            ('print("one", "two");', "print expects 1 argument"),
            ('let bad = 1 + ;', "expected"),
        ]:
            main.write_text("fn main() { " + bad + " }")
            check(driver, error=error)
        main.write_text("fn main() {\n    valu(Boxed(22));\n}")
        check(driver, error="main.rv:2:5: unknown function valu")
        for kind in ("rust", "sdk"):
            main.write_text("use " + kind + " dependency; fn main() {}")
            check(driver, error="requires a full check")
        assert set(project.iterdir()) == {lib, main}
        assert not Path(empty).exists()
        main.write_text(source)
        foreign = root / "extra.rs"
        foreign.write_text('fn main() {}')
        check(driver, foreign, error="requires RustV sources")
        assert "--fast" in subprocess.check_output([driver, "--help"], text=True, env=env)
    print("Standalone project, library and error checks passed without a backend, SDK or writable temp path")
