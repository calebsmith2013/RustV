"""Build a native RustV SDK with a target-host Rust toolchain (Python 3.11+).

For example, from a Windows GNU Rust or Apple Silicon Rust developer environment:

    python tools/package_native_sdk.py --target x86_64-pc-windows-gnu --output sdk
    python tools/package_native_sdk.py --target aarch64-apple-darwin --output sdk --inputs open-stubs.json

The build machine needs Cargo, Git, a C/C++ toolchain and the workspace's native
development libraries. Install rust-mingw for Windows GNU. On macOS, Xcode may
provide build headers. It is never copied into the package. Additional link/runtime
files must be enumerated with their license and corresponding source, for example:

    {"components":[{"name":"zig-libSystem","source":"zig-src.tar.xz",
      "license":"ZIG-LICENSE","files":{"sysroot/usr/lib/libSystem.tbd":"libSystem.tbd",
      "sysroot/usr/lib/libc.tbd":"libSystem.tbd","sysroot/usr/lib/libm.tbd":"libSystem.tbd"}}]}

Paths in the input manifest are relative to it. Destinations are within backend/.
Gitbox kits use RustV records by default. Add --serde-records for native Rust
hosts that use Serde. Use --profile core to omit the Gitbox libraries entirely.
To assemble on another host supply --toolchain, --prebuilt and the same profile.
The prebuilt directory must contain driver, SDK rlibs, stdlib-deps, toolchain.id,
and, for Gitbox, rustv-import, sources and packages. Cross builds must provide
target-host proc macros that match the target rlibs' compiler metadata.
Direct prebuilt kits must include packages/host-libraries.txt. Older unmarked
Gitbox kits still require the target's Serde derive plug-in. Execute
tests/sdk/native_sdk.py on the resulting package to check this and run the actual CLI.
"""

from project_notices import PROJECT_NOTICES
import argparse
import hashlib
import json
import os
import re
from pathlib import Path, PurePosixPath
import shutil
import struct
import subprocess
import tarfile
import tempfile

import build_portable_sdk
from sdk_packages import DIRECT_FEATURES, GIT_HISTORY, GIT_TREE, SERDE_CRATES, HostLibraries, core_source
from prepare_libgit2 import prepare
import prepare_aws_lc

ROOT = Path(__file__).resolve().parents[1]
WINDOWS = "x86_64-pc-windows-gnu"
MACOS = "aarch64-apple-darwin"
LIBRARIES = ("rustv_std", "rustv_modules", "rustv_parquet", "rustv_audio", "rustv_lantern")


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def copy(source, dest):
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, dest)


def machine(path, target):
    with path.open("rb") as stream:
        header = stream.read(64)
        if len(header) == 64 and target == WINDOWS and header[:2] == b"MZ":
            stream.seek(struct.unpack_from("<I", header, 60)[0])
            if stream.read(6) == b"PE\0\0\x64\x86":
                return
        if target == MACOS and header[:8] == b"\xcf\xfa\xed\xfe\x0c\x00\x00\x01":
            return
    raise ValueError(f"{path} is not a {target} binary")


def add_native_inputs(path, stage):
    inventory = []
    if path is None:
        return inventory
    for component in json.loads(path.read_text())["components"]:
        name = component["name"]
        if not name or not all(c.isascii() and (c.isalnum() or c in "-_") for c in name):
            raise ValueError(f"invalid component name {name}")
        recorded = {"name": name, "files": {}}
        for label in ("source", "license"):
            original = (path.parent / component[label]).resolve()
            dest = stage / "sources/native" / name / label / original.name
            if dest.exists():
                raise ValueError(f"duplicate component {name}")
            copy(original, dest)
            recorded[label] = {"path": dest.relative_to(stage).as_posix(), "sha256": sha(dest)}
        for relative, original in component["files"].items():
            name_parts = PurePosixPath(relative).parts
            if (len(name_parts) < 2 or name_parts[0] not in ("native", "sysroot")
                    or ".." in name_parts or ":" in relative or "\\" in relative):
                raise ValueError(f"invalid backend input destination {relative}")
            dest = stage.joinpath("backend", *name_parts)
            if dest.exists():
                raise ValueError(f"duplicate backend file {relative}")
            copy(path.parent / original, dest)
            recorded["files"][relative] = sha(dest)
        inventory.append(recorded)
    return inventory


