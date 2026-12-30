# SPDX-License-Identifier: GPL-3.0-only
"""Project-level files shipped beside separate component licenses."""
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[1]
PROJECT_NOTICES = ("LICENSE", "RUNTIME-EXCEPTION.md", "CREDITS.md")


def copy_project_notices(destination):
    for name in PROJECT_NOTICES:
        shutil.copy2(ROOT / name, destination / name)
