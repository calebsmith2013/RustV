"""Add a matched rustc, LLD and native link inputs to the x86-64 GNU/Linux SDK."""
import io
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import tarfile
import tempfile
from release_sources import backend_inventory
from check_staged_sdk import check_package

root = Path(__file__).resolve().parents[1]
build = root / "build"
version = (build / "toolchain.id").read_text()
host = "x86_64-unknown-linux-gnu"
if f"host: {host}\n" not in version or platform.system() != "Linux":
    raise SystemExit("bundled backend currently supports x86_64-unknown-linux-gnu")
sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
rustlib = Path("lib/rustlib") / host
files = {name: build / name for name in (build / "sdk-deps.list").read_text().splitlines()}
for name in ("VERSION", "LICENSE", "README.md"):
    files[name] = root / name
for guide in (root / "docs").glob("*.md"):
    files[str(guide.relative_to(root))] = guide
for name in ("rustv1", "rustv-import", "sdk.version", "cargo_build.py", "librustv_std.rlib",
             "librustv_modules.rlib", "librustv_parquet.rlib", "librustv_audio.rlib", "librustv_lantern.rlib"):
    files[name] = build / name
port = root / "ports/gitbox"
compat = port / "compat"
compat_files = [compat / name for name in ("Cargo.toml", "Cargo.lock", "README.md", "build.rs")]
compat_files.extend((compat / "src").glob("*.rs"))
compat_files.extend((compat / "tests").glob("*.rs"))
for source in [*compat_files, *port.glob("*.rv"), *(port/"examples").glob("*.rv"), *(source for source in (port/"gui").rglob("*") if source.is_file()), *(port/"storage").glob("*.rs"), *(port/"storage").glob("*.rv"), port/"LICENSE",
               root/"stdlib/packages/gitbox_storage/Cargo.toml",
               root/"stdlib/packages/sqlite/Cargo.toml", root/"stdlib/packages/sqlite/lib.rs"]:
    files[str(source.relative_to(root))] = source
files["rustv1"] = build / "rustv-linux-driver"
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
for manifest in ["stdlib/Cargo.toml", "tools/rust-import/Cargo.toml"]:
    metadata = json.loads(subprocess.check_output(["cargo", "metadata", "--locked", "--offline",
        "--filter-platform", host, "--manifest-path", root / manifest, "--format-version", "1"]))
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
        for name, target in sorted(links.items()):
            info = tarfile.TarInfo(name)
            info.type, info.linkname, info.mode = tarfile.SYMTYPE, target, 0o777
            archive.addfile(info)
    check_package(partial)
    partial.chmod(0o644)
    os.replace(partial, build / "rustv-linux-sdk.tar.gz")
finally:
    partial.unlink(missing_ok=True)
