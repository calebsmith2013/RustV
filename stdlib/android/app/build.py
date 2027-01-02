#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Build an APK from a synchronous RustV controller, optional Java sources and resources."""
import argparse
import os
from pathlib import Path
import platform
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile


ROOT = Path(__file__).resolve().parent
ABIS = {"arm64-v8a": "aarch64-linux-android", "x86_64": "x86_64-linux-android"}
ANDROID = "{http://schemas.android.com/apk/res/android}"


def run(*args, **kw):
    subprocess.run([str(arg) for arg in args], check=True, **kw)


def translate(compiler, project, work):
    frame = ROOT / "frame.rv"
    if not frame.exists():
        frame = ROOT.parent / "frame.rv"
    for source in (ROOT / "lib.rv", ROOT / "bridge.rv", frame):
        with (work / (source.stem + ".rs")).open("wb") as output:
            run(compiler, "project", "lower", source, stdout=output)
    sources = sorted(project.glob("*.rv"))
    if not sources:
        raise ValueError("expected a RustV controller in the project directory")
    run(compiler, "emit-sync", "--inline", ROOT / "ui.rv", *sources, "-o", work / "controller.rs")


def compile_native(backend, work, out, target=None, linker=None):
    flags = []
    if target:
        flags = ["--target", target, "-C", f"linker={linker}",
                 "-C", "link-arg=-Wl,-z,max-page-size=16384",
                 "-C", "link-arg=-Wl,-z,common-page-size=16384",
                 "-C", "opt-level=s", "-C", "strip=symbols"]
    run(backend, "--edition=2024", "--crate-name", "rustv_app", "--crate-type=cdylib",
        "-C", "overflow-checks=yes", *flags, work / "lib.rs", "-o", out)


def add_notices(apk):
    """Keep runtime terms with the application even after the kit moves."""
    source = ROOT if (ROOT / "frame.rv").is_file() else ROOT.parents[2]
    for name in ("LICENSE", "RUNTIME-EXCEPTION.md", "CREDITS.md"):
        asset = "assets/rustv-notices/" + name
        data = (source / name).read_bytes()
        if asset in apk.namelist():
            if apk.read(asset) != data:
                raise ValueError(f"application asset conflicts with RustV notice {asset}")
            continue
        apk.writestr(zipfile.ZipInfo(asset), data)


def assemble(args, work, sdk, ndk):
    tools = sdk / "build-tools" / args.build_tools
    jar = sdk / "platforms" / args.platform / "android.jar"
    project = args.project
    manifest = project / "AndroidManifest.xml"
    requires = ET.parse(manifest).getroot().find("uses-sdk")
    if requires is None or int(requires.get(ANDROID + "minSdkVersion", "0")) < 30:
        raise ValueError("declare android:minSdkVersion of at least 30 in AndroidManifest.xml")
    if not jar.is_file():
        raise ValueError(f"missing SDK platform jar at {jar}")
    if not all((tools / name).is_file() for name in ("aapt2", "d8", "zipalign", "apksigner")):
        raise ValueError(f"missing Android build tools in {tools}")
    host = {"Linux": "linux-x86_64", "Darwin": "darwin-x86_64"}.get(platform.system())
    if not host:
        raise ValueError("use an Android NDK for Linux or macOS")
    native = {}
    translate(args.rustv1, project, work)
    for abi in dict.fromkeys(args.abi or ["arm64-v8a"]):
        target = ABIS[abi]
        compiler = ndk / "toolchains/llvm/prebuilt" / host / "bin" / (target + "30-clang")
        if not compiler.is_file():
            raise ValueError(f"missing NDK API 30 compiler at {compiler}")
        library = work / (abi + ".so")
        compile_native(args.rustc, work, library, target, compiler)
        native[f"lib/{abi}/librustv_app.so"] = library
    generated = work / "generated"
    generated.mkdir()
    classes = work / "classes"
    classes.mkdir()
    raw = work / "base.apk"
    inputs = []
    if (project / "res").is_dir() and any(p.is_file() for p in (project / "res").rglob("*")):
        run(tools / "aapt2", "compile", "--dir", project / "res", "-o", work / "resources.zip")
        inputs.append(work / "resources.zip")
    if (project / "assets").is_dir():
        inputs.extend(["-A", project / "assets"])
    run(tools / "aapt2", "link", "-I", jar, "--manifest", manifest,
        "--java", generated, "-o", raw, *inputs)
    java = [path for directory in (ROOT / "java", project / "java", generated)
            for path in sorted(directory.rglob("*.java"))]
    run("javac", "--release", "11", "-proc:none", "-encoding", "UTF-8",
        "-classpath", jar, "-d", classes, *java)
    run("jar", "--create", "--file", work / "classes.jar", "-C", classes, ".")
    run(tools / "d8", "--release", "--lib", jar, "--min-api", "30",
        "--output", work, work / "classes.jar")
    with zipfile.ZipFile(raw, "a") as apk:
        add_notices(apk)
        for dex in sorted(work.glob("classes*.dex")):
            apk.writestr(zipfile.ZipInfo(dex.name), dex.read_bytes())
        for name, file in native.items():
            apk.writestr(zipfile.ZipInfo(name), file.read_bytes())
    result = work / "aligned.apk"
    run(tools / "zipalign", "-P", "16", "4", raw, result)
    if args.keystore:
        signed = work / "signed.apk"
        run(tools / "apksigner", "sign", "--ks", args.keystore, "--ks-key-alias", args.alias,
            "--ks-pass", "file:" + str(args.password_file), "--v4-signing-enabled", "false",
            "--out", signed, result)
        result = signed
        run(tools / "apksigner", "verify", result)
    run(tools / "zipalign", "-c", "-P", "16", "4", result)
    os.replace(result, args.output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("project", type=Path, help="directory with *.rv and AndroidManifest.xml")
    parser.add_argument("-o", "--output", required=True, type=Path)
    parser.add_argument("--rustv1", default=os.environ.get("RUSTV1", "rustv1"))
    parser.add_argument("--rustc", default=os.environ.get("RUSTC", "rustc"))
    parser.add_argument("--sdk", type=Path, default=os.environ.get("ANDROID_HOME"))
    parser.add_argument("--ndk", type=Path, default=os.environ.get("ANDROID_NDK_HOME"))
    parser.add_argument("--platform", default="android-35")
    parser.add_argument("--build-tools", default="35.0.1")
    parser.add_argument("--abi", choices=ABIS, action="append", help="repeat for multiple ABIs")
    parser.add_argument("--keystore", type=Path)
    parser.add_argument("--alias")
    parser.add_argument("--password-file", type=Path)
    args = parser.parse_args()
    if not args.sdk or not args.ndk:
        parser.error("set ANDROID_HOME and ANDROID_NDK_HOME or pass --sdk and --ndk")
    signing = (args.keystore, args.alias, args.password_file)
    if any(signing) and not all(signing):
        parser.error("signing requires --keystore, --alias and --password-file together")
    if args.output.suffix != ".apk" or args.output.is_symlink():
        parser.error("choose an .apk output file, outside the source directories")
    args.output.parent.mkdir(parents=True, exist_ok=True)
    try:
        with tempfile.TemporaryDirectory(prefix=".android-", dir=args.output.parent) as directory:
            assemble(args, Path(directory), args.sdk, args.ndk)
    except (OSError, ValueError, ET.ParseError, subprocess.CalledProcessError) as exc:
        parser.error(str(exc))
    print("Signed and verified" if args.keystore else "Unsigned", args.output)


if __name__ == "__main__":
    main()
