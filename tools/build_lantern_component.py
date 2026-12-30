# SPDX-License-Identifier: GPL-3.0-only
"""Build the optional native and WebAssembly Lantern targets for a release kit."""
import argparse
from pathlib import Path
import shutil
from project_notices import copy_project_notices
import subprocess

import build_lantern as desktop
import build_lantern_web as web
from build_portable_sdk import BUILD, ROOT, SUFFIX
import lantern_package
import rustv_sdl
from package_portable_release import HOSTS, add_notices
from sdk_component import distribute


def generate(kit):
    # Both the native binding and the web crate include these modules.
    visual = BUILD / "visual"
    visual.mkdir(exist_ok=True)
    for source in sorted((ROOT / "native/visual").glob("*.rv")):
        lowered = subprocess.check_output([kit / ("rustv0" + SUFFIX), "project", "lower", source], cwd=ROOT)
        (visual / (source.stem + ".rs")).write_bytes(lowered)
    for name, inputs, mode in (
        ("lantern_api", sorted((ROOT / "native/lantern").glob("*.rv")), ["emit-module"]),
        ("sound", [ROOT / "core/audio/sound.rv", ROOT / "core/music/notes.rv"], ["emit-sync", "--slices"]),
        ("light_pass", [ROOT / "core/lantern/light_pass.rv"], ["emit-sync", "--slices"]),
    ):
        subprocess.run([kit / ("rustv0" + SUFFIX), *mode, *inputs, "-o", BUILD / f"{name}.rs"],
                       check=True, cwd=ROOT)


def assemble(kit, host, repository, stage, work):
    source = BUILD / "portable-generated" / host
    if not (source / "sdl_api.rs").is_file():
        raise ValueError("build the native portable SDK in this checkout first")
    generate(kit)
    upstream = "-linux-" not in host
    desktop.export(repository, static_desktop=upstream)
    if not lantern_package.metadata(desktop.SOURCE, desktop.REVISION)[0]:
        raise ValueError("the release component requires a GPL-3.0-only engine")
    native = stage / "lantern-engine"
    native.mkdir()
    desktop.compile_engine(native, compiler=kit / ("rustv1" + SUFFIX), upstream_sdl=upstream)
    desktop.bind_engine(kit, native)

    web.web_engine(kit / ("rustv1" + SUFFIX))
    before = lantern_package.source_manifest(web.WEB_ENGINE)
    target = stage / "lantern-web"
    target.mkdir()
    web.assemble(target, native, web.sysroot(False), before, work,
                 drivers=kit, generated=source, suffix=SUFFIX)
    for folder, tree in ((native, desktop.SOURCE), (target, web.WEB_ENGINE)):
        if not lantern_package.verify(folder, tree):
            raise ValueError("cannot distribute this engine")
        shutil.copytree(tree, stage / "source" / tree.name)
    if not upstream:
        sdl_source = stage / "source/rustv-sdl"
        rustv_sdl.include_sources(sdl_source)
    add_notices(stage, workspaces=("build/lantern-src", "web"))
    if not upstream:
        shutil.copy2(sdl_source / "bindings/License.sdl3-sys.md", stage / "licenses")
    for font in ("NotoSansMono-LICENSE.txt", "LICENSE-fontdue"):
        shutil.copy2(desktop.SOURCE / "assets/fonts" / font, stage / "licenses")
    copy_project_notices(stage)
    shutil.copy2(ROOT / "VERSION", stage)


def build(kit, host, repository, output):
    distribute(kit, host, output, "lantern",
               lambda kit, host, stage, work: assemble(kit, host, repository, stage, work))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kit", type=Path)
    parser.add_argument("host", choices=HOSTS)
    parser.add_argument("--engine", type=Path, default=desktop.default_repository())
    parser.add_argument("--output", type=Path, default=BUILD / "dist")
    args = parser.parse_args()
    build(args.kit.resolve(), args.host, args.engine.resolve(), args.output.resolve())
