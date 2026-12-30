"""Collect Cargo library artifacts into a relocatable rustc search directory."""

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from prepare_libgit2 import prepare
import prepare_aws_lc
import vendor_sdk
import sqlite_source
import sdk_packages

def install_library(source, destination):
    # A concurrent rustc process may have the previous rlib memory mapped.
    # Publish a complete replacement inode instead of truncating the live file.
    with tempfile.NamedTemporaryFile(dir=destination.parent, delete=False) as out:
        staging = Path(out.name)
    try:
        shutil.copy2(source, staging)
        staging.replace(destination)
    finally:
        staging.unlink(missing_ok=True)


def storage_manifest(port, destination):
    """Record the Gitbox sources that contribute to the compiled SDK package."""
    sources = [port / "training_text.rv", *(port / "storage").rglob("*.rv")]
    with tempfile.NamedTemporaryFile(mode="w", dir=destination.parent, delete=False) as out:
        for source in sorted(sources):
            digest = hashlib.sha256(source.read_bytes()).hexdigest()
            out.write(f"{digest}  {source.relative_to(port)}\n")
    manifest = Path(out.name)
    manifest.chmod(0o644)
    manifest.replace(destination)


parser = argparse.ArgumentParser(description=__doc__)
profile = parser.add_mutually_exclusive_group()
profile.add_argument("--direct-records", action="store_true",
                     help="stage a separate native RustV SDK in build/direct-sdk")
profile.add_argument("--serde-records", action="store_true",
                     help="stage Rust host compatibility libraries in build/serde-sdk")
options = parser.parse_args()
direct = not options.serde_records
root = Path(__file__).resolve().parents[1]
build = root / "build"
sdk = build / "serde-sdk" if options.serde_records else build / "direct-sdk" if options.direct_records else build
deps = sdk / "stdlib-deps"
deps.mkdir(parents=True, exist_ok=True)
_, source_files = prepare(root, build)
_, provider_files = prepare_aws_lc.prepare(root, build)
source_files.extend(provider_files)
bindings = vendor_sdk.bindings(build)
source_files.extend(vendor_sdk.bundled(build))
engine = build / "sources/sqlite3.c.xz"
vendor_sdk.install(engine, sqlite_source.archive_bytes())
source_files.append(engine)
command = [
    "cargo",
    "build",
    "--workspace",
    "--locked",
    "--offline",
    "--config",
    str(build / "vendor.toml"),
    "--manifest-path",
    str(root / "stdlib/Cargo.toml"),
    "--target-dir",
    str(sdk / "cargo"),
    "--message-format=json-render-diagnostics",
]
if direct:
    command.extend(sdk_packages.DIRECT_FEATURES)
env = {
    **os.environ,
    "RUSTV_CORE_DIR": str(build),
    "RUSTV_GLOB_RS": str(build / "glob.rs"),
    "RUSTV_TIME_RS": str(build / "time.rs"),
    "RUSTV_GITBOX_RESEARCH_RS": str(build / "gitbox_research.rs"),
    "RUSTV_GITBOX_CHECKOUTS_RS": str(build / "gitbox_checkouts.rs"),
    "RUSTV_GITBOX_BINARY_RS": str(build / "gitbox_binary.rs"),
    "RUSTV_GITBOX_METADATA_RS": str(build / "gitbox_metadata.rs"),
    "RUSTV_GITBOX_RECEIPTS_RS": str(build / "gitbox_receipts.rs"),
    "RUSTV_GITBOX_TRAINING_TEXT_RS": str(build / "gitbox_training_text.rs"),
}
# The release SDK carries the complete offline source mirror and notices.
# Both additional local kits reference the same shared build directory.
artifacts = [str(path.relative_to(build)) for path in source_files] if sdk == build else []
saw_git = False
saw_provider = False
compiled = set()
host = sdk_packages.HostLibraries(direct)
binding_paths = {path: name for name, path in bindings.items()}
# Cargo must resolve these adapters to the same local implementations
# that we ship and measure. A registry package with the same name is not
# an equivalent input.
local_sources = {name.replace("-", "_"): root / sdk_packages.PACKAGE_SUPPORT[name]
               for name in ("aws-lc-rs", "rustls-pki-types", "untrusted", "zeroize", "subtle", "once_cell",
                            "itoa", "memchr", "zmij", "serde", "serde_core", "serde_json")}
