# SPDX-License-Identifier: GPL-3.0-only
"""Prepare and consume precompiled external libraries for a staged native project.

Only use trusted workspaces and packs. A pack can contain native code and
host proc macros. Preparing one runs external build scripts. Building with
one runs the project's own scripts and uses Cargo for local packages only.
"""
import argparse
from contextlib import contextmanager, nullcontext
import hashlib
import json
import os
from pathlib import Path, PureWindowsPath
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
WRAPPER = HERE / "native_pack.rv"
EXE = ".exe" if os.name == "nt" else ""
DEPENDENCIES = ("dependencies", "build-dependencies", "dev-dependencies")
FORMAT = 2


def relative(name):
    path = Path(name)
    if (not path.parts or ".." in path.parts or path.as_posix() != name or
            path.anchor or PureWindowsPath(name).anchor or "\\" in name or ":" in name):
        raise ValueError(f"invalid pack path: {name}")
    return path


@contextmanager
def exclusive(output):
    output.parent.mkdir(parents=True, exist_ok=True)
    with (output.parent / ("." + output.name + ".lock")).open("a+b") as guard:
        if os.name == "nt":
            import msvcrt
            guard.seek(0)
            msvcrt.locking(guard.fileno(), msvcrt.LK_NBLCK, 1)
        else:
            import fcntl
            fcntl.flock(guard, fcntl.LOCK_EX | fcntl.LOCK_NB)
        yield


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def files(root, excluded=(), base=""):
    if root.is_symlink():
        raise ValueError(f"unexpected link: {root}")
    if not root.exists():
        return
    with os.scandir(root) as items:
        for item in items:
            info = item.stat(follow_symlinks=False)
            name = base + item.name
            if stat.S_ISDIR(info.st_mode):
                if name not in excluded:
                    yield from files(Path(item.path), base=name + "/")
            elif stat.S_ISREG(info.st_mode):
                yield name, info
            else:
                raise ValueError(f"expected regular file: {item.path}")


def inventory(root):
    return {p: digest(root / p) for p, _ in files(root)}


def signature(info):
    # A restored mtime cannot conceal a rewrite on filesystems that expose
    # high-resolution POSIX change times. Always read ambiguous entries.
    if (not info or os.name != "posix" or not info.st_ino or
            info.st_ctime_ns % 1_000_000 == 0):
        return None
    return [info.st_dev, info.st_ino, info.st_mode, info.st_size, info.st_mtime_ns, info.st_ctime_ns]


def verify_libraries(root, expected, previous):
    current = {name: signature(info) for name, info in files(root)}
    if current.keys() != expected.keys():
        raise ValueError("native pack library inventory mismatch")
    for name, key in current.items():
        if key and key == previous.get(name):
            continue
        if digest(root / name) != expected[name]:
            raise ValueError(f"native pack library inventory mismatch: {name}")
    return current


def put(root, name, data):
    dest = root / name
    if dest.is_file() and dest.read_bytes() == data:
        return
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(data)


def toolchain(options):
    env = os.environ.copy()
    for key in list(env):
        if key.startswith(("RUSTV_PACK_", "DEP_")) or key in (
            "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "CARGO_TARGET_DIR", "CARGO_BUILD_TARGET",
            "CARGO_BUILD_RUSTC_WRAPPER", "CARGO_BUILD_RUSTC_WORKSPACE_WRAPPER", "CARGO_BUILD_BUILD_DIR",
        ):
            del env[key]
    if options.bundled:
        folder = options.kit / "toolchain/rust/bin"
        for name in ("rustc", "cargo"):
            if not (folder / (name + EXE)).is_file():
                raise ValueError(f"missing bundled {name} in {folder}")
        # PATH alone cannot choose Popen's executable on a Windows host.
        env["PATH"] = os.pathsep.join(filter(None, (str(folder), env.get("PATH"))))
        env["RUSTV_PACK_CARGO"] = str(folder / ("cargo" + EXE))
        env["RUSTC"] = str(folder / ("rustc" + EXE))
        # rust-objcopy and rust-lld run below lib/rustlib/<host>/bin.
        # macOS resolves their @rpath relative to that nested directory.
        libs = folder.parent / "lib"
        if sys.platform == "darwin" and (libs / "libLLVM.dylib").is_file():
            prior = env.get("DYLD_LIBRARY_PATH")
            env["DYLD_LIBRARY_PATH"] = str(libs) + (os.pathsep + prior if prior else "")
    env["CARGO_NET_OFFLINE"] = "true"
    return env


def cargo(env):
    return env.get("RUSTV_PACK_CARGO", "cargo")


def identity(env):
    flags = {k: v for k, v in env.items() if k in ("RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS")
             or k.startswith("CARGO_PROFILE_") or k.endswith("_RUSTFLAGS")}
    return {
        "rustc": subprocess.check_output([env.get("RUSTC", "rustc"), "-vV"], text=True, env=env),
        "cargo": subprocess.check_output([cargo(env), "--version"], text=True, env=env).strip(),
        "flags": hashlib.sha256(json.dumps(flags, sort_keys=True).encode()).hexdigest(),
        "adapter": digest(WRAPPER),
    }


