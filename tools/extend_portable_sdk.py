# SPDX-License-Identifier: GPL-3.0-only
"""Add selected SDK bindings using only the libraries in a trusted portable kit."""

import argparse
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import tomllib

import sdk_packages

ROOT = Path(__file__).resolve().parents[1]
SUFFIX = ".exe" if os.name == "nt" else ""


def package(name):
    if not re.fullmatch("[a-z][a-z0-9_]*", name):
        raise ValueError(f"invalid package name: {name!r}")
    path = ROOT / "stdlib/packages" / name
    manifest = tomllib.loads((path / "Cargo.toml").read_text(encoding="utf-8"))
    info = manifest["package"]
    metadata = info.get("metadata", {}).get("rustv", {})
    # Reuse the SDK's existing filesystem library on exactly the targets
    # that use it. Never try to evaluate arbitrary Cargo feature tables.
    fs_gate = None
    if targets := manifest.get("target"):
        allowed = {"dependencies": {"rustv_sys": {"path": "../../../native"}}}
        if name == 'pressure_metrics' and targets == {'cfg(target_os = "linux")': allowed}:
            fs_gate = 'target_os="linux"'
        else:
            raise ValueError(f"{name} needs a normal SDK build")
    binding = entry = "lib.rs"
    allowed_keys = {"package", "lib", "dependencies", "target"}
    dependencies = manifest.get("dependencies", {})
    if name in sdk_packages.NATIVE_PACKAGES:
        binding = "lib.rv"
        entry = "../../../bootstrap/native_package.rs"
        allowed_keys.add("lints")
        policy = {"unsafe_code": "forbid"}
        if name == "clock_metrics":
            # The Linux timex query is the only FFI operation in this extension.
            # A normal installed clock reader needs no coverage runtime.
            policy = {"unsafe_code": "deny", "unsafe_op_in_unsafe_fn": "deny"}
            if dependencies != {"rustv_std": {"path": "../..", "optional": True}}:
                raise ValueError(f"{name} needs a normal SDK build")
            dependencies = {}
        if manifest.get("lints") != {"rust": policy}:
            raise ValueError(f"{name} needs a normal SDK build")
    if (info["name"] != name or metadata.get("portable") is not True
            or metadata.get("precompiled-deps") is not True
            or set(manifest) - allowed_keys
            or manifest.get("lib") != {"path": entry}
            or "build" in info or (path / "build.rs").exists()):
        raise ValueError(f"{name} needs a normal SDK build")
    return (path / binding, info["edition"], sorted(dependencies),
            metadata.get("compatible-sdk-versions", []), fs_gate)


def library(pack, name):
    if not re.fullmatch("[a-z][a-z0-9_]*", name):
        raise ValueError(f"unsupported library name: {name!r}")
    if name in ("rustv_std", "rustv_modules"):
        path = pack / f"lib{name}.rlib"
        if path.is_file():
            return path
    else:
        candidates = list((pack / "stdlib-deps").glob(f"lib{name}-*.rlib"))
        if len(candidates) == 1 and candidates[0].is_file():
            return candidates[0]
    raise ValueError(f"need exactly one precompiled {name} library in {pack}")


def legacy_pressure(pack, flags, driver, work, manifest):
    """Leave the installed 0.0.2 system library intact. Add just the missing calls."""
    deps = pack / "stdlib-deps"
    output = deps / "librustv_linux-002.rlib"
    if any(deps.glob("librustv_linux-*.rlib")):
        raise ValueError(f"unexpected Linux helper in 0.0.2 kit {pack}")
    args = list(flags)
    args[args.index("--crate-name") + 1] = "rustv_linux"
    for name in ("rustv_sys_open", "rustv_sys_linux"):
        lower(driver, sdk_packages.SYSTEM_HOST[name], work / (name + ".rs"))
    env = dict(os.environ, RUSTV_CORE_DIR=str(work.resolve()))
    subprocess.run([*args, work / "rustv_sys_linux.rs", "-o", output], env=env, check=True)
    with output.open("rb") as file:
        digest = hashlib.file_digest(file, "sha256").hexdigest()
    manifest.append(f"{digest}  {output.relative_to(pack).as_posix()}")
    return output


def legacy_temporary(pack, flags, driver, work, manifest):
    """Build the RustV staging helper missing from a 0.0.2 SQLite kit."""
    generated = work / "file_identity.rs"
    if not generated.exists():
        subprocess.run([driver, "emit-sync", *sdk_packages.IDENTITY_SOURCES, "-o", generated],
                       check=True)
    for name, source in sdk_packages.TEMPORARY_HOST.items():
        lower(driver, source, work / (name + ".rs"))
    legacy_library(pack, flags, work, manifest, "rustv_temp")


