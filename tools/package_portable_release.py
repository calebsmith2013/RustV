# SPDX-License-Identifier: GPL-3.0-only
"""Package a single-host RustV kit and offline manual for the release installers."""
import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import shutil
import tempfile
import tomllib
import zipfile

from docs_licenses import LICENSE_NAMES
import sdk_archive
import sdk_packages
import vendor_sdk
import prepare_aws_lc

ROOT = Path(__file__).resolve().parents[1]
HOSTS = {f"{cpu}-{triple}": f"{os_name}-{arch}"
         for cpu, arch in (("x86_64", "x86_64"), ("aarch64", "arm64"))
         for triple, os_name in (("unknown-linux-gnu", "linux"), ("apple-darwin", "macos"),
                                 ("pc-windows-msvc", "windows"))}


def sha256(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def studio_mcp_digest(program):
    """Match the embedded RustV sources, in the launcher's order, and the staged executable."""
    digest = hashlib.sha256((ROOT / "VERSION").read_bytes())
    for name in ("files.rv", "mcp.rv", "rpc.rv"):
        digest.update((ROOT / "tools/project" / name).read_bytes())
    return f"{digest.hexdigest()}\n{sha256(program)}\n{program.stat().st_size}\n".encode("ascii")


def inspect_kit(kit, target, *, studio=False):
    version = (ROOT / "VERSION").read_text().strip()
    fields = (kit / "sdk.version").read_text().splitlines()
    if not {"portable", f"host: {target}", f"target: {target}"} <= set(fields):
        raise ValueError(f"expected a native {target} kit")
    if "data-libs" not in fields:
        raise ValueError("portable release kits require --data-libs")
    if (kit / "VERSION").read_text().strip() != version:
        raise ValueError(f"expected RustV {version}")
    expected = {"librustv_lantern.rlib", "librustv_visual_check.rmeta", "librustv_visual_check.rlib",
                "librustv_std.rlib", "librustv_modules.rlib"}
    expected.update(f"packages/lib{name}.rlib" for name in sdk_packages.RELEASE)
    for line in fields[fields.index("portable") + 1:]:
        digest, name = line.split("  ", 1)
        if name not in expected or sha256(kit / name) != digest:
            raise ValueError(f"unexpected or corrupt library {name}")
        expected.remove(name)
    if expected:
        raise ValueError(f"missing libraries {sorted(expected)}")
    suffix = ".exe" if "-windows-" in target else ""
    if studio:
        for name in ("rustv-ide", "rustv-mcp", "rustv-mcp.sha256"):
            item = kit / name
            if not item.is_file() or item.is_symlink():
                raise ValueError(f"missing {name}, run make stage-ide STUDIO_KIT=<kit>")
        worker = kit / "rustv-mcp"
        if not worker.stat().st_mode & 0o100 or (kit / "rustv-mcp.sha256").read_bytes() != studio_mcp_digest(worker):
            raise ValueError("invalid rustv-mcp, run make stage-ide STUDIO_KIT=<kit>")
    for exe in ("rustv0", "rustv1", "rustv", "rustv-import", "toolchain/rust/bin/rustc",
                "toolchain/rust/bin/rustdoc", "toolchain/rust/bin/cargo"):
        if not (kit / (exe + suffix)).is_file():
            raise ValueError(f"missing executable {exe}")
    return version


def add_notices(stage, workspaces=("stdlib", "tools/rust-import")):
    # Retain attribution for the entire locked dependency set, including
    # conditional dependencies and the macros used by the compiler host.
    notices = stage / "licenses"
    notices.mkdir()
    if "stdlib" in workspaces:
        shutil.copyfile(ROOT / "stdlib/sqlite_driver/NOTICE.txt", notices / "SQLite.txt")
        tree, _ = prepare_aws_lc.prepare(ROOT, ROOT / "build", bundle=False)
        shutil.copyfile(ROOT / "stdlib/aws_lc_driver/NOTICE.txt", notices / "AWS-LC.txt")
        shutil.copyfile(tree / "provider/LICENSE", notices / "AWS-LC-bindings-LICENSE")
        shutil.copyfile(tree / "provider/aws-lc/LICENSE", notices / "AWS-LC-LICENSE")
    for path in (ROOT / "stdlib/sdl").glob("LICENSE*.txt"):
        shutil.copyfile(path, notices / ("SDL-" + path.name))
    packages = {}
    for workspace in workspaces:
        lock = ROOT / workspace / "Cargo.lock"
        shutil.copyfile(lock, notices / (lock.parent.name + ".lock"))
        for package in tomllib.loads(lock.read_text())["package"]:
            if "source" in package:
                key = f"{package['name']}-{package['version']}"
                packages[key] = package["checksum"]
    registry = ROOT / "build/registry"
    # The release builder runs after vendor_sdk.prepare. Match receipts back
    # to the checksums in the shipped lockfiles before copying notices.
    locked = vendor_sdk.registry()
    for name, checksum in sorted(packages.items()):
        directory = registry / name
        if locked.get(vendor_sdk.VENDOR / (name + ".crate")) != checksum:
            raise ValueError(f"unverified archive {name}")
        files = sorted(path for path in directory.rglob("*")
                       if path.name.upper().startswith(LICENSE_NAMES) and path.is_file())
        content = bytearray()
        for path in files:
            content.extend((path.relative_to(directory).as_posix() + "\n\n").encode())
            content.extend(path.read_bytes() + b"\n\n")
        if content:
            (notices / (name + ".txt")).write_bytes(content)


def extras(stage, manual, version, windows, studio=False):
    with zipfile.ZipFile(manual) as archive:
        seen = set()
        for item in archive.infolist():
            if item.is_dir():
                continue
            name = item.filename
            path = PurePosixPath(name)
            if (path.is_absolute() or ".." in path.parts or str(path) != name or "\\" in name or
                    ":" in name or name.casefold() in seen):
                raise ValueError(f"unsafe or duplicate manual path {name!r}")
            seen.add(name.casefold())
            archive.extract(item, stage / "site")
    required = {"index.html", "read/index.html", "compiled/playground.json", "compiled/manual.js",
                "compiled/compiler.js", "compiled/worker.js", "compiled/player.js"}
    if missing := required - seen:
        raise ValueError(f"incomplete offline manual, missing {sorted(missing)}")
    metadata = json.loads((stage / "site/compiled/playground.json").read_bytes())
    if not isinstance(metadata, dict) or metadata.get("version") != version:
        raise ValueError(f"expected the offline manual for RustV {version}")
    add_notices(stage)
    binary = ".\\rustv.exe" if windows else "./rustv"
    editor = """Open RustV Studio with ./rustv ide or ./rustv ide PROJECT.
See the Studio guide for GTK, WebKitGTK and Xvfb requirements.

""" if studio else ""
    (stage / "hello.rv").write_text('fn main() { print("Hello, RustV!"); }\n', encoding="utf-8")
    (stage / "README.txt").write_text(f"""RustV {version}

Open site/index.html for the offline playground and language reference.
Open site/read/index.html for the printable manual.

{editor}From this folder, use a terminal with a system C linker to run a program.

    {binary} --version
    {binary} run hello.rv
    {binary} --modules

Export a console program to a standalone HTML file with editable arguments
and standard input. Open hello.html locally in a browser.

    {binary} web --console --playground hello.rv -o hello.html

This SDK includes precompiled data libraries for mixed RustV and Rust
projects. See the portable SDK guide for --rust-host and --sdk-crate.

Create a Lantern project, then open song.html in your browser.

    {binary} new --lantern --template garden song
    {binary} web --playground song -o song.html

Keep the kit together. Its Rust compiler and Cargo live in toolchain/rust/bin.
If either command is missing, the installer adds this directory to PATH.
The offline player and Lantern core are ready. Run {binary} sdk list
to check for optional native windows, audio and compiled web exports.
Add them with {binary} sdk add lantern, or use --from DIRECTORY with
the matching Lantern archive. Then try {binary} package --compiled song.
Use {binary} sdk add console to compile text programs with web --console.
Use {binary} sdk add http for the optional HTTP and HTTPS client.

The compiler and original SDK code use GPL-3.0-only. See LICENSE.
RUNTIME-EXCEPTION.md explains how to ship independent applications under
your own license. Keep the applicable notices. See CREDITS.md, licenses/
and toolchain/rust/share/doc/ for separately licensed dependencies.
Source archives and SOURCE-MANIFEST.json accompany the RustV v{version} release.
""", encoding="utf-8")


def package(kit, manual, target, output):
    # The language-only and component builders also use inspect_kit.
    # Only the complete Linux distribution promises a desktop editor.
    studio = "-linux-" in target
    version = inspect_kit(kit, target, studio=studio)
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output) as scratch:
        stage = Path(scratch)
        extras(stage, manual, version, "-windows-" in target, studio)
        archive_kit(kit, stage, target, output)