def adapter(kit, work, env):
    exe = work / ("native-pack" + EXE)
    with (work / "native_pack.rs").open("wb") as out:
        subprocess.run([kit / ("rustv1" + EXE), "project", "lower", WRAPPER],
                       env=env, stdout=out, check=True)
    subprocess.run([env.get("RUSTC", "rustc"), "--edition=2021", work / "native_pack.rs", "-o", exe],
                   env=env, check=True)
    return str(exe)


def command(options, env):
    args = [cargo(env), "build", "--frozen"]
    for name in options.package:
        args.extend(["--package", name])
    if options.target:
        args.extend(["--target", options.target])
    if options.features:
        args.extend(["--features", options.features])
    if options.release:
        args.append("--release")
    if options.jobs:
        args.extend(["--jobs", str(options.jobs)])
    return args


def source_id(source, members):
    names = {"Cargo.toml", "Cargo.lock", *members}
    return {"inputs": {p: digest(source / relative(p)) for p in sorted(names)},
            "vendor": inventory(source / "vendor")}


def placeholders(source, stub, env):
    """Copy manifests and inert targets. Never compile a project source into a pack."""
    data = json.loads(subprocess.check_output(
        [cargo(env), "metadata", "--frozen", "--no-deps", "--format-version=1"], cwd=source, env=env))
    if Path(data["workspace_root"]).resolve() != source:
        raise ValueError("expected the staged Cargo workspace root")
    packages = {}
    for pkg in data["packages"]:
        name = Path(pkg["manifest_path"]).resolve().relative_to(source).as_posix()
        packages[name] = {"name": pkg["name"], "features": pkg["features"]}
        for target in pkg["targets"]:
            relative = Path(target["src_path"]).resolve().relative_to(source)
            contents = b"fn main() {}\n" if set(target["kind"]) & {"bin", "custom-build"} else b"\n"
            put(stub, relative, contents)
    inputs = source_id(source, packages)
    for path in inputs["inputs"]:
        put(stub, path, (source / path).read_bytes())
    if inputs["vendor"]:
        shutil.copytree(source / "vendor", stub / "vendor")
    return packages, inputs


def toml_key(key):
    return key if re.fullmatch(r"[A-Za-z0-9_-]+", key) else json.dumps(key, ensure_ascii=False)


def inline(value):
    # cargo metadata supplies the resolved member list. Keep source values
    # such as workspace inheritance, package metadata and target declarations.
    if isinstance(value, dict):
        return "{ " + ", ".join(f"{toml_key(k)} = {inline(v)}" for k, v in value.items()) + " }"
    if isinstance(value, list):
        return "[" + ", ".join(map(inline, value)) + "]"
    return json.dumps(value, ensure_ascii=False, allow_nan=False)


def local_manifest(path, members, member):
    """Retain edges between workspace members and their Cargo feature graph."""
    data = tomllib.loads(path.read_text(encoding="utf-8"))
    local = {m["name"] for m in members.values()}
    data.pop("patch", None)
    data.pop("replace", None)
    tables = [data, *data.get("target", {}).values()]
    if "workspace" in data:
        tables.append(data["workspace"])
    external = set()
    for table in tables:
        for group in DEPENDENCIES:
            for name, dependency in list(table.get(group, {}).items()):
                actual = dependency.get("package", name) if isinstance(dependency, dict) else name
                if actual not in local:
                    external.add(name)
                    del table[group][name]
    features = data.get("features", {})
    if member:
        # Cargo synthesizes a named feature for an optional dependency
        # unless a dep: reference hides it. Keep that local cfg visible.
        features = member["features"].copy()
        data["features"] = features
    for name, values in features.items():
        features[name] = [v for v in values if v.removeprefix("dep:").split("/")[0].rstrip("?")
                          not in external or (v in features and "/" not in v)]
    for profile in data.get("profile", {}).values():
        for name in list(profile.get("package", {})):
            if name != "*" and name.split("@")[0] not in local:
                del profile["package"][name]
    lines = [f"{toml_key(k)} = {inline(v)}" for k, v in data.items() if not isinstance(v, dict)]
    for name, table in data.items():
        if isinstance(table, dict):
            lines.append("[" + toml_key(name) + "]")
            lines.extend(f"{toml_key(k)} = {inline(v)}" for k, v in table.items())
    return ("\n".join(lines) + "\n").encode()


