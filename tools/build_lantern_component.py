# SPDX-License-Identifier: GPL-3.0-only
"""Build the optional native and WebAssembly Lantern targets for a release kit."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile

import build_lantern as desktop
import build_lantern_web as web
from build_portable_sdk import BUILD, ROOT, SUFFIX
import lantern_package
from package_portable_release import HOSTS, add_notices, inspect_kit, sha256


def generate(kit):
    for name, inputs, mode in (
        ("lantern_api", sorted((ROOT / "native/lantern").glob("*.rv")), ["emit-module"]),
        ("sound", [ROOT / "core/sound.rv", ROOT / "core/notes.rv"], ["emit-sync", "--slices"]),
        ("light_pass", [ROOT / "core/light_pass.rv"], ["emit-sync", "--slices"]),
    ):
        subprocess.run([kit / ("rustv0" + SUFFIX), *mode, *inputs, "-o", BUILD / f"{name}.rs"],
                       check=True, cwd=ROOT)


def dependency(kit, name):
    files = list((kit / "stdlib-deps").glob(f"lib{name}-*.rlib"))
    if len(files) != 1:
        raise ValueError(f"expected exactly one {name} library, received {files}")
    return files[0]


def assemble(kit, host, repository, stage, work):
    source = BUILD / "portable-generated" / host
    if not (source / "sdl_slices.rs").is_file():
        raise ValueError("build the native portable SDK in this checkout first")
    generate(kit)
    upstream = "-linux-" not in host
    desktop.export(repository, static_desktop=upstream)
    if not lantern_package.metadata(desktop.SOURCE, desktop.REVISION)[0]:
        raise ValueError("the release component requires a GPL-3.0-only engine")
    native = stage / "lantern-engine"
    native.mkdir()
    desktop.compile_engine(native, compiler=kit / ("rustv1" + SUFFIX), upstream_sdl=upstream)
    flags = [flag for name in ("serde", "serde_json")
             for flag in ("--extern", f"{name}={dependency(kit, name)}")]
    desktop.bind_engine(kit, native, dependency(kit, "tokio"), flags)

    web.web_engine()
    before = lantern_package.source_manifest(web.WEB_ENGINE)
    target = stage / "lantern-web"
    target.mkdir()
    web.assemble(target, native, web.sysroot(False), before, work,
                 drivers=kit, generated=source, suffix=SUFFIX)
    for folder, tree in ((native, desktop.SOURCE), (target, web.WEB_ENGINE)):
        if not lantern_package.verify(folder, tree):
            raise ValueError("cannot distribute this engine")
        shutil.copytree(tree, stage / "source" / tree.name)
    add_notices(stage, workspaces=("build/lantern-src", "web"))
    shutil.copy2(ROOT / "docs/assets/fonts/NotoSansMono-LICENSE.txt", stage / "licenses")
    shutil.copy2(ROOT / "LICENSE", stage)
    shutil.copy2(ROOT / "VERSION", stage)


def package(stage, archive, manifest):
    # The base kit pins the component before the kit itself is archived.
    # The separate inventory verifies repeat installs without a download.
    inventory = []
    with tarfile.open(archive, "w:gz", compresslevel=4, dereference=True) as stream:
        for file in sorted(stage.rglob("*")):
            name = file.relative_to(stage).as_posix()
            if file.is_symlink() or any(c in name for c in "\n\r\\:"):
                raise ValueError(f"unsupported component path {name!r}")
            if file.is_dir():
                continue
            if not file.is_file():
                raise ValueError(f"expected a regular file for {name!r}")
            info = stream.gettarinfo(str(file), name)
            info.uid = info.gid = info.mtime = 0
            info.uname = info.gname = ""
            info.mode = 0o644
            with file.open("rb") as data:
                stream.addfile(info, data)
            inventory.append(f"{sha256(file)}  {name}\n")
    manifest.write_bytes((f"{sha256(archive)}  {archive.name}\n" + "".join(inventory)).encode())
    print(f"Packaged {len(inventory)} Lantern files for {archive.name}")


def build(kit, host, repository, output):
    inspect_kit(kit, host)
    if (kit / "components/lantern").exists():
        raise ValueError("build components for a clean kit before installation")
    name = f"rustv-{HOSTS[host]}-lantern.tar.gz"
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output) as temp:
        work = Path(temp)
        stage = work / "package"
        stage.mkdir()
        assemble(kit, host, repository, stage, work)
        package(stage, work / name, work / "lantern.sha256")
        (work / name).replace(output / name)
        (kit / "components").mkdir(exist_ok=True)
        shutil.copy2(work / "lantern.sha256", kit / "components/lantern.sha256")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kit", type=Path)
    parser.add_argument("host", choices=HOSTS)
    parser.add_argument("--engine", type=Path, default=os.environ.get("LANTERN_ENGINE_DIR"))
    parser.add_argument("--output", type=Path, default=BUILD / "dist")
    args = parser.parse_args()
    if args.engine is None:
        parser.error("pass --engine or set LANTERN_ENGINE_DIR")
    build(args.kit.resolve(), args.host, args.engine.resolve(), args.output.resolve())
