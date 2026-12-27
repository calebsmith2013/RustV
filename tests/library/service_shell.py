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

        driver = BUILD / "kit" / "rustv1.exe"
        if not driver.is_file():
            driver = BUILD / "rustv1.exe"
        source = ROOT / "stdlib/modules/platform/service_shell.rv"
        with (work / "shell.rs").open("xb") as output:
            subprocess.run([driver, "project", "lower", source], stdout=output, check=True, timeout=120)
        (work / "check.rs").write_text("mod shell;\n", encoding="utf-8")
        subprocess.run(["rustc", "--edition=2021", "--test", "check.rs", "-o", "check.exe"],
                       cwd=work, check=True, timeout=120)
        subprocess.run([work / "check.exe"], cwd=work, check=True, timeout=30)


if __name__ == "__main__":
    main()