def libraries(events, stubs, artifacts, destination, members, target, roots):
    """Take only external outputs named by this Cargo build, never a whole cache."""
    local = set()
    externs = {}
    dirs = set()
    scripts = {}
    sources = {}
    search_paths = {}
    for message in events:
        if message["reason"] == "build-script-executed":
            folder = Path(message["out_dir"]).resolve()
            folder.relative_to(artifacts)
            scripts.setdefault(message["package_id"], set()).add(folder)
            for value in message.get("linked_paths", ()):
                kind, _, directory = value.partition("=")
                if kind == "native" and Path(directory).is_absolute():
                    search_paths.setdefault(message["package_id"], set()).add(Path(directory).resolve())
        if message["reason"] != "compiler-artifact":
            continue
        manifest = Path(message["manifest_path"]).resolve()
        member = manifest.is_relative_to(stubs) and manifest.relative_to(stubs).as_posix() in members
        if not member and "custom-build" in message["target"]["kind"]:
            sources[message["package_id"]] = manifest
        for path in map(Path, message["filenames"]):
            path = path.resolve()
            if member:
                local.add(path)
                continue
            if path.suffix not in (".rlib", ".so", ".dll", ".dylib"):
                continue
            source = path.relative_to(artifacts)
            folder = "target" if target and source.parts[0] == target else "host"
            relative = Path(folder, path.name)
            dest = destination / relative
            if dest.exists() and digest(dest) != digest(path):
                raise ValueError(f"conflicting external libraries: {relative}")
            dest.parent.mkdir(exist_ok=True)
            shutil.copyfile(path, dest)
            dirs.add(folder)
            externs[path] = relative.as_posix()
    archives = set()
    for package_id, manifest in sources.items():
        # Windows target crates can ship import archives in their own
        # packages. A script may nominate only its own source directories.
        archives.update(path for path in search_paths.get(package_id, ())
                        if path.is_relative_to(manifest.parent) and path.is_dir())
        package = tomllib.loads(manifest.read_text(encoding="utf-8"))["package"]
        if package.get("links"):
            prefix = "DEP_" + package["links"].upper().replace("-", "_") + "_"
            roots[prefix] = {manifest.parent, *scripts.get(package_id, ())}
    return local, externs, dirs, archives


def script_inputs(records, destination, roots, native):
    """Save direct links metadata, including files and JSON arrays of file paths."""
    inputs = {}
    copied = {}

    def headers(path, allowed):
        if (path.name not in ("include", "headers") or path.is_symlink() or
                not any(path.resolve().is_relative_to(d) for d in allowed)):
            raise ValueError(f"unsupported build metadata directory: {path.name}")
        if path not in copied:
            base = native.get(path.parent, f"metadata/{len(copied)}")
            name = f"{base}/{path.name}"
            for sub, _ in files(path):
                if Path(sub).suffix.lower() not in (".h", ".hpp", ".hh", ".hxx", ".inc", ".in"):
                    raise ValueError(f"unsupported include tree entry: {sub}")
                put(destination, relative(f"{name}/{sub}"), (path / sub).read_bytes())
            if not (destination / name).is_dir():
                raise ValueError("empty include directory")
            copied[path] = name
        return copied[path]

    def copy_file(path, allowed):
        if (not path.is_absolute() or path.is_symlink() or
                not any(path.resolve().is_relative_to(d) for d in allowed) or not path.is_file()):
            raise ValueError(f"unsupported build metadata file: {path.name}")
        if path.parent in native:
            ref = Path(native[path.parent], path.name)
            if (destination / ref).is_file():
                return ref.as_posix()
        if path not in copied:
            name = f"metadata/{len(copied)}/{path.name}"
            put(destination, relative(name), path.read_bytes())
            copied[path] = name
        return copied[path]

    for name, _ in files(records):
        data = (records / name).read_bytes().decode().split("\0")
        values = {}
        for key, value in zip(data[::2], data[1::2], strict=True):
            prefix = max((p for p in roots if key.startswith(p)), key=len, default=None)
            if not prefix or key in values:
                raise ValueError(f"unexpected dependency metadata: {key}")
            # A links crate can forward its native provider's archive and
            # include path. Only accept directories already selected by Cargo.
            allowed = roots[prefix] | native.keys()
            if Path(value).is_absolute():
                path = Path(value)
                if path.is_dir():
                    if path in native and (destination / native[path]).is_dir():
                        values[key] = {"file": native[path]}
                    else:
                        values[key] = {"file": headers(path, allowed)}
                    continue
                # A build script can publish a JSON index of generated files.
                # Store its members separately so the list can move with the pack.
                ref = copy_file(path, allowed)
                try:
                    index = json.loads((destination / ref).read_bytes())
                except (ValueError, UnicodeError):
                    index = None
                if isinstance(index, list) and index and all(
                        isinstance(p, str) and Path(p).is_absolute() for p in index):
                    entries = [copy_file(Path(p), allowed) for p in index]
                    (destination / ref).write_bytes(json.dumps(entries).encode())
                    values[key] = {"index": ref}
                else:
                    values[key] = {"file": ref}
            elif "/" in value or "\\" in value or "\n" in value:
                raise ValueError(f"unsupported build metadata value for {key}")
            else:
                values[key] = {"value": value}
        inputs[name] = values
    return inputs


