# SPDX-License-Identifier: GPL-3.0-only
"""Build a native driver with a precompiled, portable SDK for one or more targets."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

import lantern_interface
import platform_runtime
import rustv_sdl
import sdk_packages
import vendor_sdk


ROOT = Path(__file__).resolve().parents[1]
BUILD = ROOT / "build"
SUFFIX = ".exe" if os.name == "nt" else ""
LIBRARIES = {"rustv_std", "rustv_modules"}


def build_driver(output, env, host, *flags):
    # Both optimized host drivers use the same SHA-256 dependency as the
    # standard modules. No build helper is needed at application link time.
    for event in cargo_events("tools/portable-driver/Cargo.toml", BUILD / "portable-driver",
                              env, "--target", host, "--release", *flags):
        if event.get("executable") and event["target"]["name"] == "rustv-portable-driver":
            shutil.copy2(event["executable"], output)
            return
    raise RuntimeError("missing portable driver")


def build_drivers(sdk, target, host, version, *, headless=False):
    commit = next(line.split()[1] for line in version.splitlines() if line.startswith("commit-hash: "))
    env = dict(os.environ, RUSTV_PORTABLE_TARGET=target, RUSTV_PORTABLE_HOST=host,
               RUSTV_RUSTC_COMMIT=commit)
    env.pop("RUSTV_TARGET_DIR", None)
    env.pop("RUSTV_INCREMENTAL_DIR", None)
    seed = sdk / ("rustv0" + SUFFIX)
    build_driver(seed, env, host)
    # Stable paths keep Cargo's tracking of the generated modules useful.
    generated = BUILD / "portable-generated" / host
    generated.mkdir(parents=True, exist_ok=True)
    env["RUSTV_CORE_DIR"] = str(generated)

    def translate(name, sources, *mode):
        output = generated / (name + ".rs")
        subprocess.run([seed, *mode, *sources, "-o", output], cwd=ROOT, env=env, check=True)
        env["RUSTV_" + name.upper() + "_RS"] = str(output)

    translate("scanner", sorted((ROOT / "compiler").glob("*.rv")), "emit-sync", "--inline")
    for name in ("algorithms", "binary", "collections", "csv", "editing", "geo", "glob", "graph", "grid", "history", "io", "iter", "matrix", "music", "numeric", "option", "parallel", "pcm", "ranges",
                 "resample", "result", "stats", "streams", "test", "time", "tween", "unicode"):
        sources = [ROOT / "core" / (name + ".rv")]
        if name == "music":
            sources.append(ROOT / "core/notes.rv")
        translate(name, sources, "emit-module")
    translate("checksum", [ROOT / "core/checksum.rv"], "emit-sync", "--slices")
    if not headless:
        generate_graphics(generated, translate)
    build_driver(sdk / ("rustv1" + SUFFIX), env, host, "--features", "stage1")
    shutil.copy2(sdk / ("rustv1" + SUFFIX), sdk / ("rustv" + SUFFIX))
    return env


def generate_graphics(generated, translate):
    rustv_sdl.verify()
    kernels = sorted((rustv_sdl.PORT / "src").glob("*.rv"))
    kernels.extend(ROOT / "core" / name for name in ("mesh.rv", "ink.rv", "stamp.rv"))
    translate("sdl_slices", kernels, "emit-sync", "--slices")
    translate("lantern", [*sorted((ROOT / "core").glob("lantern*.rv")), ROOT / "core/texture_pixel.rv"],
              "emit-module")
    items = (generated / "lantern.rs").read_bytes()
    (generated / "lantern.rs").write_bytes(b"use rustv_std::prelude::*;\n" + items)
    translate("lantern_api", sorted((ROOT / "native/lantern").glob("*.rv")), "emit-module")
    (generated / "interface.rs").write_text("\n".join(lantern_interface.interface(ROOT)), encoding="utf-8")


def cargo_events(manifest, directory, env, *options):
    command = ["cargo", "build", "--manifest-path", manifest, "--locked", "--offline",
               "--config", BUILD / "vendor.toml",
               "--message-format=json-render-diagnostics", "--target-dir", directory, *options]
    for line in subprocess.check_output(command, cwd=ROOT, env=env, text=True).splitlines():
        yield json.loads(line)


def portable_packages():
    """Yield explicitly selectable names in a stable order for SDK callers."""
    yield from sorted(sdk_packages.PORTABLE)


def install_libraries(sdk, target, env, packages, *, data_libs=False, headless=False):
    directory = BUILD / "portable-target"
    deps = sdk / "stdlib-deps"
    deps.mkdir()
    versions = {}
    if packages:
        (sdk / "packages").mkdir()
    selected = [arg for name in sorted(packages) for arg in ("-p", name)]
    if not headless:
        selected.extend(["--features", "rustv_modules/graphics"])
    if data_libs:
        selected.extend(["--features", "rustv_modules/portable-data"])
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
                    # Cargo's package ID is opaque. Use the declared version
                    # of this exact artifact, without storing source paths.
                    with Path(event["manifest_path"]).open("rb") as manifest:
                        version = tomllib.load(manifest)["package"].get("version")
                    if isinstance(version, str):
                        versions[file.name] = version
            elif "proc-macro" in event["target"]["kind"] and file.suffix in {".dll", ".so", ".dylib"}:
                dest = deps / file.name
            else:
                continue
            shutil.copy2(file, dest)
    with (deps / "rustv-crates.tsv").open("w", encoding="utf-8", newline="\n") as index:
        for file, version in sorted(versions.items()):
            print(file, version, sep="\t", file=index)
    for name in LIBRARIES:
        if not (sdk / f"lib{name}.rlib").is_file():
            raise RuntimeError(f"missing {name} for {target}")
    for name in packages:
        if not (sdk / "packages" / f"lib{name}.rlib").is_file():
            raise RuntimeError(f"missing SDK package {name} for {target}")


def install_lantern(pack, target, env):
    """Build Lantern core and the RustV-only interface for checks and isolated tests."""
    generated = Path(env["RUSTV_CORE_DIR"])
    rustc = ["rustc", "--edition=2021", "--target", target, "-L", pack,
             "-L", pack / "stdlib-deps", "--extern", f"rustv_std={pack / 'librustv_std.rlib'}",
             "--extern", f"rustv_modules={pack / 'librustv_modules.rlib'}"]
    library = pack / "librustv_lantern.rlib"
    subprocess.run([*rustc, "-Aunused", "-Anonstandard_style", "--crate-type=rlib",
                    "--crate-name=rustv_lantern", generated / "lantern.rs", "-o", library],
                   env=env, cwd=ROOT, check=True)
    subprocess.run([*rustc, "--crate-type=lib", "--crate-name=rustv_visual_check", "--emit=metadata,link",
                    "--extern", f"rustv_lantern={library}", generated / "interface.rs",
                    "--out-dir", pack], env=env, cwd=ROOT, check=True)


def install_importer(sdk, host):
    # Explicitly request the host even if Cargo defaults to a cross target.
    for event in cargo_events("tools/rust-import/Cargo.toml", BUILD / "portable-import",
                              os.environ, "--target", host, "--release"):
        if event.get("executable") and event["target"]["name"] == "rustv-import":
            shutil.copy2(event["executable"], sdk)
            return
    raise RuntimeError("missing native Rust source importer")


ZIG_TARGETS = {
    "x86_64-apple-darwin", "aarch64-apple-darwin", "x86_64-pc-windows-gnu",
    "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu",
    "x86_64-unknown-linux-musl", "aarch64-unknown-linux-musl",
}


def install_zig_wrappers(sdk, target, env, native, *, prebuilt=False):
    # Keep CC, AR and RANLIB together. Some builds index the archive in a
    # separate step. A host ranlib can damage an otherwise valid target archive.
    generated = BUILD / "portable-generated" / target
    generated.mkdir(parents=True, exist_ok=True)
    for tool in ("cc", "ar", "ranlib"):
        wrapper = generated / (f"{target}-{tool}" + SUFFIX)
        shutil.copy2(native, wrapper)
        if tool == "cc" or not prebuilt:
            # Keep a moved Zig kit usable for native projects with C inputs.
            # Prebuilt runtime packs remove the temporary linker after setup.
            shutil.copy2(wrapper, sdk)
        if tool == "cc":
            # Cargo also links target
            # cdylibs (for example zune-jpeg) while preparing the rlibs.
            # Never send host build scripts or proc macros to a foreign linker.
            if target != env["RUSTV_PORTABLE_HOST"]:
                key = "CARGO_TARGET_" + target.upper().replace("-", "_") + "_LINKER"
                # Zig cc cannot forward rustc's -exported_symbols_list.
                # rustc resolves rust-lld from its host sysroot and selects
                # the Mach-O flavor, preserving cdylib export visibility.
                linker = "rust-lld" if target.endswith("-apple-darwin") else str(wrapper)
                if prebuilt and target == "aarch64-unknown-linux-gnu" and key not in env:
                    # Zig 0.14.1 does not accept rustc's Cortex-A53 linker
                    # option through its cc frontend. Preserve it in LLD.
                    shim = generated / ("rust-lld" + SUFFIX)
                    shutil.copy2(native, shim)
                    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"],
                                                          env=env, text=True).strip())
                    env["RUSTV_SETUP_LLD"] = str(sysroot / "lib/rustlib" / env["RUSTV_PORTABLE_HOST"]
                                                 / "bin" / ("rust-lld" + SUFFIX))
                    env["RUSTV_SETUP_LIBS"] = str(sdk / "runtime")
                    linker = str(shim)
                env.setdefault(key, linker)
        env[tool.upper() + "_" + target.replace("-", "_")] = str(wrapper)


def embed_tools(sdk, host, targets, zig, cargo=False):
    """Copy installed components from a single sysroot, without rustup proxies."""
    tools = sdk / "toolchain"
    sysroot = Path(subprocess.check_output(["rustc", "--print", "sysroot"], text=True).strip())
    manifests = sysroot / "lib/rustlib"
    components = [f"rustc-{host}", *(f"rust-std-{triple}" for triple in sorted({host, *targets}))]
    if cargo:
        components.append(f"cargo-{host}")
    for name in components:
        manifest = manifests / ("manifest-" + name)
        if not manifest.is_file():
            raise RuntimeError(f"--embed-tools needs rustup component manifests, missing {manifest}")
        for line in manifest.read_text(encoding="utf-8").splitlines():
            kind, _, path = line.partition(":")
            relative = Path(path)
            if (kind != "file" or not relative.parts or relative.anchor or ".." in relative.parts
                    or not (sysroot / relative).resolve().is_relative_to(sysroot.resolve())):
                raise RuntimeError(f"unsupported component entry in {manifest}: {line}")
            dest = tools / "rust" / relative
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(sysroot / relative, dest)
    if zig:
        binary = Path(shutil.which(os.environ.get("ZIG", "zig"))).resolve()
        source = binary.parent
        if not (source / "lib/std/std.zig").is_file() or not (source / "LICENSE").is_file():
            raise RuntimeError("embedding Zig needs an unpacked distribution with lib and LICENSE")
        dest = tools / "zig"
        dest.mkdir()
        shutil.copy2(binary, dest / ("zig" + SUFFIX))
        shutil.copy2(source / "LICENSE", dest)
        shutil.copytree(source / "lib", dest / "lib", symlinks=True)


def runtime_targets(use_zig, prebuilt):
    # On ARM64 Linux rustc passes --fix-cortex-a53-843419 to cc even
    # for application links. Zig 0.14.1 only handles it in LLD. Stage
    # Zig's startup and runtime files for that target in both modes.
    return set(use_zig) if prebuilt else use_zig & {"aarch64-unknown-linux-gnu"}


def write_manifest(pack, target, version, *, prebuilt=False, data_libs=False, host_rust=False,
                   headless=False):
    shutil.copy2(ROOT / "VERSION", pack)
    with (pack / "sdk.version").open("w", encoding="utf-8") as manifest:
        manifest.write(version)
        print(f"target: {target}", file=manifest)
        if headless:
            print("headless", file=manifest)
        if data_libs:
            print("data-libs", file=manifest)
        if prebuilt:
            print("prebuilt-runtime", file=manifest)
            if host_rust:
                print("host-toolchain", file=manifest)
        print("portable", file=manifest)
        for file in sorted([*pack.glob("lib*.rlib"), *pack.glob("lib*.rmeta"),
                            *pack.glob("packages/lib*.rlib"), *pack.glob("runtime/*")]):
            with file.open("rb") as source:
                digest = hashlib.file_digest(source, "sha256").hexdigest()
            print(f"{digest}  {file.relative_to(pack).as_posix()}", file=manifest)


def main():
    version = subprocess.check_output(["rustc", "-vV"], text=True)
    host = next(line.split()[1] for line in version.splitlines() if line.startswith("host: "))
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release-packages", action="store_true",
                        help="include the packages selected for native release archives")
    parser.add_argument("--target", action="append", metavar="TRIPLE",
                        help="repeat for a multi-target SDK, defaults to the host")
    parser.add_argument("--package", action="append", metavar="NAME", default=[],
                        help="include a portable workspace SDK package")
    parser.add_argument("--data-libs", action="store_true",
                        help="precompile serialization, date, database and logging support for Rust hosts")
    parser.add_argument("--headless", action="store_true",
                        help="omit QR, raster, SDL and Lantern libraries from every target")
    zig = parser.add_mutually_exclusive_group()
    zig.add_argument("--zig", action="store_true", help="use Zig for every selected target")
    zig.add_argument("--prebuilt-runtime", action="store_true",
                     help="use Zig at setup, carry rustc, LLD and prebuilt runtime inputs")
    zig.add_argument("--zig-target", action="append", default=[], metavar="TRIPLE",
                     help="use Zig for this selected target only, repeatable")
    parser.add_argument("--output", type=Path, help="new SDK directory")
    parser.add_argument("--embed-tools", action="store_true",
                        help="copy the rustup backend, target std and any selected Zig distribution")
    parser.add_argument("--embed-cargo", action="store_true",
                        help="include the matching Cargo component with --embed-tools")
    args = parser.parse_args()
    if args.embed_cargo and not (args.embed_tools or args.prebuilt_runtime):
        parser.error("--embed-cargo requires --embed-tools or --prebuilt-runtime")
    packages = set(args.package)
    if args.release_packages:
        packages.update(sdk_packages.RELEASE)
    unknown = packages.difference(portable_packages())
    if unknown:
        parser.error("unavailable portable SDK package(s): " + ", ".join(sorted(unknown)))
    targets = args.target or [host]
    supported = subprocess.check_output(["rustc", "--print", "target-list"], text=True).splitlines()
    if len(set(targets)) != len(targets):
        parser.error("duplicate target")
    for target in targets:
        if target not in supported:
            parser.error(f"unknown Rust target {target!r}")
        libdir = subprocess.check_output(["rustc", "--target", target, "--print", "target-libdir"],
                                         text=True).strip()
        if not any(Path(libdir).glob("libstd-*.rlib")):
            parser.error(f"install the target standard library for {target}")
    if args.prebuilt_runtime and not set(targets) <= platform_runtime.TARGETS.keys():
        parser.error("prebuilt runtimes support x86-64 and ARM64 Linux GNU and macOS, and x86-64 Windows GNU")
    use_zig = set(targets if args.zig or args.prebuilt_runtime else args.zig_target)
    if not use_zig <= set(targets) & ZIG_TARGETS:
        parser.error("each Zig target must be selected and supported by the Zig adapter")
    if use_zig and not shutil.which(os.environ.get("ZIG", "zig")):
        parser.error("install Zig on PATH or set ZIG to its executable")
    runtimes = runtime_targets(use_zig, args.prebuilt_runtime)
    embed = args.embed_tools or args.prebuilt_runtime
    many = len(targets) > 1
    default = host if many else targets[0]
    output = (args.output or BUILD / "portable" / ("multi" if many else default)).absolute()
    if output.exists() or output.is_symlink():
        parser.error(f"choose a new SDK directory, {output} already exists")
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix=".portable-", dir=output.parent) as directory:
        work = Path(directory)
        sdk = work / "sdk"
        sdk.mkdir()
        vendor_sdk.prepare(BUILD)
        base = build_drivers(sdk, default, host, version, headless=args.headless)
        install_importer(sdk, host)
        for name in ("native_pack.py", "native_pack.rv"):
            shutil.copy2(ROOT / "tools" / name, sdk / name)
        shutil.copy2(ROOT / "LICENSE", sdk)
        if many:
            shutil.copy2(ROOT / "VERSION", sdk)
        if use_zig:
            wrapper = work / ("zig-adapter" + SUFFIX)
            subprocess.run(["rustc", "--edition=2021", "bootstrap/zig.rs", "-o", wrapper],
                           cwd=ROOT, check=True)
        for target in targets:
            pack = sdk / "targets" / target if many else sdk
            pack.mkdir(parents=True, exist_ok=True)
            env = base.copy()
            if target in runtimes:
                platform_runtime.install(pack, target, work, BUILD, ROOT)
            if target in use_zig:
                install_zig_wrappers(pack, target, env, wrapper, prebuilt=target in runtimes)
            install_libraries(pack, target, env, packages, data_libs=args.data_libs,
                              headless=args.headless)
            if not args.headless:
                install_lantern(pack, target, env)
            if target in runtimes:
                (pack / (target + "-cc" + SUFFIX)).unlink()
                # Test the installed backend, including when the setup host
                # selects its own toolchain for Cargo build scripts.
                base.pop("CARGO_TARGET_" + target.upper().replace("-", "_") + "_LINKER", None)
            write_manifest(pack, target, version, prebuilt=target in runtimes,
                           data_libs=args.data_libs, host_rust=not embed, headless=args.headless)
        if runtimes:
            platform_runtime.install_notices(sdk, runtimes)
        if embed:
            embed_tools(sdk, host, targets, use_zig - runtimes, cargo=args.embed_cargo)
            base.pop("ZIG", None)
            base.pop("ZIG_LIB_DIR", None)
        # Check the same multi-target path used for application builds, but
        # never execute a foreign output. This also prepares the linker cache.
        subprocess.run([sdk / ("rustv1" + SUFFIX), "build", "--all-targets",
                        "--out-dir", work / "smoke", ROOT / "examples/word_count.rv",
                        "-o", "word_count"], env=base, check=True)
        sdk.rename(output)
    print(f"Built {host} driver for {', '.join(targets)} in {output}")


if __name__ == "__main__":
    main()
