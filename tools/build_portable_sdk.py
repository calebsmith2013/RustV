# SPDX-License-Identifier: GPL-3.0-only
"""Build a native driver with a precompiled, standard-only SDK for one target."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib


ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
SUFFIX = ".exe" if os.name == "nt" else ""
LIBRARIES = {"rustv_std", "rustv_modules"}


def build_drivers(sdk, target):
    env = dict(os.environ, RUSTV_PORTABLE_TARGET=target)
    command = ["rustc", "--edition=2021", "--cfg", "portable_sdk", "bootstrap/compiler.rs"]
    seed = sdk / ("rustv0" + SUFFIX)
    subprocess.run([*command, "-o", seed], cwd=ROOT, env=env, check=True)
    # Stable paths keep Cargo's tracking of the generated modules useful.
    generated = BUILD / "portable-generated" / target
    generated.mkdir(parents=True, exist_ok=True)
    for source, modules in [
        ("compiler", ("scanner", "expressions", "types", "records")),
        ("core", ("csv", "glob", "time")),
    ]:
        for name in modules:
            output = generated / (name + ".rs")
            subprocess.run([seed, "emit-module", ROOT / source / (name + ".rv"), "-o", output],
                           check=True)
            env["RUSTV_" + name.upper() + "_RS"] = str(output)
    subprocess.run([*command, "--cfg", "rv_scanner", "-o", sdk / ("rustv1" + SUFFIX)],
                   cwd=ROOT, env=env, check=True)
    return env


def cargo_events(manifest, directory, env, *options):
    command = ["cargo", "build", "--manifest-path", manifest, "--locked",
               "--message-format=json-render-diagnostics", "--target-dir", directory, *options]
    for line in subprocess.check_output(command, cwd=ROOT, env=env, text=True).splitlines():
        yield json.loads(line)


def portable_packages():
    for path in (ROOT / "stdlib/packages").glob("*/Cargo.toml"):
        with path.open("rb") as manifest:
            package = tomllib.load(manifest)["package"]
        if package.get("metadata", {}).get("rustv", {}).get("portable") is True:
            yield package["name"]


def install_libraries(sdk, target, env, packages):
    directory = BUILD / "portable-target"
    deps = sdk / "stdlib-deps"
    deps.mkdir()
    if packages:
        (sdk / "packages").mkdir()
    selected = [arg for name in sorted(packages) for arg in ("-p", name)]
    # Cargo reports host build dependencies alongside the target's libraries.
    # Only proc macros run on the host when compiling applications.
    for event in cargo_events("stdlib/Cargo.toml", directory, env, "-p", "rustv_modules",
                              *selected, "--no-default-features", "--target", target):
        if event["reason"] == "build-script-executed" and "-windows-" in target:
            # windows-targets exposes versioned import libraries through
            # rustc-link-search. They are not bundled inside its rlibs.
            for search in event["linked_paths"]:
                if search.startswith("native="):
                    directory_path = Path(search.removeprefix("native="))
                    for pattern in ("libwindows.*.a", "windows.*.lib"):
                        for file in directory_path.glob(pattern):
                            shutil.copy2(file, deps)
        if event["reason"] != "compiler-artifact":
            continue
        name = event["target"]["name"]
        for file in map(Path, event["filenames"]):
            if file.suffix == ".rlib" and file.is_relative_to(directory / target):
                if name in LIBRARIES:
                    dest = sdk / f"lib{name}.rlib"
                elif name in packages:
                    dest = sdk / "packages" / f"lib{name}.rlib"
                else:
                    dest = deps / file.name
            elif "proc-macro" in event["target"]["kind"] and file.suffix in {".dll", ".so", ".dylib"}:
                dest = deps / file.name
            else:
                continue
            shutil.copy2(file, dest)
    for name in LIBRARIES:
        if not (sdk / f"lib{name}.rlib").is_file():
            raise RuntimeError(f"missing {name} for {target}")
    for name in packages:
        if not (sdk / "packages" / f"lib{name}.rlib").is_file():
            raise RuntimeError(f"missing SDK package {name} for {target}")


def install_importer(sdk, host):
    # Explicitly request the host even if Cargo defaults to a cross target.
    for event in cargo_events("tools/rust-import/Cargo.toml", BUILD / "portable-import",
                              os.environ, "--target", host, "--release"):
        if event.get("executable") and event["target"]["name"] == "rustv-import":
            shutil.copy2(event["executable"], sdk)
            return
    raise RuntimeError("missing native Rust source importer")


def install_zig_wrappers(sdk, target, env):
    # cc-rs tracks CC and AR. Unique staging directories would otherwise
    # invalidate cached native libraries on every SDK build.
    generated = BUILD / "portable-generated" / target
    for tool in ("cc", "ar"):
        wrapper = generated / f"{target}-{tool}"
        shutil.copy2(ROOT / "tools/zig_linux.py", wrapper)
        wrapper.chmod(0o755)
        if tool == "cc":
            shutil.copy2(wrapper, sdk)
        env[tool.upper() + "_" + target.replace("-", "_")] = str(wrapper)


def main():
    version = subprocess.check_output(["rustc", "-vV"], text=True)
    host = next(line.split()[1] for line in version.splitlines() if line.startswith("host: "))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--target", default=host, help="Rust target triple, defaults to the host")
    parser.add_argument("--package", action="append", metavar="NAME", default=[],
                        help="include a portable workspace SDK package")
    parser.add_argument("--zig", action="store_true",
                        help="use Zig for GNU/Linux x86-64 or ARM64 targets on Unix hosts")
    parser.add_argument("--output", type=Path, help="new directory, defaults to build/portable/TARGET")
    args = parser.parse_args()
    packages = set(args.package)
    unknown = packages.difference(portable_packages())
    if unknown:
        parser.error("unavailable portable SDK package(s): " + ", ".join(sorted(unknown)))
    targets = subprocess.check_output(["rustc", "--print", "target-list"], text=True).splitlines()
    if args.target not in targets:
        parser.error(f"unknown Rust target {args.target!r}")
    if args.zig:
        if os.name != "posix" or args.target not in ("x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"):
            parser.error("--zig needs a Unix host and an x86-64 or ARM64 GNU/Linux target")
        if not shutil.which(os.environ.get("ZIG", "zig")):
            parser.error("install Zig on PATH or set ZIG to its executable")
    output = (args.output or BUILD / "portable" / args.target).absolute()
    if output.exists() or output.is_symlink():
        parser.error(f"choose a new SDK directory, {output} already exists")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".portable-", dir=output.parent) as directory:
        sdk = Path(directory) / "sdk"
        sdk.mkdir()
        env = build_drivers(sdk, args.target)
        if args.zig:
            install_zig_wrappers(sdk, args.target, env)
        install_libraries(sdk, args.target, env, packages)
        install_importer(sdk, host)
        for item in ("VERSION", "LICENSE"):
            shutil.copy2(ROOT / item, sdk)
        with (sdk / "sdk.version").open("w", encoding="utf-8") as manifest:
            manifest.write(version)
            print(f"target: {args.target}", file=manifest)
            print("portable", file=manifest)
            for file in sorted([*sdk.glob("lib*.rlib"), *sdk.glob("packages/lib*.rlib")]):
                with file.open("rb") as source:
                    digest = hashlib.file_digest(source, "sha256").hexdigest()
                print(f"{digest}  {file.relative_to(sdk).as_posix()}", file=manifest)
        # Check all the way through linking before publishing the SDK. This
        # also prepares the cross linker's runtime cache. Never run the output.
        example = "word_count.exe" if "-windows-" in args.target else "word_count"
        subprocess.run([sdk / ("rustv1" + SUFFIX), "build", ROOT / "examples/word_count.rv",
                        "-o", Path(directory) / example], check=True)
        sdk.rename(output)
    print(f"Built {host} driver for {args.target} in {output}")


if __name__ == "__main__":
    main()
