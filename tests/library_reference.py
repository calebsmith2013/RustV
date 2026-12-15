# SPDX-License-Identifier: GPL-3.0-only
"""Run selected native reference examples verbatim and compare their outputs."""
from pathlib import Path
import re
import subprocess

ROOT = Path(__file__).resolve().parents[1]


def run_reference(driver, work, module, examples, *, args=()):
    guide = (ROOT / f"docs/api/{module}.md").read_text(encoding="utf-8")
    sections = re.split(r"^## (.+)$", guide, flags=re.MULTILINE)
    topics = dict(zip(sections[1::2], sections[2::2], strict=True))
    for title, expected in examples.items():
        programs = re.findall(r"^```rustv(?: playground)?\n(.*?)^```$", topics[title], re.MULTILINE | re.DOTALL)
        assert len(programs) == 1, (module, title)
        outputs = re.findall(r"^```text\n(.*?)^```$", topics[title], re.MULTILINE | re.DOTALL)
        if outputs:
            assert outputs == [expected], (module, title, outputs)
        path = work / "reference.rv"
        path.write_text(programs[0], encoding="utf-8")
        command = [driver, "run", path]
        if args:
            command.extend(["--", *args])
        result = subprocess.run(command, text=True, encoding="utf-8", cwd=work,
                                timeout=120, capture_output=True)
        assert result.returncode == 0 and result.stdout == expected, (module, title, result)
