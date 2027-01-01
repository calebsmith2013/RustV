# SPDX-License-Identifier: GPL-3.0-only
"""Check native sessions, saved RustV assertions and the installed SDK."""
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

from module_examples import STAGES

STATION = '''module station;
use std json;
use std fs;

pub json struct Reading(text station, int humidity);
pub fn sample() -> result<Reading> {
    print("sampling once");
    if !fs.create_text(path("observed"), "one")? { return err("sampling repeated"); }
    ok(Reading("Lake", 73))
}
pub fn valid(Reading reading) -> bool { reading.humidity <= 100 }
pub fn unavailable() -> result<int> { err("station offline") }
fn private_read() -> int { 22 }
'''

SESSION = r'''
:sig station.valid
:sig station.private_read
:sig text.lower
:use fs
:use json
:use text
:use text
:use missing_module
station.sample()?
:type station.sample()?
:run let first = station.sample()?;
:type first.humidity
:run let name = text.lower(first.station)
:run let name = name + "!"
:run let first = station.valid(42)
:run station.unavailable()?
:run print(name)
:run f"@{name}"
:run let if = 0
:run some(none::<int>())
:run fs.display(path("observed"))
:run json.encode_record(91)?
:bindings
:run station.valid(first)
:save accepted
:save accepted
:save ../escape
:reset
:bindings
:type first
:save discarded
:quit
:run print("unreachable")
'''


def exercise(driver, root):
    lib = root / "weather library"
    src = lib / "src"
    src.mkdir(parents=True)
    (lib / "RustV.toml").write_text('[package]\nname = "weather"\n', encoding="utf-8")
    station = src / "lib.rv"
    station.write_text(STATION, encoding="utf-8")

    def run(*args, commands="", succeeds=True):
        proc = subprocess.run([driver, *args], input=commands, cwd=root, capture_output=True,
                              encoding="utf-8", timeout=300,
                              env=dict(os.environ, TMPDIR=str(root), TEMP=str(root), TMP=str(root),
                                       CARGO_NET_OFFLINE="true"))
        assert (proc.returncode == 0) == succeeds, (args, proc)
        return proc.stdout if succeeds else proc.stderr

    usage = "rustv console [--locked] [LIBRARY]"
    for args in (("--locked",), ("--locked", lib, "--locked"), ("-",), ("--unknown", lib), (lib, lib)):
        assert usage in run("console", *args, succeeds=False)
    assert ":help" in run("console", "--bad", "--help")
    assert usage in run("console", lib, "-h")
    assert "missing" in run("console", "--locked", lib, succeeds=False)
    run("lock", lib)
    output = run("console", "--locked", lib, commands=SESSION)
    for part in ("Loaded weather (station)", "pub fn valid(Reading reading) -> bool",
                 "no public signature for station.private_read", "text.lower(text value) -> text",
                 "unknown standard module missing_module", "use :run", "\nstation.Reading\n",
                 "first: station.Reading", "\nint\n", 'name: text = "lake!"',
                 'text = "@lake!"', "use let NAME", "can lose a nested value",
                 "error[E0308]", "station offline", "\nlake!\n", 'text = "observed"',
                 'text = "91"', "bool = true", "file already exists", "use :save NAME",
                 "Session reset\nNo bindings", "unknown value first", "before saving"):
        assert part in output, (driver, part, output)
    assert output.count("sampling once") == 1 and "sampling repeated" not in output, output
    assert "unreachable" not in output
    assert (root / "observed").read_text() == "one"
    assert not (root / "escape_test.rv").exists()
    assert {f.name for f in src.iterdir()} == {"lib.rv", "accepted_test.rv"}
    saved = (src / "accepted_test.rv").read_text(encoding="utf-8")
    assert "station.valid(first)" in saved and ".equal(" in saved and "Lake" in saved, saved
    for unrelated in ("station.sample", "lake!", "observed", "value.json", str(root)):
        assert unrelated not in saved, saved
    assert "1 passed" in run("test", lib)
    assert not list(root.glob(".rustv-*"))
    # A saved test must catch a regression, even outside the original session.
    station.write_text(STATION.replace("<= 100", "<= 10"), encoding="utf-8")
    run("test", lib, succeeds=False)
    station.write_text(STATION, encoding="utf-8")
    changed = run("console", lib, commands='''
:use fs
:run fs.replace_text(path("weather library/src/lib.rv"), "module station;")?
:type station.sample()?
:quit
''')
    assert "out of date" in changed, changed
    assert not list(root.glob(".rustv-*"))
    print(driver.name, "inferred types, one-time effects, error recovery, saved tests and locks passed")


for stage in STAGES:
    with TemporaryDirectory(prefix="RustV console ") as temp:
        exercise(stage, Path(temp).resolve())
with TemporaryDirectory(prefix="RustV scratch ") as temp:
    work = Path(temp)
    output = subprocess.run([STAGES[-1], "console"], cwd=work, check=True, capture_output=True,
                            input=':use text\n:run let word = "Straße"\n:run text.lower(word)\n:save sample\n',
                            encoding="utf-8", timeout=180).stdout
    assert 'text = "straße"' in output, output
    subprocess.run([STAGES[-1], "test", "sample_test.rv"], cwd=work, check=True, timeout=120)
print("Standalone console passed")
