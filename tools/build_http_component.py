# SPDX-License-Identifier: GPL-3.0-only
"""Build an optional HTTP client for the matching native portable release kit."""

import argparse
import os
from pathlib import Path
import shutil
import subprocess

from build_portable_sdk import BUILD, ROOT, cargo_events, library_options
from package_portable_release import HOSTS, add_notices
from sdk_component import dependency, distribute
import sdk_packages


def libraries(kit, host, stage):
    """Keep the extra target libraries, with Cargo's exact crate disambiguators."""
    generated = BUILD / "portable-generated" / host
    if not (generated / "scanner.rs").is_file():
        raise ValueError("build the native portable SDK in this checkout first")
    env = dict(os.environ, RUSTV_CORE_DIR=str(generated))
    for source in generated.glob("*.rs"):
        env["RUSTV_" + source.stem.upper() + "_RS"] = str(source)
    directory = BUILD / "portable-target"
    added = stage / "deps"
    added.mkdir()
    base = kit / "stdlib-deps"
    # An ordinary kit must not acquire an executor through the optional
    # client. Data kits must reuse their exact thread-local host runtime.
    data = "data-libs" in (kit / "sdk.version").read_text(encoding="utf-8").splitlines()
    selected = library_options(sdk_packages.RELEASE, target=host, data_libs=data, http=True)
    runtime = dependency(kit, "tokio").name if data else None
    extra = {}
    required = {"rustls"}
    if "-linux-" not in host:
        required.add("rustls_platform_verifier")
    for event in cargo_events("stdlib/Cargo.toml", directory, env, "-p", "rustv_modules",
                              *selected, "--no-default-features",
                              "--target", host):
        if event["reason"] == "build-script-executed" and "-windows-" in host:
            for search in event["linked_paths"]:
                if search.startswith("native="):
                    for pattern in ("libwindows.*.a", "windows.*.lib"):
                        for path in Path(search.removeprefix("native=")).glob(pattern):
                            if not (base / path.name).exists():
                                shutil.copy2(path, added)
        if event["reason"] != "compiler-artifact":
            continue
        name = event["target"]["name"]
        if name in {"rustv_modules", "rustv_std"} or name in sdk_packages.RELEASE:
            continue
        for file in map(Path, event["filenames"]):
            if file.suffix == ".rlib" and file.is_relative_to(directory / host):
                if name == "tokio" and not data:
                    raise ValueError("unexpected Tokio dependency in the native HTTP client")
                if name == "tokio" and file.name != runtime:
                    raise ValueError(f"HTTP client requires {file.name} but the kit has {runtime}")
                if name in required:
                    extra[name] = file
            elif ("proc-macro" not in event["target"]["kind"]
                  or file.suffix not in {".dll", ".so", ".dylib"}):
                continue
            if not (base / file.name).is_file():
                shutil.copy2(file, added)
    if missing := required - extra.keys():
        raise ValueError(f"missing HTTP client dependencies {sorted(missing)}")
    return extra


def assemble(kit, host, stage, work):
    extra = libraries(kit, host, stage)
    externs = dict(extra, rustv_std=kit / "librustv_std.rlib",
                   rustv_modules=kit / "librustv_modules.rlib")
    args = [arg for name, library in sorted(externs.items()) for arg in ("--extern", f"{name}={library}")]
    subprocess.run(["rustc", "--edition=2021", "--crate-type=rlib", "--crate-name=rustv_http",
                    "--cfg", "rustv_http_component",
                    "--target", host, "-Copt-level=2", "-L", kit, "-L", kit / "stdlib-deps",
                    "-L", stage / "deps", *args, BUILD / "portable-generated" / host / "http_component.rs",
                    "-o", stage / "librustv_http.rlib"], check=True, cwd=ROOT,
                   env=dict(os.environ, RUSTV_CORE_DIR=str(BUILD / "portable-generated" / host)))
    add_notices(stage, ("stdlib",))
    shutil.copy2(ROOT / "LICENSE", stage)
    shutil.copy2(ROOT / "VERSION", stage)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kit", type=Path)
    parser.add_argument("host", choices=HOSTS)
    parser.add_argument("--output", type=Path, default=BUILD / "dist")
    args = parser.parse_args()
    distribute(args.kit.resolve(), args.host, args.output.resolve(), "http", assemble)
