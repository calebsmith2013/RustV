"""Match Lantern SDK notices and sources to the engine that was compiled."""
import hashlib
from pathlib import Path
import re
import shutil
import tomllib

GPL = "GPL-3.0-only"
LICENSE = Path(__file__).resolve().parents[1] / "LICENSE"


def platform_http_inputs(root=None):
    """Use one ordered, explicit list for the source bundle and its RustV driver."""
    root = root or LICENSE.parent
    source = root / "stdlib/platform_http"
    names = ("build.rv", "checks.rv", "lib.rv", "inputs.txt", "README.md")
    files = {name: source / name for name in names}
    for platform, modules in (("windows", ("example.rv", "winhttp.rv")),
                              ("android", ("android.rv", "jni.rv", "frame.rv", "jvm_checks.rv"))):
        for name in modules:
            files[name] = root / "stdlib" / platform / name
    files["LICENSE"] = root / "LICENSE"
    for line in (source / "inputs.txt").read_text().splitlines():
        match = re.fullmatch(r"(unicode|url|data) (core/(?:bytes|url|unicode)/(?:[a-z_][a-z0-9_]*\.(?:rv|bin)|LICENSE\.unicode\.txt))", line)
        if not match:
            raise ValueError("invalid platform HTTP client input list")
        files[match[2]] = root / match[2]
    return files


def android_app_inputs(root=None):
    """The relocatable app kit reuses the JNI frame without pulling in SDL."""
    root = root or LICENSE.parent
    source = root / "stdlib/android/app"
    names = ("README.md", "build.py", "lib.rv", "bridge.rv", "ui.rv",
             "java/org/rustv/android/Bridge.java", "java/org/rustv/android/RustVActivity.java",
             "example/AndroidManifest.xml", "example/main.rv", "example/checks/navigation.rv",
             "test.py", "test/AndroidManifest.xml", "test/Runner.java", "test/steps.rv")
    files = {name: source / name for name in names}
    files["frame.rv"] = source.parent / "frame.rv"
    for path in ("example/README.md", "example/checks/README.md", "test/README.md",
                 "java/README.md",
                 "java/org/README.md", "java/org/rustv/README.md",
                 "java/org/rustv/android/README.md",):
        files[path] = source / path
    for name in ("RUNTIME-EXCEPTION.md", "CREDITS.md"):
        files[name] = root / name
    files["LICENSE"] = root / "LICENSE"
    return files


def android_app_sources(folder, *, stage=False, root=None):
    return _checked_sources(folder, android_app_inputs(root), "android-app", "Android application", stage)


def platform_http_sources(folder, *, stage=False, root=None):
    return _checked_sources(folder, platform_http_inputs(root), "winhttp", "platform HTTP client", stage)


def _checked_sources(folder, inputs, prefix, label, stage):
    """Copy only explicit source inputs and verify each packaged byte before export."""
    paths = {}
    if folder.is_symlink():
        raise ValueError(f"unexpected {label} source directory")
    for name, source in inputs.items():
        file = folder / name
        if file.is_symlink() or file.resolve() != folder.resolve() / name:
            raise ValueError(f"unexpected {label} source path: {name}")
        if stage:
            file.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(source, file)
        if not file.is_file() or file.read_bytes() != source.read_bytes():
            raise ValueError(f"{label} input changed: {name}. Rebuild the Lantern SDK.")
        paths[f"sources/{prefix}/{name}"] = file
    return paths


def source_manifest(tree):
    """Hash the staged Git export, including any RustV adapters."""
    if tree.is_symlink() or not tree.is_dir():
        raise ValueError(f"expected a staged LanternEngine directory: {tree}")
    lines = []
    for path in sorted(tree.rglob("*")):
        name = path.relative_to(tree).as_posix()
        if path.is_symlink() or any(c in name for c in "\r\n\\"):
            raise ValueError(f"unexpected LanternEngine source path: {name!r}")
        if path.is_dir():
            continue
        if not path.is_file():
            raise ValueError(f"expected a regular file: {name}")
        lines.append(f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {name}\n")
    return "".join(lines).encode()


def metadata(tree, revision):
    if not re.fullmatch("[a-f0-9]{40}", revision):
        raise ValueError("expected a full LanternEngine commit ID")
    manifest = tomllib.loads((tree / "Cargo.toml").read_text())
    package = manifest["package"]
    if package["name"] != "lantern_engine":
        raise ValueError("expected the lantern_engine package")
    license_id = package.get("license")
    licensed = license_id == GPL
    lines = [f"LanternEngine {revision}"]
    if licensed:
        lines.extend([f"SPDX-License-Identifier: {GPL}",
                      "See the matching RustV SDK for engine source and notices."])
    else:
        lines.extend([license_id or "See the engine checkout for license terms.",
                      "Local development build. Keep the engine and compiled games for local testing."])
    if "rustv" in manifest.get("features", {}):
        lines.append("The engine was compiled with the rustv feature and this SDK's compiler.")
    if (tree / "src/rustv_contacts.rs").is_file():
        lines.append("RustV adds a desktop input observer to the staged engine.")
    lines.append("The web target adapts engine storage and audio for a worker.")
    return licensed, ("\n".join(lines) + "\n").encode()


def stamp(folder, tree, revision, before):
    if source_manifest(tree) != before:
        raise ValueError("LanternEngine sources changed during compilation")
    licensed, notice = metadata(tree, revision)
    (folder / "REVISION").write_bytes((revision + "\n").encode())
    (folder / "NOTICE").write_bytes(notice)
    (folder / "SOURCES.sha256").write_bytes(before)
    if licensed:
        shutil.copyfile(LICENSE, folder / "LICENSE")


def verify(folder, tree):
    if (folder / "SOURCES.sha256").read_bytes() != source_manifest(tree):
        raise ValueError("LanternEngine sources differ from the build. Rebuild the Lantern SDK.")
    revision = (folder / "REVISION").read_text().strip()
    licensed, notice = metadata(tree, revision)
    if (folder / "NOTICE").read_bytes() != notice:
        raise ValueError("LanternEngine revision or license differs from the build")
    if licensed:
        if (folder / "LICENSE").read_bytes() != LICENSE.read_bytes():
            raise ValueError("wrong LanternEngine license text")
    elif (folder / "LICENSE").exists():
        raise ValueError("unexpected license on a local engine build")
    return licensed


def include_sources(files, folder, tree, name):
    """Only collect sources for a revision declaring the intended license."""
    if not verify(folder, tree):
        return False
    for path in sorted(tree.rglob("*")):
        if path.is_file():
            files[f"sources/{name}/{path.relative_to(tree).as_posix()}"] = path
    return True
