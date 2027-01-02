"""Add a matched rustc, LLD and native link inputs to the x86-64 GNU/Linux SDK."""
from project_notices import PROJECT_NOTICES
import argparse
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import platform
import re
import shutil
import subprocess
import tarfile
import tempfile
import zipfile
from release_sources import backend_inventory
from check_staged_sdk import check_package
import lantern_package
import rustv_sdl

root = Path(__file__).resolve().parents[1]
build = root / "build"
parser = argparse.ArgumentParser(description=__doc__)
engine = parser.add_mutually_exclusive_group()
engine.add_argument("--lantern", action="store_true", help="package the selected LanternEngine revision")
engine.add_argument("--private-lantern", action="store_true", help="restrict access to the local archive")
parser.add_argument("--web", action="store_true")
parser.add_argument("--playground", action="store_true",
                    help="include the offline manual and editable HTML exporter in the core SDK")
options = parser.parse_args()
lantern = options.lantern or options.private_lantern
local_only = options.private_lantern
if options.web and not lantern:
    parser.error("Lantern Web requires --lantern")
if options.playground and lantern:
    parser.error("--playground packages the public core SDK")
version = (build / "toolchain.id").read_text()
host = "x86_64-unknown-linux-gnu"
if f"host: {host}\n" not in version or platform.system() != "Linux":
    raise SystemExit("bundled backend currently supports x86_64-unknown-linux-gnu")
sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
rustlib = Path("lib/rustlib") / host
files = {name: build / name for name in (build / "sdk-deps.list").read_text().splitlines()}
for name in ("VERSION", "README.md", *PROJECT_NOTICES, "docs/assets/mark.svg", "tools/ide/rustv-studio.svg",
             "docs/assets/logos/README.md"):
    files[name] = root / name
for pattern in ("docs/*.md", "docs/api/*.md", "docs/assets/*.png", "docs/assets/logos/*.svg"):
    for asset in root.glob(pattern):
        files[str(asset.relative_to(root))] = asset
for folder in (root / "docs/tutorials", root / "examples", root / "examples/arduino",
               root / "examples/iot", root / "examples/os", root / "examples/web"):
    for example in folder.glob("*.rv"):
        files[str(example.relative_to(root))] = example
for example in (root / "examples/ai").glob("*"):
    if example.suffix in (".rv", ".safetensors", ".json"):
        files[str(example.relative_to(root))] = example
for schema in (root / "examples/os").glob("*.rvp"):
    files[str(schema.relative_to(root))] = schema
for example in (root / "examples/embedded").glob("*"):
    if example.suffix in (".rv", ".c"):
        files[str(example.relative_to(root))] = example
files["docs/tutorials/lessons.json"] = root / "docs/tutorials/lessons.json"
for lesson in json.loads(files["docs/tutorials/lessons.json"].read_text()):
    # The public manual includes sources for every lesson, including the
    # optional visual ones. The engine itself is an optional target.
    for field, suffix in (("path", ".rv"), ("replay", ".json")):
        if field == "replay" and field not in lesson:
            continue
        item = (root / lesson[field]).resolve(strict=True)
        if (not (item.is_relative_to(root / "docs/tutorials") or item.is_relative_to(root / "examples"))
                or item.suffix != suffix or item.relative_to(root).as_posix() != lesson[field]):
            raise ValueError(f"unexpected lesson {field} {item}")
        files[lesson[field]] = item
    for name in lesson.get("assets", []):
        directory = (root / lesson["path"]).parent.resolve()
        item = (directory / name).resolve(strict=True)
        if not directory.is_relative_to(root / "docs/tutorials") or not item.is_relative_to(directory):
            raise ValueError(f"unexpected lesson asset {item}")
        files[item.relative_to(root).as_posix()] = item
for name in ("rustv1", "rustv-import", "rustv-arduino", "rustv-os", "sdk.version", "cargo_build.py", "native_pack.py", "native_pack.rv",
             "native_libraries.py",
             "librustv_std.rlib",
             "native_test.rv",
             "librustv_modules.rlib", "librustv_parquet.rlib", "librustv_audio.rlib", "librustv_lantern.rlib",
             "librustv_visual_check.rmeta", "librustv_visual_check.rlib"):
    files[name] = build / name
port = root / "ports/gitbox"
compat = port / "compat"
# Export the independent Rust consumer in a private directory. Its Cargo
# targets must work with a prebuilt worker outside the RustV source tree.
client_work = tempfile.TemporaryDirectory(prefix=".gitbox-client-", dir=build)
client = Path(client_work.name) / "client"
subprocess.run([build / "gitbox-client", "--export", build / "rustv0", build / "rustv-native", client],
               cwd=root, check=True)
for source in sorted(client.rglob("*")):
    if source.is_file():
        files[str((compat / source.relative_to(client)).relative_to(root))] = source
