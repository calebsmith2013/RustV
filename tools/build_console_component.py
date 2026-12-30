# SPDX-License-Identifier: GPL-3.0-only
"""Build a standalone WebAssembly target for RustV text programs."""
import argparse
from pathlib import Path
import shutil
from project_notices import copy_project_notices

from build_portable_sdk import BUILD, ROOT, SUFFIX
from build_web_frontend import direct_worker, sysroot
from docs_licenses import write_notices
from package_portable_release import HOSTS, add_notices
from sdk_component import distribute
from web_player import template


def assemble(kit, host, stage, work):
    generated = BUILD / "portable-generated" / host
    if not (generated / "binary.rs").is_file():
        raise ValueError("build the native portable SDK in this checkout first")
    root = sysroot(False)
    web = ROOT / "web"
    provider = direct_worker(stage, root, kit / ("rustv1" + SUFFIX), generated)
    write_notices(work, "web/console", provider=provider)
    page = template((web / "worker.js").read_text(), work, compiled=True)
    (stage / "player.html").write_text(page, encoding="utf-8")
    add_notices(stage, ("web/console",))
    copy_project_notices(stage)
    shutil.copy2(ROOT / "VERSION", stage)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kit", type=Path)
    parser.add_argument("host", choices=HOSTS)
    parser.add_argument("--output", type=Path, default=BUILD / "dist")
    args = parser.parse_args()
    distribute(args.kit.resolve(), args.host, args.output.resolve(), "console", assemble)
