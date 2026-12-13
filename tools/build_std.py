"""Collect Cargo library artifacts into a relocatable rustc search directory."""

import hashlib
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from prepare_libgit2 import prepare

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
    sources = [port / "training_text.rv", *port.glob("storage/*.rv"), *port.glob("storage/*.rs")]
    with tempfile.NamedTemporaryFile(mode="w", dir=destination.parent, delete=False) as out:
        for source in sorted(sources):
            digest = hashlib.sha256(source.read_bytes()).hexdigest()
            out.write(f"{digest}  {source.relative_to(port)}\n")
    manifest = Path(out.name)
    manifest.chmod(0o644)
    manifest.replace(destination)


root = Path(__file__).resolve().parents[1]
build = root / "build"
deps = build / "stdlib-deps"
deps.mkdir(parents=True, exist_ok=True)
libgit2_source, source_files = prepare(root, build)
command = [
    "cargo",
    "build",
    "--workspace",
    "--locked",
    "--config",
    "paths=" + json.dumps([str(libgit2_source)]),
    "--manifest-path",
    str(root / "stdlib/Cargo.toml"),
    "--target-dir",
    str(build / "cargo"),
    "--message-format=json-render-diagnostics",
]
env = {
    **os.environ,
    "RUSTV_CSV_RS": str(build / "csv.rs"),
    "RUSTV_GLOB_RS": str(build / "glob.rs"),
    "RUSTV_TIME_RS": str(build / "time.rs"),
    "RUSTV_GITBOX_RESEARCH_RS": str(build / "gitbox_research.rs"),
    "RUSTV_GITBOX_CHECKOUTS_RS": str(build / "gitbox_checkouts.rs"),
    "RUSTV_GITBOX_BINARY_RS": str(build / "gitbox_binary.rs"),
    "RUSTV_GITBOX_TRAINING_TEXT_RS": str(build / "gitbox_training_text.rs"),
    "RUSTV_LIBGIT2_WORKTREE_MODES": "1",
}
# The SDK's selector is implemented by its vendored libgit2.
env.pop("LIBGIT2_NO_VENDOR", None)
artifacts = [str(path.relative_to(build)) for path in source_files]
saw_libgit2 = False
for line in subprocess.check_output(command, text=True, env=env).splitlines():
    event = json.loads(line)
    if event["reason"] == "compiler-artifact":
        if event["target"]["name"] == "libgit2_sys":
            if Path(event["target"]["src_path"]).resolve() != libgit2_source / "lib.rs":
                raise RuntimeError("Cargo compiled libgit2-sys outside the patched SDK source")
            saw_libgit2 = True
        for file in map(Path, event["filenames"]):
            name = event["target"]["name"]
            if name in {"gitbox_storage", "sqlite"} and file.suffix == ".rlib":
                dest = build / "packages" / f"lib{name}.rlib"
                dest.parent.mkdir(exist_ok=True)
                install_library(file, dest)
                artifacts.append(str(dest.relative_to(build)))
                continue
            if file.suffix in {".so", ".dylib", ".dll", ".rlib"} and event["target"][
                "name"
            ] not in {"rustv_std", "rustv_modules", "rustv_audio", "rustv_parquet"}:
                dest = deps / file.name
                artifacts.append(str(dest.relative_to(build)))
                if (
                    not dest.exists()
                    or dest.stat().st_mtime_ns != file.stat().st_mtime_ns
                ):
                    install_library(file, dest)
if not saw_libgit2:
    raise RuntimeError("Cargo did not report the patched libgit2-sys artifact")
for name in ["rustv_std", "rustv_modules", "rustv_audio", "rustv_parquet"]:
    install_library(build / f"cargo/debug/lib{name}.rlib", build / f"lib{name}.rlib")

manifest = build / "packages/gitbox_storage.sha256"
storage_manifest(root / "ports/gitbox", manifest)
artifacts.append(str(manifest.relative_to(build)))

with tempfile.NamedTemporaryFile(mode="w", dir=build, delete=False) as out:
    out.write("\n".join(sorted(set(artifacts))) + "\n")
Path(out.name).replace(build / "sdk-deps.list")
