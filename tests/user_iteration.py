# SPDX-License-Identifier: GPL-3.0-only
"""User-defined iteration, type inference, method visibility and early exits."""
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, program, run


with TemporaryDirectory(prefix="RustV iteration ") as folder:
    work = Path(folder)
    program(work, ROOT / "tests/user_iteration.rv", "once\niteration ok\n")
    package = work / "package"
    package.mkdir()
    src = package / "main.rv"
    module = package / "span.rv"
    library = """module spans;
use std iter as streams;
pub struct Count(int n);
impl Count { pub fn iter(self) -> streams.Iter<int> { streams.range(0, self.n) } }
"""
    for stage in STAGES:
        src.write_text("""use local spans;
fn main() { for index, value in spans.Count(2) { print(f"{index} {value}"); } }
""")
        module.write_text(library)
        assert run(work, package, stage) == "0 0\n1 1\n"
        module.write_text(library.replace("pub fn iter", "fn iter"))
        err = subprocess.run([stage, "check", "--fast", package], capture_output=True, text=True)
        assert err.returncode and "private" in err.stderr, err
        for declaration, expression, message in [
            ("fn iter(self) -> int { 2 }", "for x in V() {}", "must return a collection or iterator"),
            ("fn iter() -> list<int> { [1] }", "for x in V() {}", "associated function"),
            ("fn iter(self, int n) -> list<int> { [n] }", "for x in V() {}", "without extra parameters"),
            ("fn iter<T>(self) -> list<int> { [1] }", "for x in V() {}", "without extra parameters"),
            ("fn iter(self) -> V { self }", "for x in V() {}", "must return a collection or iterator"),
            ("fn iter(self) -> list<bool> { [true] }", "for x in V() { let bad: int = x; }", "expected `int`, found `bool`"),
            ("fn iter(self) -> list<int> { [1] }", "let bad: list<text> = [for x in V() { x }];", "expected `text`, found `int`"),
            ("fn iter(self) -> map<text, int> { map<text, int>() }", "for x in V() {}", "both a key and a value"),
        ]:
            bad = work / "invalid.rv"
            bad.write_text("struct V(); impl V { " + declaration + " }\nfn main() { " + expression + " }")
            for mode in ("check", "emit-module", "emit-sync"):
                cmd = [stage, mode, bad]
                if mode != "check":
                    cmd.extend(["-o", work / "invalid.rs"])
                result = subprocess.run(cmd, env=dict(os.environ, PATH=""), text=True,
                                        capture_output=True, timeout=20)
                assert result.returncode and message in result.stderr, (declaration, result)
print("User iterables passed generic, inherited, cross-module, early exit and rejection cases")