def add_backend(toolchain, stage, target):
    backend = stage / "backend"
    windows = target == WINDOWS
    exe = ".exe" if windows else ""
    rustlib = Path("lib/rustlib") / target
    compiler = Path("bin/rustc" + exe)
    linker = rustlib / ("bin/self-contained/x86_64-w64-mingw32-gcc.exe" if windows else "bin/rust-lld")
    for item in (compiler, linker):
        machine(toolchain / item, target)
    if not list((toolchain / rustlib / "lib").glob("libstd-*.rlib")):
        raise ValueError(f"missing {target} Rust standard library")
    copy(toolchain / compiler, backend / compiler)
    for library in (toolchain / ("bin" if windows else "lib")).glob("*.dll" if windows else "*.dylib"):
        copy(library, backend / library.relative_to(toolchain))
    shutil.copytree(toolchain / rustlib, backend / rustlib)
    (backend / "native/lib").mkdir(parents=True)
    (backend / "native/bin").mkdir(parents=True)
    docs = toolchain / "share/doc/rust"
    for name in ("COPYRIGHT.html", "COPYRIGHT-library.html", "licenses"):
        dest = stage / "sources/rust" / name
        if (docs / name).is_dir():
            shutil.copytree(docs / name, dest)
        else:
            copy(docs / name, dest)


def record_profile(profile, prebuilt=None, serde=False):
    """Read the same direct profile marker as the native host linker."""
    if profile == "core":
        if serde:
            raise ValueError("--serde-records requires --profile gitbox")
        return "none"
    if not prebuilt:
        return "serde" if serde else "direct"
    manifest = prebuilt / "packages/host-libraries.txt"
    if not manifest.is_file():
        return "serde"  # Legacy Gitbox kits require the derive macro.
    lines = manifest.read_text(encoding="utf-8").splitlines()
    direct = lines[:1] == ["records direct"]
    if direct and serde:
        raise ValueError("--serde-records conflicts with the direct prebuilt SDK")
    if direct:
        lines = lines[1:]
    required = {"url"} if direct else {"url", "serde", "serde_json"}
    for line in lines:
        name, _, library = line.partition(" ")
        if name not in required or not re.fullmatch(rf"lib{name}-[0-9A-Fa-f]+\.rlib", library):
            raise ValueError(f"invalid prebuilt host library: {line}")
        if not (prebuilt / "stdlib-deps" / library).is_file():
            raise ValueError(f"missing prebuilt host library: {library}")
        required.remove(name)
    if required:
        raise ValueError(f"missing prebuilt host libraries: {sorted(required)}")
    return "direct" if direct else "serde"


def check_record_artifacts(records, dependencies):
    """Reject mixed record profiles before a cross-built SDK is shipped."""
    names = [path.name for path in dependencies]
    if records == "serde":
        if not any(re.fullmatch(r"(?:lib)?serde_derive-[0-9A-Fa-f]+\.(?:dylib|dll|so)", name)
                   for name in names):
            raise ValueError("missing target-host serde_derive proc macro")
    elif records == "direct":
        for name in names:
            if any(name.startswith((crate + "-", "lib" + crate + "-")) for crate in SERDE_CRATES):
                raise ValueError(f"unexpected Serde artifact in direct SDK: {name}")


def collect_cargo(cmd, env, stage, host=None):
    libraries = set(LIBRARIES) | {"gitbox_storage"}
    saw_git = False
    with subprocess.Popen(cmd, stdout=subprocess.PIPE, text=True, env=env) as child:
        for line in child.stdout:
            record = json.loads(line)
            if record["reason"] != "compiler-artifact":
                continue
            target = record["target"]
            if host is not None:
                host.collect(record)
            name = target["name"]
            if name == "rustv_git":
                if Path(record["manifest_path"]).resolve() != ROOT / "stdlib/git_driver/Cargo.toml":
                    raise ValueError("Cargo used an unexpected Git driver")
                saw_git = True
            for artifact in map(Path, record["filenames"]):
                if artifact.suffix == ".rlib" and name in libraries:
                    libdir = stage / "packages" if name == "gitbox_storage" else stage
                    copy(artifact, libdir / f"lib{name}.rlib")
                elif artifact.suffix == ".rlib" or ("proc-macro" in target["kind"]
                                                     and artifact.suffix in (".dll", ".dylib", ".so")):
                    installed = host.installed_name(artifact) if host is not None else artifact.name
                    copy(artifact, stage / "stdlib-deps" / installed)
        if child.wait():
            raise subprocess.CalledProcessError(child.returncode, cmd)
    if host is not None and not saw_git:
        raise ValueError("Cargo did not report the SDK Git driver")
    if host is not None:
        (stage / "packages/host-libraries.txt").write_text(host.manifest(), encoding="utf-8")