def restore_scripts(records, cache, libraries):
    for name, values in records.items():
        data = []
        for key, item in sorted(values.items()):
            if "index" in item:
                ref = relative(item["index"])
                entries = json.loads((libraries / ref).read_bytes())
                paths = [str(libraries / relative(p)) for p in entries]
                put(cache, ref, json.dumps(paths, ensure_ascii=False).encode())
                value = str(cache / ref)
            elif "file" in item:
                value = str(libraries / relative(item["file"]))
            else:
                value = item["value"]
            data.extend([key, value])
        put(cache / "scripts", relative(name), "\0".join(data).encode())


def system_root(env, target):
    """Use a target's explicit pkg-config root, never infer one from a host path."""
    key = "PKG_CONFIG_SYSROOT_DIR"
    names = [key + "_" + t for t in (target, target.replace("-", "_"))] if target else []
    names.extend([("TARGET_" if target else "HOST_") + key, key])
    for name in names:
        if name in env:
            path = Path(env[name])
            if not path.is_absolute():
                raise ValueError(f"expected an absolute path for {name}")
            return path.resolve()
    return None


def selected_units(source, plan, packages):
    """Conservatively include local build and target dependencies of these roots."""
    manifests = {meta["name"]: relative(name) for name, meta in plan["members"].items()}
    workspace = tomllib.loads((source / "Cargo.toml").read_text(encoding="utf-8"))
    inherited = workspace.get("workspace", {}).get("dependencies", {})
    pending = set(packages)
    needed = set()
    while pending:
        manifest = manifests[pending.pop()]
        if manifest.parent in needed:
            continue
        needed.add(manifest.parent)
        data = tomllib.loads((source / manifest).read_text(encoding="utf-8"))
        for table in (data, *data.get("target", {}).values()):
            for group in ("dependencies", "build-dependencies"):
                for name, spec in table.get(group, {}).items():
                    if isinstance(spec, dict) and spec.get("workspace"):
                        spec = inherited[name]
                    package = spec.get("package", name) if isinstance(spec, dict) else name
                    if package in manifests:
                        pending.add(package)
    return {key: unit for key, unit in plan["units"].items() if relative(key).parent in needed}


def check_system(plan, options, env):
    def directories(units):
        return {value.split("=", 1)[1] for unit in units.values() for value in unit[2::2]
                if value.startswith("sysroot=")}

    paths = directories(plan["units"])
    if not paths:
        return None
    root = system_root(env, options.target)
    if options.subset:
        paths = directories(selected_units(options.source, plan, options.package))
        if not paths:
            # Preserve the full build's output identity when its root is
            # supplied, but a headless selection may not need a root at all.
            return root
    if not root:
        raise ValueError("this native pack requires PKG_CONFIG_SYSROOT_DIR for the target")
    for name in sorted(paths):
        folder = (root / relative(name)).resolve()
        if not folder.is_relative_to(root) or not folder.is_dir():
            raise ValueError(f"missing system library directory beneath the target root: {name}")
    env["RUSTV_PACK_SYSROOT"] = str(root)
    return root


def bind_records(records, objects, pack, libraries, root, runtime=None):
    local, externs, folders, archives = libraries
    native = {}
    units = {}
    for name, _ in sorted(files(records)):
        raw = (records / name).read_bytes().decode().split("\0")
        result = [raw[0]]
        for folder in sorted(folders):
            result.extend(["-L", f"dependency={folder}"])
        for flag, value in zip(raw[1::2], raw[2::2], strict=True):
            key, sep, location = value.partition("=")
            if not sep:
                raise ValueError(f"unsupported {flag} {value}")
            path = Path(location).resolve()
            if flag == "--extern":
                if path in local or path.with_suffix(".rmeta") in local:
                    continue
                if path.suffix == ".rmeta":
                    path = path.with_suffix(".rlib")
                if path not in externs:
                    raise ValueError(f"unresolved external crate {key} in {name}")
                result.extend(["--extern", key + "=" + externs[path]])
            elif key == "native":
                # The driver supplies this directory again from the selected
                # export. Never copy its runtime into the application pack.
                if path == runtime:
                    continue
                if not path.is_relative_to(objects) and path not in archives:
                    if not root or not path.is_relative_to(root) or not path.is_dir():
                        raise ValueError("native search path must belong to its dependency, "
                                         "build output or target PKG_CONFIG_SYSROOT_DIR")
                    subdir = relative(path.relative_to(root).as_posix())
                    result.extend(["-L", "sysroot=" + subdir.as_posix()])
                    continue
                if path not in native:
                    directory = f"native/{len(native)}"
                    native[path] = directory
                    suffixes = (".a", ".lib") if path in archives else (".a", ".lib", ".dylib", ".so", ".dll")
                    for item in sorted(path.iterdir()):
                        if item.suffix.lower() in suffixes:
                            if item.is_symlink() or not item.is_file():
                                raise ValueError(f"invalid native input {item}")
                            dest = pack / "lib" / directory / item.name
                            dest.parent.mkdir(parents=True, exist_ok=True)
                            shutil.copyfile(item, dest)
                result.extend(["-L", "native=" + native[path]])
            elif key != "dependency":
                raise ValueError(f"unsupported search directory {key} for {name}")
        units[name] = result
    if not units:
        raise ValueError("Cargo emitted no workspace units")
    return units, native