for source in [compat / "README.md", *compat.glob("*.rv"), *(compat / "src").glob("*.rv"),
               *(compat / "tests").glob("*.rv"), *port.glob("*.rv"), *(port/"examples").glob("*.rv"), *(source for source in (port/"gui").rglob("*") if source.is_file()), *(port/"storage").rglob("*.rv"), port/"LICENSE",
               port / "README.md", port / "examples/README.md", port / "storage/README.md",
               port / "storage/host/README.md", compat / "src/README.md", compat / "tests/README.md",
               root/"bootstrap/native_package.rs", root/"stdlib/modules/io/read_prefix.rv",
               root/"stdlib/modules/io/sample_text.rv",
               *sorted((root/"stdlib/packages").rglob("*.rv")),
               *sorted((root/"tests/programs/packages").glob("*_tests.rv")),
               *sorted((root/"stdlib/packages").glob("*/*.rs")),
               *sorted((root/"stdlib/packages").glob("*/*/tests.rs")),
               *sorted((root/"stdlib/packages").glob("*/Cargo.toml"))]:
    files[str(source.relative_to(root))] = source
files["rustv1"] = build / "rustv-linux-driver"
files["rustv"] = files["rustv1"]
sdl_pin = rustv_sdl.verify()
files["LICENSE.color.txt"] = root / "core/color/LICENSE.color.txt"
files["LICENSE.math.txt"] = root / "core/math/LICENSE.math.txt"
files["LICENSE.syntax.txt"] = root / "core/syntax/LICENSE.syntax.txt"
files["LICENSE.unicode.txt"] = root / "core/unicode/LICENSE.unicode.txt"
files["LICENSE.roots.txt"] = root / "core/net/LICENSE.roots.txt"
files["LICENSE.zones.txt"] = root / "core/time/LICENSE.zones.txt"
files["stdlib/sdl.lock"] = rustv_sdl.LOCK
files["stdlib/sdl/LICENSE.txt"] = rustv_sdl.PORT / "LICENSE.txt"
files["stdlib/sdl/LICENSE.rotate.txt"] = rustv_sdl.PORT / "LICENSE.rotate.txt"
files["stdlib/sdl/LICENSE.yuv2rgb.txt"] = rustv_sdl.PORT / "LICENSE.yuv2rgb.txt"
if lantern:
    visual = build / "lantern-local/lantern-engine"
    files["sdk.version"] = visual.parent / "sdk.version"
    if not files["sdk.version"].read_bytes().startswith((build / "sdk.version").read_bytes()):
        raise SystemExit("LanternEngine and the SDK have different library versions. Rebuild with make compiler-lantern.")
    engine_tree = build / "lantern-src"
    licensed = lantern_package.include_sources(files, visual, engine_tree, "lantern")
    local_only = local_only or not licensed
    files["sources/lantern/Cargo.lock"] = engine_tree / "Cargo.lock"
    files["lantern-engine/SOURCES.sha256"] = visual / "SOURCES.sha256"
    if licensed:
        files["lantern-engine/LICENSE"] = visual / "LICENSE"
    if (visual / "SDL").read_text().strip() != f"RustV-SDL {sdl_pin['sdl']} {sdl_pin['revision']}":
        raise SystemExit("RustV-SDL changed after the engine build. Rebuild with make compiler-lantern.")
    # Distribute the frozen SDK inputs. A submodule checkout can move after
    # compilation, so never resolve archive entries through the live checkout.
    sdl_source = visual.parent / "sources/rustv-sdl"
    source_lock = sdl_source / "sdl.lock"
    if (source_lock.is_symlink() or not source_lock.is_file()
            or source_lock.read_bytes() != rustv_sdl.LOCK.read_bytes()):
        raise SystemExit("RustV-SDL source lock changed. Rebuild with make compiler-lantern.")
    files["sources/rustv-sdl/sdl.lock"] = source_lock
    files.update(lantern_package.platform_http_sources(visual.parent / "sources/winhttp"))
    files.update(lantern_package.android_app_sources(visual.parent / "sources/android-app"))
    for name in rustv_sdl.direct_files(sdl_source):
        files["sources/rustv-sdl/" + name] = sdl_source / name
    files["licenses/License.sdl3-sys.md"] = sdl_source / "bindings/License.sdl3-sys.md"
    for font in ("NotoSansMono-LICENSE.txt", "LICENSE-fontdue"):
        files["licenses/" + font] = engine_tree / "assets/fonts" / font
    for library in [visual / "REVISION", visual / "NOTICE", visual / "SDL",
                    *visual.glob("*.rlib"), *visual.glob("*.so")]:
        files[f"lantern-engine/{library.name}"] = library
    if "lantern-engine/librustv_visual.rlib" not in files:
        raise SystemExit("Lantern SDK requires make compiler-lantern")
    for example in (root / "examples/lantern").glob("*.rv"):
        files[str(example.relative_to(root))] = example
        replay = example.with_suffix(".json")
        if replay.is_file():
            files[str(replay.relative_to(root))] = replay
        atlas = example.with_suffix(".rvat")
        if atlas.is_file():
            files[str(atlas.relative_to(root))] = atlas
    # Signal Desk has a second recording for the batch review and undo flow.
    review = "examples/lantern/signal_desk_review.json"
    files[review] = root / review
    if options.web:
        target = visual.parent / "lantern-web"
        if lantern_package.include_sources(files, target, build / "lantern-web-src", "lantern-web") != licensed:
            raise SystemExit("Lantern web and native licenses differ")
        for stamp in ("REVISION", "SDL", "NOTICE"):
            if (target / stamp).read_bytes() != (visual / stamp).read_bytes():
                raise SystemExit(f"Lantern web and native targets disagree on {stamp}")
        files["sources/locks/web/Cargo.lock"] = root / "web/Cargo.lock"
        listing = files["lantern-web/SHA256SUMS"] = target / "SHA256SUMS"
        for item in listing.read_text().splitlines():
            digest, name = item.split("  ", 1)
            path = target / name
            if not path.resolve().is_relative_to(target.resolve()) or ".." in Path(name).parts or Path(name).is_absolute():
                raise SystemExit("unexpected file in the Lantern web target")
            with path.open("rb") as data:
                if hashlib.file_digest(data, "sha256").hexdigest() != digest:
                    raise SystemExit(f"Lantern web build changed before packaging {name}")
            files["lantern-web/" + name] = path
