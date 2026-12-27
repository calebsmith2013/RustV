# SPDX-License-Identifier: GPL-3.0-only
"""Test the Windows Shell ABI in a scratch folder without a Cargo dependency."""
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
BUILD = ROOT / "build"


def main():
    if os.name != "nt":
        return
    BUILD.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="shell-", dir=BUILD) as tmp:
        work = Path(tmp)

        (work / "check.rs").write_text("#[path = r\"" + str(ROOT / "stdlib/modules/platform/service_shell.rs") +
                                       "\"]\nmod shell;\n", encoding="utf-8")
        subprocess.run(["rustc", "--edition=2021", "--test", "check.rs", "-o", "check.exe"],
                       cwd=work, check=True, timeout=120)
        subprocess.run([work / "check.exe"], cwd=work, check=True, timeout=30)


if __name__ == "__main__":
    main()