def legacy_library(pack, flags, work, manifest, name, extra=()):
    """Compile a missing native RustV helper for the pack's target and record its digest."""
    env = dict(os.environ, RUSTV_CORE_DIR=str(work), CARGO_PKG_NAME=name)
    args = list(flags)
    args[args.index("--crate-name") + 1] = name
    deps = pack / "stdlib-deps"
    output = deps / f"lib{name}-002.rlib"
    if output.exists() or any(deps.glob(f"lib{name}-*.rlib")):
        raise ValueError(f"unexpected {name} library in 0.0.2 kit {pack}")
    subprocess.run([*args, *extra, ROOT / "bootstrap/native_library.rs", "-o", output],
                   env=env, check=True)
    with output.open("rb") as file:
        digest = hashlib.file_digest(file, "sha256").hexdigest()
    manifest.append(f"{digest}  {output.relative_to(pack).as_posix()}")


def lower(driver, source, output):
    """Lower an SDK adapter once, including for kits older than the project command."""
    if output.exists():
        return
    importer = driver.with_name("rustv-import" + SUFFIX)
    if not importer.is_file():
        importer = ROOT / "build" / ("rustv-import" + SUFFIX)
    if not importer.is_file():
        raise ValueError("Build the project importer with make build/rustv-import to add RustV packages")
    with output.open("wb") as out:
        subprocess.run([importer, "--project", "lower", source], stdout=out, check=True)


def extend(pack, compiler, identity, packages, driver, work):
    version = (ROOT / "VERSION").read_text(encoding="utf-8").strip()
    manifest = pack / "sdk.version"
    lines = manifest.read_text(encoding="utf-8").splitlines()
    installed = (pack / "VERSION").read_text(encoding="utf-8").strip()
    if lines[:len(identity)] != identity or lines.count("portable") != 1:
        raise ValueError(f"incompatible portable SDK in {pack}")
    targets = [row[8:] for row in lines if row.startswith("target: ")]
    if len(targets) != 1 or not re.fullmatch("[a-z0-9_]+[-a-z0-9_.]*", targets[0]):
        raise ValueError(f"invalid target in {pack}")
    target = targets[0]
    destination = pack / "packages"
    destination.mkdir(exist_ok=True)
    target_cfg = None
    for name, (source, edition, dependencies, compatible, fs_gate) in packages.items():
        if installed != version and installed not in compatible:
            raise ValueError(f"{name} does not support SDK version {installed}")
        output = destination / f"lib{name}.rlib"
        relative = output.relative_to(pack).as_posix()
        if output.exists() or any(line.endswith("  " + relative) for line in lines):
            raise ValueError(f"{name} already installed in {pack}")
        args = [compiler, "--edition", edition, "--target", target, "--crate-type", "rlib",
                "--crate-name", name, "-C", "opt-level=2", "-L", pack, "-L", pack / "stdlib-deps"]
        if "target-std" in lines:
            # The driver and rustc stay on the host. An exported pack carries
            # the foreign target's standard library, even on a native-only kit.
            root = pack / "target-std"
            libs = root / "lib/rustlib" / target / "lib"
            if not any(p.is_file() for p in libs.glob("libstd-*.rlib")):
                raise ValueError(f"missing target standard library in {libs}")
            args.extend(["--sysroot", root])
        flags = args.copy()
        if name == "sqlite_store" and installed == "0.0.2":
            # Check all supplied libraries before building either helper. Keep
            # the SQLite engine already linked by the original snapshot package.
            engine = library(pack, "libsqlite3_sys")
            library(pack, "rustv_modules")
            library(pack, "rustv_std")
            lower(driver, ROOT / sdk_packages.PACKAGE_SUPPORT["rustv_sqlite"], work / "rustv_sqlite.rs")
            legacy_library(pack, flags, work, lines, "rustv_sqlite",
                           ["--cfg", "rustv_legacy_sqlite", "--extern", f"libsqlite3_sys={engine}"])
            legacy_temporary(pack, flags, driver, work, lines)
        for dep in dependencies:
            args.extend(["--extern", f"{dep}={library(pack, dep)}"])
        if fs_gate is not None:
            if target_cfg is None:
                target_cfg = subprocess.check_output(
                    [compiler, "--print", "cfg", "--target", target], text=True
                ).splitlines()
            if fs_gate in target_cfg:
                system = (legacy_pressure(pack, flags, driver, work, lines) if installed == "0.0.2"
                          else library(pack, "rustv_sys"))
                args.extend(["--extern", f"rustv_sys={system}"])
        env = os.environ.copy()
        if source.suffix == ".rv":
            adapter = work / f"pkg_{name}.rs"
            lower(driver, source, adapter)
            env.update(CARGO_MANIFEST_DIR=str(source.parent), RUSTV_CORE_DIR=str(work))
            source = adapter
            if name == "clock_metrics":
                args.extend(["-Dunsafe-code", "-Dunsafe-op-in-unsafe-fn"])
            else:
                args.extend(["-F", "unsafe-code"])
        for stem in {
                "directory_reader": ("entry_stamp", "read_prefix"),
                "file_metadata": ("entry_stamp",),
                "pressure_metrics": ("read_prefix", "sample_text", "pressure_metrics_scope", "pressure_metrics_linux"),
                "sqlite_store": ("sqlite_binding",),
        }.get(name, ()):
            lower(driver, ROOT / sdk_packages.PACKAGE_SUPPORT[stem], work / f"{stem}.rs")
        # Translate once with the installed driver, including 0.0.2, and
        # share the source across targets. Keep the formatter out of readers.
        kernel = {
            "clock_metrics": "clock_state",
            "directory_reader": "directory_batch",
            "file_metadata": "file_time",
            "pressure_metrics": "pressure_scope",
            "sqlite_store": "sqlite_policy",
        }.get(name)
        if kernel:
            generated = work / f"{kernel}.rs"
            if not generated.exists():
                if kernel == "file_time":
                    sources = sdk_packages.FILE_TIME_SOURCES
                elif kernel == "directory_batch":
                    sources = sdk_packages.DIRECTORY_SOURCES
                elif kernel == "pressure_scope":
                    sources = [sdk_packages.core_source(kernel), *sdk_packages.METRIC_SOURCES]
                else:
                    sources = [sdk_packages.core_source(kernel)]
                subprocess.run([driver, "emit-sync", *sources, "-o", generated], check=True)
            env["RUSTV_CORE_DIR"] = str(work)
        if name == "gzip":
            lower(driver, ROOT / "stdlib/modules/compression/gzip_memory.rv", work / "gzip_memory.rs")
            limits = work / "codec_buffers.rs"
            if not limits.exists():
                subprocess.run([driver, "emit-sync", sdk_packages.core_source("codec_buffers"),
                                "-o", limits], check=True)
            codec = work / "compression.rs"
            if not codec.exists():
                subprocess.run([driver, "emit-sync", "--slices", *sdk_packages.COMPRESSION_SOURCES,
                                "-o", codec], check=True)
            env["RUSTV_CORE_DIR"] = str(work)
        subprocess.run([*args, source, "-o", output], check=True, env=env)
        with output.open("rb") as file:
            digest = hashlib.file_digest(file, "sha256").hexdigest()
        lines.append(f"{digest}  {relative}")
        print(f"{target} {name} {digest}")
    manifest.write_text("\n".join(lines) + "\n", encoding="utf-8")