def generate_native(work, translate, profile, prepare_importer):
    """Generate all sources required by the selected Cargo packages."""
    build_portable_sdk.generate_frontend(translate)
    if profile == "core":
        build_portable_sdk.generate_runtime(translate, prepare_importer)
        return
    build_portable_sdk.generate_library(work, translate, prepare_importer=prepare_importer)
    translate("rustv_git", [ROOT / "stdlib/git_driver/lib.rv"], "project", "lower")
    translate("git_vector", [ROOT / "stdlib/git_driver/vector.rv"], "project", "lower")
    translate("git_lines", [ROOT / "stdlib/git_driver/lines.rv"], "project", "lower")
    translate("git_filters", [ROOT / "stdlib/git_driver/filters.rv"], "project", "lower")
    translate("git_oid", [ROOT / "stdlib/git_driver/oid.rv"], "project", "lower")
    translate("git_fetchhead", [ROOT / "stdlib/git_driver/fetchhead.rv"], "project", "lower")
    translate("git_refdb", [ROOT / "stdlib/git_driver/refdb.rv"], "project", "lower")
    translate("git_reflog", [ROOT / "stdlib/git_driver/reflog.rv"], "project", "lower")
    translate("git_utility", [ROOT / "stdlib/git_driver/utility.rv"], "project", "lower")
    translate("git_divergence", [ROOT / "stdlib/git_driver/divergence.rv"], "project", "lower")
    translate("git_backend", [ROOT / "stdlib/git_driver/backend.rv"], "project", "lower")
    translate("git_values", [ROOT / "stdlib/git_driver/values.rv"], "project", "lower")
    translate("git_options", [ROOT / "stdlib/git_driver/options.rv"], "project", "lower")
    translate("git_index_map", [ROOT / "stdlib/git_driver/index_map.rv"], "project", "lower")
    translate("git_lifetime", [ROOT / "stdlib/git_driver/lifetime.rv"], "project", "lower")
    translate("git_allocation", [ROOT / "stdlib/git_driver/allocation.rv"], "project", "lower")
    translate("git_pool", [ROOT / "stdlib/git_driver/pool.rv"], "project", "lower")
    translate("git_mailmap", [ROOT / "stdlib/git_driver/mailmap.rv"], "project", "lower")
    translate("git_refspec", [ROOT / "stdlib/git_driver/refspec.rv"], "project", "lower")
    translate("git_signatures", [ROOT / "stdlib/git_driver/signatures.rv"], "project", "lower")
    translate("git_calendar", [ROOT / "stdlib/git_driver/calendar.rv"], "project", "lower")
    translate("git_strings", [ROOT / "stdlib/git_driver/strings.rv"], "project", "lower")
    translate("git_buffers", [ROOT / "stdlib/git_driver/buffers.rv"], "project", "lower")
    translate("git_stream", [ROOT / "stdlib/git_driver/stream.rv"], "project", "lower")
    translate("rustv_git_build", [ROOT / "tools/git_build.rv"], "project", "lower")
    translate("git_build", [core_source("native_tools"), core_source("git_build")], "emit-sync", "--inline")
    translate("git_http", [core_source("git_http")], "emit-sync", "--slices")
    translate("git_bytes", [core_source(name) for name in ("utf8_decode", "git_wildmatch", "git_text", "git_varint", "git_sort", "git_queue", "git_zstream", "git_delta", "git_delta_write", "git_runs", "git_vector", "git_lines", "git_filters", "git_oid", "git_buffers", "git_strings", "git_codecs", "git_escape", "git_trailers", "civil_calendar", "git_date_words", "git_date_parse", "git_signatures", "git_settings", "git_config_events", "git_refspec", "git_mailmap", "git_pool", "git_allocation", "git_runtime", "git_index_map", "git_options", "git_values", "git_backend", "git_divergence", "git_utility", "git_reflog", "git_refdb", "git_fetchhead")],
              "emit-sync", "--inline")
    translate("git_zlib", [core_source(name) for name in
                            ("checksum", "deflate", "inflate", "zlib_read", "zlib_write")], "emit-sync", "--slices")
    translate("audio", [core_source("audio"), core_source("audio_device")], "emit-sync")
    for package in ("audio", "audio_device"):
        translate("rustv_" + package, [ROOT / "stdlib" / package / "lib.rv"], "project", "lower")
    for driver in ("alsa", "audio_queue", "wave_out", "unavailable"):
        translate("pcm_" + driver, [ROOT / "stdlib/audio_device" / (driver + ".rv")], "project", "lower")
    for name, extra in (
        ("http", ("http_store", "http_serve")),
        ("mssql", ("tds_rpc", "tds_rows", "db_client", "tds_session", "tds_login", "tds_values")),
    ):
        translate(name, [core_source(x) for x in (name, *extra)], "emit-module")
    for name, file in (("rustv_parquet", "lib"), ("parquet_browser", "browser"),
                       ("parquet_writer", "writer"), ("parquet_storage_adapter", "storage")):
        translate(name, [ROOT / "stdlib/parquet" / (file + ".rv")], "project", "lower")
    for name, parts in (
        ("git_tree", GIT_TREE),
        ("git_history", GIT_HISTORY),
        ("lfs_checkout", ("lfs_checkout",)),
    ):
        translate(name, [core_source(x) for x in parts], "emit-sync",
                  "--use-runtime", "crate::native_core::rustv")
    port = ROOT / "ports/gitbox"
    for name in ("research", "binary", "checkouts", "metadata", "receipts"):
        translate("gitbox_" + name, [port / "storage" / f"{name}.rv"], "emit-module")
    translate("gitbox_training_text", [port / "training_text.rv"], "emit-module")
    translate("gitbox_storage", [port / "storage/lib.rv"], "project", "lower")
    for source in sorted((port / "storage/host").glob("*.rv")):
        translate("gitbox_host_" + source.stem, [source], "project", "lower")