def windows_resources(pack, env):
    """Select the verified host tools from a Windows GNU target export."""
    key = "RC_x86_64_pc_windows_gnu"
    keys = ("RC_x86_64-pc-windows-gnu", key, "RC")
    if any(name in env or (os.name == "nt" and name.upper() in env) for name in keys):
        return
    # The portable driver already checked the digest of every listed runtime
    # file. Never pick up an unlisted executable from an older export.
    manifest = (pack / "sdk.version").read_text(encoding="utf-8")
    recorded = {line.partition("  runtime/")[2] for line in manifest.splitlines()}
    if not {"windres" + EXE, "resinator" + EXE} <= recorded:
        return
    runtime = pack / "runtime"
    env[key] = str(runtime / ("windres" + EXE))
    if os.name == "nt":
        # GNU-hosted embed-resource looks up windres.exe directly.
        if os.pathsep in str(runtime):
            raise ValueError("Windows resource path contains a PATH separator")
        env["PATH"] = os.pathsep.join(filter(None, (env.get("PATH"), str(runtime))))


def windows_imports(pack, kit, env, original):
    """Use LLD for rustc raw-dylib inputs, including with a custom final linker."""
    if any(arg.startswith(("-Cdlltool=", "dlltool=")) for arg in original.split("\x1f")):
        return []
    lines = (pack / "sdk.version").read_text(encoding="utf-8").splitlines()
    name = "dlltool" + EXE
    if not any(line.partition("  runtime/")[2] == name for line in lines):
        return []
    # The verified platform can be a detached export. Its compiler and
    # linker always belong to the receiving kit, even on a different path.
    host = next((line[6:] for line in lines if line.startswith("host: ")), "")
    if not re.fullmatch(r"[A-Za-z0-9_]+(?:-[A-Za-z0-9_]+)+", host):
        raise ValueError("missing compiler host in Windows GNU platform")
    linker = kit / "toolchain/rust/lib/rustlib" / host / "bin" / ("rust-lld" + EXE)
    if not linker.is_file():
        raise ValueError(f"missing SDK linker for Windows import libraries: {linker}")
    tool = pack / "runtime" / name
    if "\x1f" in str(tool):
        raise ValueError("Windows import tool path contains a Cargo argument separator")
    env["RUSTV_PACK_DLL_LLD"] = str(linker)
    return ["-C", "dlltool=" + str(tool)]


def exported_manifest(manifest):
    """Spell an installed manifest exactly as targets --export would."""
    lines = manifest.decode("utf-8").splitlines()
    if "target-std" in lines:
        return manifest
    return "".join(("target-std\n" if line == "portable" else "") + line + "\n"
                   for line in lines).encode()


def target_stamp(manifest, libraries):
    # Keep the format used by the first SDK-root packs.
    info = [hashlib.sha256(manifest).hexdigest(), libraries]
    return hashlib.sha256(json.dumps(info, sort_keys=True).encode()).hexdigest()


def native_inputs(manifest):
    """The native project linker consumes the sysroot and runtime, not RustV modules."""
    header, files = [], {}
    for line in manifest.decode("utf-8").splitlines():
        entry = re.fullmatch(r"([0-9a-f]{64})  (.+)", line)
        if not entry:
            header.append(line)
            continue
        checksum, name = entry.groups()
        if name in files:
            raise ValueError("duplicate entry in target SDK manifest")
        # Keep filenames, all flags and unknown inputs. Only these RustV
        # archive contents can vary independently of a native Cargo build.
        if name in {"librustv_modules.rlib", "librustv_std.rlib"} or re.fullmatch(
                r"packages/lib[A-Za-z0-9_]+\.rlib", name):
            checksum = None
        files[name] = checksum
    return header, files


def checked_target_manifest(pack, manifest, libraries, recorded):
    """Require proof of the original inputs before admitting a library-only update."""
    prior = pack / "target-sdk.version"
    if prior.is_file() and not prior.is_symlink():
        original = exported_manifest(prior.read_bytes())
        # Authenticate the entire old manifest against the recorded stamp
        # using the *current* inventory of Rust standard libraries.
        if (target_stamp(original, libraries) == recorded
                and native_inputs(original) == native_inputs(manifest)):
            return original
    raise ValueError("this native pack requires a matching --sdk-root")


