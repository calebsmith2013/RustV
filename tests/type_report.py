# SPDX-License-Identifier: GPL-3.0-only
"""Cross-check CLI type reports, original source offsets and backend independence."""
import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory

ROOT = Path(__file__).resolve().parents[1]
SOURCE = ROOT / "tests/inferred_bindings.rv"
STAGES = [Path(p).resolve() for p in sys.argv[1:]] or [ROOT / f"build/rustv{i}" for i in range(3)]
EXPECTED = [
    ("saved", "T"), ("count", "int"), ("pair", "Pair<list<text>>"),
    ("row", "list<text>"), ("ready", "bool"), ("size", "int"), ("labels", "list<text>"),
    ("right", "list<text>"), ("left", "list<text>"), ("whole", "Pair<list<text>>"),
    ("label", "text"), ("index", "int"), ("word", "text"), ("numbers", "list<int>"),
    ("x", "int"), ("head", "int"), ("rest", "list<int>"), ("last_word", "text"),
    ("second", "text"), ("span", "ranges.Span"), ("later", "option<bool>"), ("maybe", "option<int>"),
]


def run(*args, error=None):
    env = dict(os.environ, PATH="", TMPDIR=str(work / "no-temp"))
    result = subprocess.run([driver, *args], cwd=work, env=env, timeout=45,
                            capture_output=True, encoding="utf-8")
    if error:
        assert result.returncode and not result.stdout and error in result.stderr, (args, result)
        return
    assert result.returncode == 0, (args, result)
    return result.stdout


def report(*args):
    rows = json.loads(run("types", "--json", *args))
    assert rows["format"] == "rustv-types-v1", rows
    plain = []
    bindings = []
    for row in rows["bindings"]:
        file = row["path"]
        source = (work / file).read_bytes()
        name, ty = row["name"], row["type"]
        assert source[row["start"]:row["end"]].decode() == name
        prefix = source[:row["start"]].decode()
        line, column = prefix.count("\n") + 1, len(prefix.rsplit("\n", 1)[-1]) + 1
        assert (line, column) == (row["line"], row["column"]), row
        plain.append(f"{file}:{line}:{column}: {name}: {ty}\n")
        bindings.append((name, ty))
    assert "".join(plain) == run("types", *args)
    return bindings


with TemporaryDirectory(prefix="RustV types 🌱 ") as tmp:
    work = Path(tmp)
    main = work / "main.rv"
    helper = work / "model.rv"
    for driver in STAGES:
        assert report(SOURCE) == EXPECTED
        main.write_bytes(SOURCE.read_text().replace("\n", "\r\n").encode())
        assert report(main) == EXPECTED
        main.write_text("fn sample() { let a = true; let b = 2; }\n")
        assert report(main) == [("a", "bool"), ("b", "int")]
        main.write_text("fn sample() { let inferred = none(); let typed: int = 42; }\n")
        run("types", "--json", main, error="cannot infer a complete type")
        (work / "RustV.toml").write_text('[package]\nname = "code"\n')
        main.write_text('use local model as m;\nfn main() { let thing = m.build(); let size = thing.size; }\n')
        helper.write_text('module model;\npub struct Item(int size);\n'
                          'pub fn build() -> Item { let item = Item(2); item }\n')
        run("lock")
        assert report("--locked") == [("thing", "model.Item"), ("size", "int"), ("item", "model.Item")]
        helper.write_text('module model;\npub fn build() -> int { true }\n')
        run("types", "--json", error="expected")
        run("types", "--unknown", error="usage")
        assert not (work / ".rustv").exists()
print("Inferred local types, patterns, late constraints, CLI offsets and cross-file checks passed")