files["backend/lib/librustv_sdk.so"] = build / "librustv_sdk.so"
files["backend/rustv-linker"] = build / "rustv-linker"
files["backend/native/ld-linux-x86-64.so.2"] = Path("/lib64/ld-linux-x86-64.so.2")
for path in [Path("bin/rustc"), rustlib/"bin/rust-lld"]:
    files["backend/"+str(path)] = sysroot/path
for path in [*(sysroot/rustlib/"lib").glob("*"), *(sysroot/"lib").glob("*.so*")]:
    if path.is_file():
        files["backend/"+str(path.relative_to(sysroot))] = path
for path in (sysroot / "share/doc/rust/licenses").glob("*"):
    if path.is_file():
        files["backend/licenses/rust/licenses/" + path.name] = path
for path in (sysroot / "share/doc/rust").glob("*"):
    if path.is_file() and path.name.startswith(("COPYRIGHT", "LICENSE")):
        files["backend/licenses/rust/"+path.name] = path

cache = subprocess.check_output([shutil.which("ldconfig") or "/sbin/ldconfig", "-p"], text=True)
sonames = {"c":"libc.so.6", "pthread":"libpthread.so.0", "m":"libm.so.6", "dl":"libdl.so.2",
           "rt":"librt.so.1", "util":"libutil.so.1", "gcc_s":"libgcc_s.so.1",
           "z":"libz.so.1", "zstd":"libzstd.so.1", "ssl":"libssl.so.3", "crypto":"libcrypto.so.3", "asound":"libasound.so.2"}
links = {}
for short, soname in sonames.items():
    match = re.search(r"^\s*"+re.escape(soname)+r" \([^\n]*x86-64[^\n]*\) => (.+)$", cache, re.M)
    if not match:
        raise SystemExit(f"missing native SDK link input {soname}")
    folder = "backend/native/"
    files[folder+soname] = Path(match[1])
    links[folder+f"lib{short}.so"] = soname
    # libstd.so has a private RUNPATH of $ORIGIN/../lib.
    links[f"backend/{rustlib}/lib/{soname}"] = "../../../../native/" + soname
    if short in {"ssl","crypto","asound","z","zstd","gcc_s"}:
        links["backend/runtime/"+soname] = "../native/"+soname
        links["backend/lib/"+soname] = "../native/"+soname
for name in ("Scrt1.o", "crti.o", "crtn.o", "libc_nonshared.a"):
    path = Path(subprocess.check_output(["cc", "-print-file-name="+name], text=True).strip())
    if not path.is_absolute():
        raise SystemExit(f"missing C startup object {name}")
    files["backend/native/"+name] = path

# Collect distribution notices for the binary SDK's build inputs.
noticed = set()
manifests = ["stdlib/Cargo.toml", "tools/rust-import/Cargo.toml"]
if lantern:
    manifests.append("build/lantern-src/Cargo.toml")
if options.web:
    manifests.append("web/Cargo.toml")