def archive_kit(kit, stage, target, output):
    """Combine a checked host kit and its companion files, including checksum pins."""
    windows = "-windows-" in target
    extension = ".zip" if windows else ".tar.gz"
    filename = f"rustv-{HOSTS[target]}-portable-sdk{extension}"
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output) as tmp:
        work = Path(tmp)
        items = {}
        for folder in (kit, stage):
            for path in sorted(folder.rglob("*")):
                if path.is_symlink():
                    raise ValueError(f"unexpected symlink {path}")
                if path.is_file():
                    name = path.relative_to(folder).as_posix()
                    if name in items:
                        raise ValueError(f"duplicate archive entry {name}")
                    items[name] = path
        archive = work / filename
        if windows:
            sdk_archive.windows_zip(archive, items)
        else:
            sdk_archive.tar_gz(archive, items)
        digest = sha256(archive)
        sums = f"{digest}  {filename}\n"
        for component in sorted((kit / "components").glob("*.sha256")):
            name = f"rustv-{HOSTS[target]}-{component.stem}.tar.gz"
            if (kit / "components" / component.stem).exists():
                raise ValueError(f"package a clean kit before installing {component.stem}")
            pin = f"{sha256(output / name)}  {name}"
            if component.read_text().splitlines()[0] != pin:
                raise ValueError(f"component digest mismatch for {name}")
            sums += pin + "\n"
        (work / "SHA256SUMS").write_bytes(sums.encode())
        archive.replace(output / filename)
        (work / "SHA256SUMS").replace(output / "SHA256SUMS")
    print(f"Packaged {len(items)} files in {filename} ({digest})")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kit", type=Path)
    parser.add_argument("target", choices=HOSTS)
    parser.add_argument("--manual", type=Path, default=ROOT / "build/rustv-docs.zip")
    parser.add_argument("--output", type=Path, required=True, help="directory for this target only")
    args = parser.parse_args()
    package(args.kit, args.manual, args.target, args.output)