def target_inputs(options, sysroot):
    """Identify the same platform before and after targets --export."""
    if sysroot.name == "target-std":
        return sysroot.parent, (sysroot.parent / "sdk.version").read_bytes(), inventory(sysroot)
    # The driver accepts an installed target only from the running kit.
    # Mirror target_export.rs without copying the platform and without
    # hashing the host compiler or unrelated target standard libraries.
    if not sysroot.samefile(options.kit / "toolchain/rust"):
        raise ValueError("unexpected standard library root for the installed target")
    pack = options.sdk_root
    if not (pack / "sdk.version").is_file():
        pack = pack / options.target
    exported = exported_manifest((pack / "sdk.version").read_bytes())
    prefix = f"lib/rustlib/{options.target}/lib/"
    libraries = {prefix + name: value for name, value in inventory(sysroot / prefix).items()}
    return pack, exported, libraries


def installed_platform(kit, target):
    """Discover a bundled foreign runtime. Leave host and plain Cargo targets alone."""
    targets = kit / "targets"
    directory = targets / target if targets.is_dir() else kit
    manifest = directory / "sdk.version"
    if not manifest.is_file():
        return None
    flags = manifest.read_text(encoding="utf-8").splitlines()
    if directory == kit and "target: " + target not in flags:
        return None
    if "host: " + target in flags or "prebuilt-runtime" not in flags or "host-toolchain" in flags:
        return None
    # Only discover the path here. The portable compiler checks the
    # platform, toolchain, installed standard library and runtime hashes.
    return directory


def project_target(options, env, recorded=None):
    """Add the portable driver's platform options after recording user flags."""
    if not options.sdk_root:
        return None, None
    driver = options.kit / ("rustv1" + EXE)
    data = subprocess.check_output([driver, "project", "--pack-target", options.sdk_root,
                                    options.target], env=env)
    fields = data.decode("utf-8").split("\0")
    if len(fields) < 4 or fields[1] != "--sysroot" or fields[-1] or not Path(fields[2]).is_absolute():
        raise ValueError("expected target options from the portable driver")
    lld, *flags = fields[:-1]
    if lld:
        env["RUSTV_NATIVE_LLD"] = lld
    prefix = "CARGO_TARGET_" + options.target.replace("-", "_").upper()
    # Cargo passes these arguments only to target units with explicit --target.
    # Keep the caller's flag precedence, including already encoded paths.
    original = env.get("CARGO_ENCODED_RUSTFLAGS")
    if original is None:
        keys = ("RUSTFLAGS", prefix + "_RUSTFLAGS", "CARGO_BUILD_RUSTFLAGS")
        original = "\x1f".join(next((env[key] for key in keys if key in env), "").split())
    # A warm Cargo build would otherwise skip a library replaced in place.
    pack, manifest, libraries = target_inputs(options, Path(flags[1]))
    if options.target == "x86_64-pc-windows-gnu":
        windows_resources(pack, env)
        flags.extend(windows_imports(pack, options.kit, env, original))
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(filter(None, [original, *flags]))
    stamp = target_stamp(manifest, libraries)
    if recorded is not None and stamp != recorded:
        manifest = checked_target_manifest(options.pack, manifest, libraries, recorded)
    # Exports must retain the proof for the original dependency archives.
    # The output cache always uses the active target stamp.
    options.pack_target_manifest = manifest
    return pack / "runtime", stamp


def recipe(options, env):
    return {"format": FORMAT, "toolchain": identity(env), "packages": options.package,
            "target": options.target, "release": options.release, "features": options.features}


@contextmanager
def preparation_sources(cache, work):
    """Keep absolute paths emitted by cached vendored build scripts valid."""
    if cache is None:
        yield work / "stubs"
        return
    cache.mkdir(parents=True, exist_ok=True)
    marker = cache / ".native-prepare"
    if not any(cache.iterdir()):
        marker.write_bytes(b"1\n")
    if marker.is_symlink() or not marker.is_file() or marker.read_bytes() != b"1\n":
        raise ValueError("choose an empty directory for the preparation cache")
    # The preparation lock serializes access. Start with empty sources
    # every time and only remove a directory created by this invocation.
    stubs = cache / ".native-inputs"
    stubs.mkdir()
    try:
        yield stubs
    finally:
        shutil.rmtree(stubs)


def object_directory(options, work, data, inputs, root):
    """Optionally keep Cargo's dependency outputs separate from published packs."""
    cache = options.target_dir
    if cache is None:
        return work / "objects"
    compiler = {k: v for k, v in data["toolchain"].items() if k != "adapter"}
    config = [str(options.source), str(root), options.target, inputs["vendor"], compiler]
    output = cache / hashlib.sha256(json.dumps(config, sort_keys=True).encode()).hexdigest()[:24]
    if output.is_symlink():
        raise ValueError("unexpected link in the preparation cache")
    return output