local_sources["rustv_tls"] = root / sdk_packages.PACKAGE_SUPPORT["rustv_tls"]
local_sources["webpki"] = root / sdk_packages.PACKAGE_SUPPORT["rustls-webpki"]
local_sources["bytes"] = root / sdk_packages.PACKAGE_SUPPORT["pkg_bytes"]
local_sources["tokio"] = root / sdk_packages.PACKAGE_SUPPORT["tokio"]
local_sources["tokio_macros"] = root / sdk_packages.PACKAGE_SUPPORT["tokio-macros"]
local_sources["unicode_ident"] = root / sdk_packages.PACKAGE_SUPPORT["unicode-ident"]
local_sources["pin_project_lite"] = root / sdk_packages.PACKAGE_SUPPORT["pin-project-lite"]
local_sources["serde_derive"] = root / sdk_packages.PACKAGE_SUPPORT["serde_derive"]
for line in subprocess.check_output(command, text=True, env=env).splitlines():
    event = json.loads(line)
    if event["reason"] == "compiler-artifact":
        host.collect(event)
        manifest = Path(event["manifest_path"]).resolve()
        if manifest.parent in binding_paths and "lib" in event["target"]["kind"]:
            compiled.add(binding_paths[manifest.parent])
        if manifest.parent.parent != build / "registry":
            if not (manifest.is_relative_to(root / "stdlib") or manifest == root / "native/Cargo.toml"):
                raise RuntimeError(f"unexpected SDK dependency source: {manifest}")
        target = event["target"]["name"]
        if target in local_sources and manifest != local_sources[target].with_name("Cargo.toml"):
            raise RuntimeError(f"Cargo compiled an unexpected adapter for {target}: {manifest}")
        if event["target"]["name"] == "aws_lc_sys":
            if manifest != root / "stdlib/aws_lc_driver/Cargo.toml":
                raise RuntimeError("Cargo compiled an unexpected AWS-LC adapter")
            saw_provider = True
        if event["target"]["name"] == "rustv_git":
            if manifest != root / "stdlib/git_driver/Cargo.toml":
                raise RuntimeError("Cargo compiled an unexpected Git driver")
            saw_git = True
        for file in map(Path, event["filenames"]):
            if target in sdk_packages.WORKSPACE and file.suffix == ".rlib":
                dest = sdk / "packages" / f"lib{target}.rlib"
                dest.parent.mkdir(exist_ok=True)
                install_library(file, dest)
                artifacts.append(str(dest.relative_to(sdk)))
                continue
            if file.suffix in {".so", ".dylib", ".dll", ".rlib"} and event["target"][
                "name"
            ] not in {"rustv_std", "rustv_modules", "rustv_audio", "rustv_parquet"}:
                dest = deps / host.installed_name(file)
                artifacts.append(str(dest.relative_to(sdk)))
                if (
                    not dest.exists()
                    or dest.stat().st_mtime_ns != file.stat().st_mtime_ns
                ):
                    install_library(file, dest)
if not saw_provider:
    raise RuntimeError("Cargo did not report the SDK AWS-LC adapter")
if not saw_git:
    raise RuntimeError("Cargo did not report the SDK Git driver")
if missing := bindings.keys() - compiled:
    raise RuntimeError(f"missing SDK crate artifacts: {sorted(missing)}")
for name in ["rustv_std", "rustv_modules", "rustv_audio", "rustv_parquet"]:
    install_library(sdk / f"cargo/debug/lib{name}.rlib", sdk / f"lib{name}.rlib")

manifest = sdk / "packages/gitbox_storage.sha256"
storage_manifest(root / "ports/gitbox", manifest)
artifacts.append(str(manifest.relative_to(sdk)))

manifest = sdk / "packages/host-libraries.txt"
libraries = host.manifest()
with tempfile.NamedTemporaryFile(mode="w", dir=manifest.parent, delete=False) as out:
    out.write(libraries)
Path(out.name).chmod(0o644)
Path(out.name).replace(manifest)
artifacts.append(str(manifest.relative_to(sdk)))

sdk_packages.publish_dependencies(sdk, artifacts)