def native_build(stage, work, target, profile, compiler, version, records="direct"):
    if "host: " + target not in version.splitlines():
        raise ValueError("building requires target-native rustc and Cargo; use --prebuilt to assemble a cross build")
    if "host: " + target not in subprocess.check_output(["cargo", "-vV"], text=True).splitlines():
        raise ValueError("Cargo and the target compiler must have the same host")
    work.mkdir(parents=True, exist_ok=True)
    (work / "toolchain.id").write_text(version)
    exe = ".exe" if target == WINDOWS else ""
    seed = work / ("rustv0" + exe)
    common = [compiler, "--edition=2021"]
    subprocess.run([*common, ROOT / "bootstrap/compiler.rs", "-o", seed], check=True)
    env = {**os.environ, "RUSTC": str(compiler)}

    def prepare_importer():
        subprocess.run(["cargo", "build", "--locked", "--release", "--manifest-path",
                        ROOT / "tools/rust-import/Cargo.toml", "--target-dir", work / "importer"], env=env, check=True)
        copy(work / "importer/release" / ("rustv-import" + exe), work / ("rustv-import" + exe))

    translate = build_portable_sdk.source_emitter(seed, work, env)
    generate_native(work, translate, profile, prepare_importer)
    subprocess.run([*common, "-Copt-level=2", "--cfg", "rv_scanner", "--cfg", "rv_prebuilt",
                    ROOT / "bootstrap/compiler.rs",
                    "-o", stage / ("rustv1" + exe)], check=True, env=env)
    cargo = ["cargo", "build", "--locked", "--manifest-path", ROOT / "stdlib/Cargo.toml",
             "--target-dir", work / "cargo", "--message-format=json-render-diagnostics"]
    host = None
    if profile == "gitbox":
        _, sources = prepare(ROOT, work)
        _, provider = prepare_aws_lc.prepare(ROOT, work)
        sources.extend(provider)
        for source in sources:
            copy(source, stage / source.relative_to(work))
        cargo.append("--workspace")
        host = HostLibraries(records == "direct")
        if host.direct:
            cargo.extend(DIRECT_FEATURES)
    else:
        cargo.extend(["-p", "rustv_std"])
    collect_cargo(cargo, env, stage, host)
    if profile == "gitbox":
        subprocess.run([*common, "-Aunused", "-Anonstandard_style", "--crate-type=rlib",
                        "--crate-name", "rustv_lantern", "--extern", f"rustv_std={stage / 'librustv_std.rlib'}",
                        "--extern", f"rustv_modules={stage / 'librustv_modules.rlib'}",
                        "-L", f"dependency={stage}",
                        "-L", f"dependency={stage / 'stdlib-deps'}", work / "lantern.rs",
                        "-o", stage / "librustv_lantern.rlib"], env=env, check=True)
        copy(work / ("rustv-import" + exe), stage / ("rustv-import" + exe))


