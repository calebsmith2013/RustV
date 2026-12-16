# SPDX-License-Identifier: GPL-3.0-only
"""Lexical cleanup on every normal exit, including native suspension."""
from pathlib import Path
import subprocess
import tempfile

from module_examples import ROOT, STAGES, program, run

EXPECTED = """return
flush
close
fail
close
option
option
try
iteration 0
middle
iteration 1
iteration 2
value
loop
f 0
f 7
unit
done
new
inside
original
"""
SUSPEND = """fn signal(text message) { sleep(3); print(message); }
fn test() -> result<unit> {
    let message = "joined";
    defer signal("last");
    defer {
        spawn signal(message);
        return;
    }
    print("first");
    let value: int = err::<int>("exit")?;
    ok(())
}
fn main() -> result<unit> {
    if test() != err("exit") { return err("propagation"); }
    print("done");
    ok(())
}
"""
ERRORS = [
    ('fn a() { defer; }', 'defer needs an expression'),
    ('fn a() { defer 3; }', 'found `int`'),
    ('fn a() { defer { 1 } }', 'found `int`'),
    ('fn a() { defer { return "later"; } }', 'found `text`'),
    ('fn a() { let mut n = 3; defer { n += 1; } }', 'immutable binding n'),
    ('fn a() { while true { defer { break; } } }', 'break outside'),
    ('fn a() { loop { defer { continue; } break; } }', 'continue outside'),
    ('fn a() { defer { let x = none::<int>()?; } }', 'option return type'),
    ('fn a() { defer print("a") }', 'expected ;'),
    ('fn a() { defer print(x); let x = "hi"; }', 'unknown value x'),
    ('fn a() { defer { print("a"); } "a" }', 'found `text`'),
    ('fn a() -> int { defer print("a"); }', 'without a value'),
    ('fn a() { let defer = 1; }', 'reserved'),
    ('fn a(fn(int) -> unit f) { defer f(1); }', 'borrowed callback f'),
    ('fn a() { defer unknown(); }', 'unknown function unknown'),
    ('fn defer() {}', 'reserved'),
    ('fn test(int defer) {}', 'reserved'),
]

with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    program(work, ROOT / "tests/defer.rv", EXPECTED)
    source = work / "check.rv"
    for stage in STAGES:
        source.write_text(SUSPEND, encoding="utf-8")
        assert run(work, source, stage) == "first\njoined\nlast\ndone\n"
        for code, message in ERRORS:
            source.write_text(code, encoding="utf-8")
            result = subprocess.run([stage, "check", "--fast", "--lib", source],
                                    text=True, capture_output=True, timeout=20)
            assert result.returncode and message in result.stderr, (stage, code, result.stderr)
print("defer order, exits, snapshots, suspension and diagnostics ok")