def prepare(sdk, output, names, *, sdk_root=None):
    sdk = sdk.resolve(strict=True)
    source = sdk if sdk_root is None else sdk_root.resolve(strict=True)
    output = output.absolute()
    if (output.exists() or output.is_symlink() or output.resolve().is_relative_to(sdk)
            or output.resolve().is_relative_to(source)):
        raise ValueError("choose a new output directory outside the original SDK and target packs")
    packages = {name: package(name) for name in names}
    if not packages or len(packages) != len(names):
        raise ValueError("select one or more distinct packages")
    driver = sdk / ("rustv1" + SUFFIX)
    if not driver.is_file():
        raise ValueError(f"missing portable driver in {sdk}")
    if sdk_root is not None:
        # Validate the host, compiler and SDK version before copying an export.
        subprocess.run([driver, "targets", "--sdk-root", source], check=True, stdout=subprocess.DEVNULL)
    compiler = sdk / "toolchain/rust/bin" / ("rustc" + SUFFIX) if (sdk / "toolchain").is_dir() else "rustc"
    identity = subprocess.check_output([compiler, "-vV"], text=True).splitlines()
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".extended-", dir=output.parent) as directory:
        stage = Path(directory) / "kit"
        shutil.copytree(source, stage)
        root = stage / "targets" if sdk_root is None and (stage / "targets").is_dir() else stage
        # Like rustv targets, skip component notices beside the actual packs.
        packs = [root] if (root / "sdk.version").is_file() else sorted(
            p for p in root.iterdir() if (p / "sdk.version").is_file())
        if not packs:
            raise ValueError("empty portable SDK")
        for pack in packs:
            extend(pack, compiler, identity, packages, driver, Path(directory))
        stage.rename(output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", required=True, type=Path, help="host SDK with the matching compiler")
    parser.add_argument("--sdk-root", type=Path,
                        help="copy and extend these external packs instead of the host SDK")
    parser.add_argument("--package", required=True, action="append", metavar="NAME")
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    try:
        prepare(args.sdk, args.output, args.package, sdk_root=args.sdk_root)
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        parser.error(str(error))