for manifest in manifests:
    config = ["--config", build / "vendor.toml"]
    platform_name = "wasm32-unknown-unknown" if manifest == "web/Cargo.toml" else host
    metadata = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--offline",
        *config, "--filter-platform", platform_name, "--manifest-path", root / manifest, "--format-version", "1"]))
    for package in metadata["packages"]:
        if not package["source"] or package["id"] in noticed:
            continue
        noticed.add(package["id"])
        directory = Path(package["manifest_path"]).parent
        for path in directory.rglob("*"):
            if path.name.upper().startswith(("LICENSE", "LICENCE", "COPYING", "NOTICE", "COPYRIGHT")) and path.is_file():
                name = path.relative_to(directory)
                files[f"licenses/crates/{package['name']}-{package['version']}/{name}"] = path
# Identify the actual Debian packages supplying redistributed files. This also
# covers build hosts using a different binary package name for the same soname.
native_paths = {str(path.resolve()) for name, path in files.items() if name.startswith("backend/native/")}
owners = subprocess.check_output(["dpkg-query", "-S", *sorted(native_paths)], text=True)
native_packages = {"ca-certificates"}
for line in owners.splitlines():
    packages, _, filename = line.rpartition(": ")
    if filename in native_paths:
        native_packages.update(packages.split(", "))
for package in native_packages:
    name = package.split(":")[0]
    path = Path("/usr/share/doc") / name / "copyright"
    if not path.is_file():
        raise SystemExit(f"missing Debian copyright notice for {package}")
    files[f"licenses/native/{name}/copyright"] = path
for path in Path("/usr/share/common-licenses").glob("*"):
    if path.is_file():
        files["licenses/native/common-licenses/" + path.name] = path
inventory = backend_inventory(root, sysroot, files, sorted(native_packages))
files["sources/release_sources.py"] = root / "tools/release_sources.py"
# Only package the distribution's public Mozilla trust anchors.
certificates = sorted(Path("/usr/share/ca-certificates/mozilla").glob("*.crt"))
if not certificates:
    raise SystemExit("install the Debian ca-certificates package to build the Linux SDK")
trust = b"\n".join(path.read_bytes() for path in certificates)

def add_manual(archive):
    # Use only the files shipped by the manual builder, even if a preview
    # server or editor has since added other files under build/site.
    with zipfile.ZipFile(build / "rustv-docs.zip") as manual:
        names = set()
        for entry in manual.infolist():
            if entry.is_dir():
                continue
            name = entry.filename
            path = PurePosixPath(name)
            if (path.is_absolute() or ".." in path.parts or "\\" in name
                    or str(path) != name or name in names):
                raise ValueError(f"unexpected manual path {name!r}")
            names.add(name)
            item = tarfile.TarInfo("site/" + name)
            item.size = entry.file_size
            with manual.open(entry) as source:
                archive.addfile(item, source)
        required = {"index.html", "read/index.html", "compiled/manual.js", "compiled/playground.json",
                    "compiled/compiler.js", "compiled/worker.js", "compiled/player.js"}
        if missing := required - names:
            raise ValueError(f"incomplete offline manual, missing {sorted(missing)}")


# Archive plain files even where the installation uses absolute symlinks.
# Native soname aliases inside the archive use relative symlinks.
with tempfile.NamedTemporaryFile(dir=build, delete=False) as tmp:
    partial = Path(tmp.name)
try:
    with tarfile.open(partial, "w:gz", compresslevel=2, dereference=True) as archive:
        source_json = (json.dumps(inventory, sort_keys=True, indent=2) + "\n").encode()
        record = tarfile.TarInfo("sources/backend-components.json")
        record.size = len(source_json)
        archive.addfile(record, io.BytesIO(source_json))
        ca = tarfile.TarInfo("backend/ca-certificates.crt")
        ca.size = len(trust)
        archive.addfile(ca, io.BytesIO(trust))
        for name, path in sorted(files.items()):
            archive.add(path, arcname=name, recursive=False)
        # The combined Lantern SDK supports live previews and both HTML
        # exporters. Use the same offline manual as the portable SDKs.
        if options.playground or options.web:
            add_manual(archive)
        for name, target in sorted(links.items()):
            info = tarfile.TarInfo(name)
            info.type, info.linkname, info.mode = tarfile.SYMTYPE, target, 0o777
            archive.addfile(info)
    check_package(partial)
    partial.chmod(0o600 if local_only else 0o644)
    filename = "rustv-linux-lantern-sdk.tar.gz" if lantern else "rustv-linux-sdk.tar.gz"
    if options.web:
        filename = "rustv-linux-lantern-web-sdk.tar.gz"
    if options.playground:
        filename = "rustv-linux-playground-sdk.tar.gz"
    os.replace(partial, build / filename)
    if local_only:
        print(f"Local testing only. Check lantern-engine/NOTICE in {filename}.")
finally:
    partial.unlink(missing_ok=True)
    client_work.cleanup()