def prepare(options, env):
    output = options.pack
    if output.exists():
        raise ValueError(f"choose a new pack directory: {output}")
    output.parent.mkdir(parents=True, exist_ok=True)
    with (tempfile.TemporaryDirectory(prefix=".prepare-", dir=output.parent) as temp,
          preparation_sources(options.target_dir, Path(temp).resolve()) as stubs):
        work = Path(temp).resolve()
        pack = work / "pack"
        (pack / "lib").mkdir(parents=True)
        members, inputs = placeholders(options.source, stubs, env)
        data = recipe(options, env)
        runtime, sdk = project_target(options, env)
        if sdk:
            data["toolchain"]["target_sdk"] = sdk
            (pack / "target-sdk.version").write_bytes(options.pack_target_manifest)
        root = system_root(env, options.target)
        objects = object_directory(options, work, data, inputs, root)
        env.update(RUSTC_WORKSPACE_WRAPPER=adapter(options.kit, work, env),
                   RUSTV_PACK_WORK=str(stubs), RUSTV_PACK_UNITS=str(work / "records"),
                   RUSTV_PACK_META=str(work / "scripts"),
                   RUSTV_PACK_CAPTURE="1", CARGO_TARGET_DIR=str(objects))
        args = command(options, env) + ["--message-format=json-render-diagnostics"]
        roots = {}
        with tempfile.TemporaryFile(mode="w+b") as events:
            subprocess.run(args, cwd=stubs, env=env, check=True, stdout=events)
            events.seek(0)
            built = libraries(map(json.loads, events), stubs, objects, pack / "lib", members, options.target, roots)
        units, native = bind_records(work / "records", objects, pack, built, root, runtime)
        data["scripts"] = script_inputs(work / "scripts", pack / "lib", roots, native)
        data.update(members=members, source=inputs, units=units, files=inventory(pack / "lib"))
        if source_id(options.source, members) != inputs:
            raise ValueError("project dependencies changed during preparation")
        (pack / "pack.json").write_text(json.dumps(data, sort_keys=True, indent=2) + "\n", encoding="utf-8")
        pack.rename(output)
        print(f"Prepared {len(data['files'])} libraries for {len(units)} units in {output}")


def refresh(source, work, members, previous):
    """Keep asset paths and stable mtimes, including files used by sibling packages."""
    work.mkdir(exist_ok=True)
    old = dict(files(work))
    current = {}
    manifests = {"Cargo.toml", *members}
    for name, info in files(source, ("target", ".git", ".rustv", "vendor", ".cargo")):
        if name == "Cargo.lock":
            continue
        src = signature(info)
        dest = signature(old.pop(name, None))
        if src and dest and name not in manifests and previous.get(name) == [src, dest]:
            current[name] = [src, dest]
            continue
        original = source / name
        if name in manifests:
            data = local_manifest(original, members, members.get(name))
        else:
            data = original.read_bytes()
        put(work, name, data)
        if os.name != "nt" and (work / name).stat().st_mode != info.st_mode:
            (work / name).chmod(info.st_mode & 0o777)
        current[name] = [src, signature((work / name).stat())]
    for name in old.keys() - {"Cargo.lock"}:
        (work / name).unlink()
    return current


def select_subset(expected, plan):
    """Allow a smaller local build against the original external feature graph."""
    available = set(plan["packages"])
    chosen = set(expected["packages"])
    members = {item["name"] for item in plan["members"].values()}
    if not chosen or not chosen <= available <= members:
        raise ValueError("--subset requires explicitly prepared workspace package names")

    def features(config):
        return set((config or "").replace(",", " ").split())

    # An unqualified feature has no unambiguous owner when dropping roots.
    # The compiler adapter still checks every local unit, including shared
    # dependencies whose features may come from multiple packages.
    selected = set()
    for feature in features(plan["features"]):
        owner, _, name = feature.partition("/")
        if owner not in available or not name or "/" in name:
            raise ValueError("prepare the pack with package/feature names for --subset")
        if owner in chosen:
            selected.add(feature)
    if selected != features(expected["features"]):
        raise ValueError("native pack mismatch: features for the selected packages")
    expected.update(packages=plan["packages"], features=plan["features"])