def bundle(args, stage):
    prebuilt, target = args.prebuilt, args.target
    records = record_profile(args.profile, prebuilt, args.serde_records)
    exe = ".exe" if target == WINDOWS else ""
    toolchain = args.toolchain
    if toolchain is None:
        if prebuilt:
            raise ValueError("--prebuilt requires --toolchain for the target-native backend")
        toolchain = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    toolchain = toolchain.resolve()
    compiler = toolchain / "bin" / ("rustc" + exe)
    add_backend(toolchain, stage, target)
    components = add_native_inputs(args.inputs, stage)
    if target == MACOS and not (stage / "backend/sysroot/usr/lib/libSystem.tbd").is_file():
        raise ValueError("the macOS SDK requires an explicitly sourced libSystem.tbd in --inputs")
    core = args.profile == "core"
    libraries = ["librustv_std.rlib"] if core else [
        *(f"lib{name}.rlib" for name in LIBRARIES), "packages/libgitbox_storage.rlib"]
    drivers = ["rustv1" + exe] if core else ["rustv1" + exe, "rustv-import" + exe]
    if prebuilt:
        version = (prebuilt / "toolchain.id").read_text()
        if "host: " + target not in version.splitlines():
            raise ValueError("target-host compiler identity missing from prebuilt/toolchain.id")
        for name in libraries + drivers:
            copy(prebuilt / name, stage / name)
        shutil.copytree(prebuilt / "stdlib-deps", stage / "stdlib-deps")
        if not core:
            shutil.copytree(prebuilt / "sources", stage / "sources", dirs_exist_ok=True)
            manifest = prebuilt / "packages/host-libraries.txt"
            if manifest.is_file():
                copy(manifest, stage / "packages/host-libraries.txt")
    else:
        version = subprocess.check_output([compiler, "-vV"], text=True)
        native_build(stage, args.work.resolve() / target, target, args.profile, compiler, version, records)
    for name in drivers:
        machine(stage / name, target)
    macros = []
    for dep in (stage / "stdlib-deps").iterdir():
        if dep.is_file() and dep.suffix == (".dll" if target == WINDOWS else ".dylib"):
            machine(dep, target)
            macros.append(dep.name)
        elif not dep.is_file() or dep.suffix != ".rlib":
            raise ValueError(f"unexpected target dependency {dep.name}")
    check_record_artifacts(records, (stage / "stdlib-deps").iterdir())
    if not core:
        shutil.copytree(ROOT / "ports/gitbox", stage / "ports/gitbox",
                        ignore=shutil.ignore_patterns("target", ".rustv", "__pycache__"))
        copy(ROOT / "tools/cargo_build.py", stage / "cargo_build.py")
        for name in ("native_pack.py", "native_pack.rv", "native_libraries.py", "native_test.rv"):
            copy(ROOT / "tools" / name, stage / name)
        for lock in ("stdlib/Cargo.lock", "tools/rust-import/Cargo.lock"):
            copy(ROOT / lock, stage / "sources/locks" / lock)
        shutil.copytree(ROOT / "docs", stage / "docs")
    for name in ("VERSION", "README.md", *PROJECT_NOTICES):
        copy(ROOT / name, stage / name)
    (stage / "sdk.version").write_text(version.rstrip() + "\n" +
        "".join(f"{sha(stage / name)}  {name}\n" for name in libraries))
    (stage / "native-sdk.json").write_text(json.dumps({
        "format": 1, "target": target, "profile": args.profile, "compiler": version.splitlines(),
        "records": records, "proc_macros": sorted(macros), "components": components
    }, indent=2) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--target", choices=[WINDOWS, MACOS], required=True)
    parser.add_argument("--profile", choices=["core", "gitbox"], default="gitbox")
    parser.add_argument("--serde-records", action="store_true",
                        help="include Serde support for Gitbox kits used by Rust hosts")
    parser.add_argument("--output", type=Path, required=True, help="new SDK directory")
    parser.add_argument("--archive", type=Path, help="also create a new .tar.gz archive")
    parser.add_argument("--toolchain", type=Path, help="native Rust host sysroot with rustc, rust-std and target linker")
    parser.add_argument("--prebuilt", type=Path, help="verified target library and driver directory for cross assembly")
    parser.add_argument("--inputs", type=Path, help="manifest for redistributable native files, licenses and sources")
    parser.add_argument("--work", type=Path, default=ROOT / "build/native-sdk-work", help="reusable native build cache")
    args = parser.parse_args()
    output = args.output.resolve()
    if output.exists() or (args.archive and args.archive.exists()):
        parser.error("output and archive paths must be new")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp:
        stage = Path(tmp) / "sdk"
        stage.mkdir()
        bundle(args, stage)
        if args.archive:
            args.archive.parent.mkdir(parents=True, exist_ok=True)
            with tempfile.TemporaryDirectory(dir=args.archive.parent) as arc_temp:
                archive = Path(arc_temp) / "sdk.tar.gz"
                with tarfile.open(archive, "w:gz", compresslevel=3) as stream:
                    for path in sorted(stage.iterdir()):
                        stream.add(path, arcname=path.name)
                archive.rename(args.archive)
        stage.rename(output)


if __name__ == "__main__":
    main()
