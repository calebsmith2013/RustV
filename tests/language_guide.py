# SPDX-License-Identifier: GPL-3.0-only
"""Check complete programs and their printed output directly from the language guide."""
from pathlib import Path
import re
import shlex
import shutil
import subprocess
from tempfile import TemporaryDirectory

from module_examples import ROOT, STAGES, run

guide = (ROOT / "docs/language.md").read_text(encoding="utf-8")
examples = re.compile(r"^```rustv\b([^\n]*)\n(.*?)^```\n(?:\n```text\n(.*?)^```$)?", re.M | re.S)
checked = executed = 0
with TemporaryDirectory(prefix="RustV language guide ") as tmp:
    work = Path(tmp)
    for match in examples.finditer(guide):
        options, code, expected = match.groups()
        if not re.search(r"^fn main\(", code, re.M):
            continue
        line = guide.count("\n", 0, match.start()) + 1
        folder = work / f"line-{line}"
        folder.mkdir()
        source = folder / "main.rv"
        source.write_text(code, encoding="utf-8")
        inputs = [source]
        if "use local deliveries" in code:
            # The previous code block supplies the private helper and public API.
            day = folder / "day.rv"
            day.write_text(guide[:match.start()].rsplit("```rustv\n", 1)[1].split("```", 1)[0],
                           encoding="utf-8")
            inputs.append(day)
        if "assets=ferry" in options.split():
            (folder / "ferry").mkdir()
            shutil.copyfile(ROOT / "docs/tutorials/ferry/greeting.txt", folder / "ferry/greeting.txt")

        translations = set()
        for driver in STAGES:
            subprocess.run([driver, "check", "--fast", *inputs], check=True, timeout=45)
            generated = folder / f"{driver.stem}.rs"
            subprocess.run([driver, "emit-module", *inputs, "-o", generated], check=True, timeout=45)
            translations.add(generated.read_bytes())
        assert len(translations) == 1, f"different translations at docs/language.md:{line}"
        checked += 1
        if expected is not None:
            args = shlex.split(options.partition(" args=")[2])
            actual = run(work, folder, args=args)
            assert actual == expected, (f"docs/language.md:{line}", actual, expected)
            executed += 1

assert checked >= 51 and executed >= 39, (checked, executed)
print(f"Checked {checked} language guide programs with {', '.join(s.name for s in STAGES)}, "
      f"{executed} outputs matched")