def build(options, env):
    pack = options.pack
    plan = pack / "pack.json"
    data = json.loads(plan.read_bytes())
    expected = recipe(options, env)
    if options.subset:
        select_subset(expected, data)
    recorded = data["toolchain"].get("target_sdk")
    runtime, sdk = project_target(options, env, recorded)
    if "target_sdk" in data["toolchain"]:
        if not sdk or not recorded:
            raise ValueError("this native pack requires a matching --sdk-root")
        expected["toolchain"]["target_sdk"] = recorded
    for k, v in expected.items():
        if data.get(k) != v:
            raise ValueError(f"native pack mismatch: {k}")
    members = data["members"]
    if data["source"] != source_id(options.source, members):
        raise ValueError("project manifests, lockfile or vendor sources changed")
    root = check_system(data, options, env)
    output = options.target_dir
    output.mkdir(parents=True, exist_ok=True)
    cache = output / ".native-pack"
    stamp = cache / "identity"
    pack_id = digest(plan)
    if sdk:
        pack_id += "\n" + sdk + "\n" + hashlib.sha256(os.fsencode(runtime)).hexdigest()
    if root:
        pack_id += "\n" + hashlib.sha256(os.fsencode(root)).hexdigest()
    if cache.is_symlink():
        raise ValueError("unexpected link in the native pack cache")
    snapshot = cache / "verified.json"
    previous = {}
    if stamp.exists():
        if stamp.read_text(encoding="ascii") != pack_id:
            raise ValueError("use a separate target directory for a different pack or system root")
        if snapshot.is_file():
            previous = json.loads(snapshot.read_bytes())
    checked = verify_libraries(pack / "lib", data["files"], previous.get("libraries", {}))
    if not stamp.exists():
        if any(output.iterdir()):
            raise ValueError("choose an empty target directory for the first packed build")
        cache.mkdir()
        stamp.write_text(pack_id, encoding="ascii")
    work = cache / "workspace"
    sources = refresh(options.source, work, members, previous.get("sources", {}))
    verified = {"libraries": checked, "sources": sources}
    if verified != previous:
        with tempfile.NamedTemporaryFile(dir=cache, delete=False) as f:
            f.write(json.dumps(verified).encode())
        os.replace(f.name, snapshot)
    for name, values in data["units"].items():
        put(cache / "units", relative(name), "\0".join(values).encode())
    restore_scripts(data["scripts"], cache, pack / "lib")
    wrapper = cache / ("native-pack" + EXE)
    if not wrapper.exists():
        adapter(options.kit, cache, env)
    env.update(RUSTC_WRAPPER=str(wrapper), RUSTV_PACK_WORK=str(work), CARGO_HOME=str(cache / "home"),
               RUSTV_PACK_META=str(cache / "scripts"),
               RUSTV_PACK_UNITS=str(cache / "units"), RUSTV_PACK_LIBS=str(pack / "lib"),
               CARGO_TARGET_DIR=str(output))
    if not (work / "Cargo.lock").exists():
        subprocess.run([cargo(env), "generate-lockfile", "--offline"], cwd=work, env=env, check=True)
    resolved = tomllib.loads((work / "Cargo.lock").read_text(encoding="utf-8"))
    names = {pkg["name"] for pkg in members.values()}
    if any("source" in p or p["name"] not in names for p in resolved["package"]):
        raise ValueError("packed build must contain only local workspace packages")
    subprocess.run(command(options, env), cwd=work, env=env, check=True)


def parse():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=("prepare", "build"))
    parser.add_argument("source", type=Path, help="staged native project with Cargo.lock")
    parser.add_argument("--pack", type=Path, required=True)
    parser.add_argument("--kit", type=Path, default=HERE, help="directory containing rustv1 and rustv-import")
    parser.add_argument("--bundled", action="store_true", help="use the kit's embedded Cargo and Rust compiler")
    parser.add_argument("--sdk-root", type=Path,
                        help="choose a prebuilt platform explicitly (--bundled auto-selects an installed cross runtime)")
    parser.add_argument("--target-dir", type=Path, help="build output directory or optional separate prepare cache")
    parser.add_argument("--target", help="one installed or exported backend target triple")
    parser.add_argument("--package", action="append", default=[])
    parser.add_argument("--subset", action="store_true",
                        help="build selected packages using a larger pack's dependency graph")
    parser.add_argument("--features")
    parser.add_argument("--release", action="store_true")
    parser.add_argument("--jobs", type=int)
    args = parser.parse_args()
    if args.action == "build" and not args.target_dir:
        parser.error("provide --target-dir for build")
    if args.jobs is not None and args.jobs < 1:
        parser.error("jobs must be positive")
    if args.subset and (args.action == "prepare" or not args.package):
        parser.error("--subset requires a pack consumer with an explicit --package")
    if args.sdk_root:
        if not args.target:
            parser.error("--sdk-root requires an explicit --target")
        args.bundled = True
    if args.target and not re.fullmatch(r"[a-zA-Z0-9_]+(?:-[a-zA-Z0-9_]+)+", args.target):
        parser.error("expected a target triple")
    paths = []
    for key in ("source", "kit", "pack", "target_dir", "sdk_root"):
        value = getattr(args, key)
        if key == "sdk_root" and value is None and args.bundled and args.target:
            # The kit and target have already been checked. Subject inferred
            # platforms to the same directory checks as explicit ones.
            try:
                value = installed_platform(args.kit, args.target)
            except (OSError, UnicodeError) as exc:
                parser.error(f"cannot inspect the installed target: {exc}")
        if value is None:
            continue
        path = value.resolve()
        if key != "kit":
            if any(path.is_relative_to(p) or p.is_relative_to(path) for p in paths):
                parser.error("use separate project, pack and output directories and a separate SDK root")
            paths.append(path)
        setattr(args, key, path)
    return args


if __name__ == "__main__":
    options = parse()
    try:
        env = toolchain(options)
        if options.action == "prepare":
            guard = exclusive(options.target_dir) if options.target_dir else nullcontext()
            with exclusive(options.pack), guard:
                prepare(options, env)
        else:
            with exclusive(options.target_dir):
                build(options, env)
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as exc:
        sys.exit(f"native pack: {exc}")
