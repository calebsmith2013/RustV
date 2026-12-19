# SPDX-License-Identifier: GPL-3.0-only
"""Export selected workspace libraries from a trusted, packed Cargo build.

The original pack remains immutable. Only ordinary, featureless libraries
with unconditional, unrenamed local edges can leave the Cargo graph. The
caller owns the key for inputs outside their package directories.
"""
from copy import copy, deepcopy
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile


def inputs(source, selected, inventory):
    result = {}
    for name, path in sorted(selected.items()):
        if path == Path("."):
            raise ValueError("workspace libraries need separate package directories")
        contents = inventory(source / path)
        if "Cargo.toml" not in contents:
            raise ValueError(f"missing workspace library {name}")
        result[name] = hashlib.sha256(json.dumps(contents, sort_keys=True).encode()).hexdigest()
    return result


def packages(data, names, relative):
    paths = {meta["name"]: relative(file).parent for file, meta in data["members"].items()}
    if not names or len(set(names)) != len(names) or not set(names) <= paths.keys():
        raise ValueError("expected distinct workspace library names")
    for meta in data["members"].values():
        if meta["name"] in names and meta["features"]:
            raise ValueError("precompiled workspace libraries cannot declare features")
    return {name: paths[name] for name in names}


def select(data, key):
    """Select the exact recorded unit bindings for the requested input key."""
    info = data["workspace_libraries"]
    if not isinstance(info, dict) or not isinstance(info.get("inputs"), dict):
        raise ValueError("invalid workspace library inventory")
    expected = info["inputs"]
    if key != info["key"]:
        groups = info.get("groups", {})
        if not isinstance(groups, dict) or key not in groups:
            raise ValueError("workspace library input mismatch: --library-key")
        group = groups[key]
        names = group.get("packages") if isinstance(group, dict) else None
        if (not isinstance(names, list) or not all(isinstance(n, str) for n in names)
                or names != sorted(set(names)) or not set(names) < expected.keys()
                or not isinstance(group.get("units"), dict) or group["units"].keys() != data["units"].keys()):
            raise ValueError("invalid workspace library group")
        expected = {name: expected[name] for name in names}
        data["units"] = group["units"]
    return expected


def validate(options, data, inventory, relative):
    if not options.export_pack:
        expected = select(data, options.library_key)
        selected = packages(data, expected, relative)
        if not options.package or set(options.package) & selected.keys():
            raise ValueError("build application packages outside the precompiled set")
        if inputs(options.source, selected, inventory) != expected:
            raise ValueError("workspace library sources changed: use the original pack or export again")
        return selected.keys(), None
    if options.export_pack.exists() or options.export_pack.is_symlink():
        raise ValueError("choose a new directory for --export-pack")
    if not options.package or set(options.package) & set(options.precompile):
        raise ValueError("select only application packages outside the precompiled set")
    selected = packages(data, options.precompile, relative)
    # Take this snapshot before the regular workspace refresh. A source
    # changed between refresh and compilation must not label an older rlib.
    before = inputs(options.source, selected, inventory)
    key = options.reuse_library_group
    if not key:
        return (), before
    groups = library_groups(options, selected)
    if key not in groups:
        raise ValueError("--reuse-library-group requires a matching --library-group")
    expected = select(data, key)
    if key == data["workspace_libraries"]["key"] or sorted(expected) != groups[key]:
        raise ValueError("workspace library group packages changed")
    if any(before[name] != value for name, value in expected.items()):
        raise ValueError("retained workspace library sources changed")
    return expected.keys(), before


def edges(source, data, selected, relative, loads):
    """Map local dependencies before the packed manifest drops their edges."""
    members = {meta["name"]: relative(path) for path, meta in data["members"].items()}
    workspace = loads((source / "Cargo.toml").read_text(encoding="utf-8"))
    inherited = workspace.get("workspace", {}).get("dependencies", {})
    result = {}
    test_only = {}
    for owner, path in members.items():
        member = loads((source / path).read_text(encoding="utf-8"))
        if owner in selected and member["package"].get("links"):
            raise ValueError("precompiled workspace libraries cannot provide build metadata")
        for table in (member, *member.get("target", {}).values()):
            for group in ("dependencies", "build-dependencies", "dev-dependencies"):
                dev = group == "dev-dependencies"
                if dev and (not data["toolchain"].get("test") or owner not in data["packages"]):
                    continue
                for alias, spec in table.get(group, {}).items():
                    declared = spec
                    if isinstance(spec, dict) and spec.get("workspace"):
                        spec = inherited[alias]
                    dep = spec.get("package", alias) if isinstance(spec, dict) else alias
                    if dep not in members:
                        continue
                    if owner in selected and dep not in selected:
                        raise ValueError(f"also precompile the local dependency {dep} of {owner}")
                    if dep not in selected:
                        continue
                    if (group == "build-dependencies" or table is not member or dep != alias or
                            any(isinstance(record, dict) and record.get("optional")
                                for record in (declared, spec))):
                        raise ValueError(f"unsupported workspace library dependency {owner} -> {dep}")
                    if owner not in selected:
                        bindings = test_only if dev else result
                        bindings.setdefault(path.parent, set()).add(dep)
    if not result and not test_only:
        raise ValueError("no application depends on the precompiled libraries")
    return result, test_only


def producer(options, command, env, precompiled):
    """Keep the consumer recipe intact when producing only library archives."""
    if not options.libraries_only:
        return command(options, env)
    # Validate the application and its features against the original pack.
    # Change only this Cargo invocation. The selected libraries are featureless
    # and edges() checks that their local dependency graph is closed.
    request = copy(options)
    request.package = [name for name in options.precompile if name not in precompiled]
    request.features = None
    request.test_bin = request.filter = None
    request.test_lib = False
    args = [*command(request, env), "--lib"]
    if not options.release and (getattr(options, "test_lib", False) or getattr(options, "test_bin", None)):
        args.extend(["--profile", "test"])
    return args


def outputs(stream, work, objects, selected):
    """Use only rlibs named by this Cargo invocation, including fresh units."""
    manifests = {(work / path / "Cargo.toml").resolve(): name for name, path in selected.items()}
    result = {}
    for line in stream:
        message = json.loads(line)
        if message["reason"] != "compiler-artifact":
            continue
        name = manifests.get(Path(message["manifest_path"]).resolve())
        target = message["target"]
        if not name or target["kind"] == ["custom-build"]:
            continue
        if (name in result or target["kind"] not in (["lib"], ["rlib"]) or
                target["crate_types"] not in (["lib"], ["rlib"]) or message["features"]):
            raise ValueError(f"expected one ordinary, featureless library for {name}")
        crate = target["name"]
        archives = [Path(item) for item in message["filenames"] if item.endswith(".rlib")]
        if (len(archives) != 1 or not re.fullmatch("[A-Za-z_][A-Za-z0-9_]*", crate)
                or archives[0].is_symlink() or not archives[0].is_file()
                or not archives[0].resolve().is_relative_to(objects)):
            raise ValueError(f"missing or unsafe Cargo library for {name}")
        result[name] = (crate, archives[0])
    if result.keys() != selected.keys():
        raise ValueError("the build did not produce every requested workspace library")
    return result


def dependencies(pack, digest):
    """Recover the original local graph without loading its precompiled edges."""
    full = json.loads((pack / "pack.json").read_bytes())
    plan = pack / "dependencies.json"
    info = full.get("workspace_libraries") if isinstance(full, dict) else None
    if (not isinstance(info, dict) or full.get("format") != 3 or
            not plan.is_file() or plan.is_symlink() or info.get("dependencies") != digest(plan)):
        raise ValueError("missing or mismatched original dependency manifest")
    return plan


def clone_command():
    """Use a system copy that can share blocks without sharing writes."""
    cp = "/bin/cp"
    if not shutil.which(cp):
        return None
    if sys.platform == "darwin":
        return [cp, "-cR"]
    if sys.platform == "linux":
        # Minimal hosts may have BusyBox instead of GNU cp. Probe before
        # writing anything. Filesystems without reflinks still get a copy.
        try:
            help_text = subprocess.run([cp, "--help"], capture_output=True)
        except OSError:
            return None
        if help_text.returncode == 0 and b"--reflink" in help_text.stdout:
            return [cp, "-R", "--reflink=auto"]
    return None


def copy_entries(entries, destination):
    """Copy independent archives and dependency directories into a new folder."""
    paths = [entry.absolute() for entry in entries]
    if any(path.is_symlink() for path in paths):
        raise ValueError("unexpected symbolic link in library export")
    names = {path.name for path in paths}
    if len(names) != len(paths):
        raise ValueError("ambiguous workspace library filename")
    destination.mkdir()
    if not paths:
        return
    command = clone_command()
    if command:
        subprocess.run([*command, *paths, destination.absolute()], check=True)
    else:
        for path in paths:
            target = destination / path.name
            if path.is_dir():
                shutil.copytree(path, target, symlinks=True)
            else:
                shutil.copyfile(path, target)
    # A destination can fold case even if the producer did not.
    if {path.name for path in destination.iterdir()} != names:
        raise ValueError("ambiguous workspace library filename")


def copy_libraries(source, destination):
    # A previous export owns its workspace directory. Reused archives are
    # selected and verified individually when building the next export.
    copy_entries((path for path in source.iterdir() if path.name != "workspace"), destination)


def library_groups(options, selected):
    """Each alternate key must name a proper subset of the exported libraries."""
    groups = {}
    for value in options.library_group:
        key, _, members = value.partition("=")
        if not re.fullmatch("[a-f0-9]{64}", key) or key == options.library_key or key in groups:
            raise ValueError("expected a distinct SHA-256 key for --library-group")
        names = members.split(",")
        if not members or len(set(names)) != len(names) or not set(names) < selected.keys():
            raise ValueError("--library-group requires a proper subset of --precompile packages")
        groups[key] = sorted(names)
    return groups


def bindings(units, required, test_only, artifacts, relative):
    """Start at the external graph so newly editable packages recover their local edges."""
    result = deepcopy(units)
    for path, record in result.items():
        unit = relative(path)
        if unit.stem.startswith("build_script_"):
            continue
        # A consumer of an unfrozen intermediate still needs the
        # transitive search path. Bind only direct dependencies by name.
        record.extend(["-L", "dependency=workspace"])
        direct = set(required.get(unit.parent, ()))
        if unit.suffix == ".test":
            direct.update(test_only.get(unit.parent, ()))
        for dep in sorted(direct):
            crate, file = artifacts[dep]
            record.extend(["--extern", f"{crate}=workspace/{file.name}"])
    return result


def crate_name(source, package, directory, loads):
    member = loads((source / directory / "Cargo.toml").read_text(encoding="utf-8"))
    return member.get("lib", {}).get("name", package.replace("-", "_"))


def legacy_archives(source, data, relative, loads):
    """An earlier library-only export may have no direct edge to a leaf."""
    packages_by_name = packages(data, data["workspace_libraries"]["inputs"], relative)
    canonical = {}
    for name, directory in packages_by_name.items():
        crate = crate_name(source, name, directory, loads)
        canonical[name] = f"lib{crate}.rlib"
    # Accept Cargo's primary output names only when they explain the
    # entire verified inventory, with exactly one archive per package.
    files = {f for f in data["files"] if f.startswith("workspace/")}
    if len(files) == len(canonical) and files == {"workspace/" + f for f in canonical.values()}:
        return canonical
    return {}


def retained(options, data, selected, names, plan, relative, loads):
    """Recover the external graph and exact archives of one validated group."""
    info = data["workspace_libraries"]
    path = options.pack / "dependencies.json"
    if not path.is_file() or path.is_symlink():
        raise ValueError("missing original dependency manifest")
    raw = path.read_bytes()
    if info.get("dependencies") != hashlib.sha256(raw).hexdigest():
        raise ValueError("mismatched original dependency manifest")
    base = json.loads(raw)
    if (base.get("format") != 2 or "workspace_libraries" in base or
            any(data.get(k) != v for k, v in base.items() if k not in ("format", "units", "files")) or
            base["files"] != {k: v for k, v in data["files"].items() if not k.startswith("workspace/")}):
        raise ValueError("workspace library pack differs from original dependencies")

    archives = info.get("archives")
    legacy = legacy_archives(options.source, data, relative, loads) if archives is None else {}
    result = {}
    for name in names:
        crate = crate_name(options.source, name, selected[name], loads)
        if archives is None:
            # A recorded binding also identifies an archive with a hash
            # suffix. Do not guess the hash of a transitive dependency.
            prefix = crate + "=workspace/"
            matches = {arg[len(prefix):] for unit in data["units"].values()
                       for arg in unit if isinstance(arg, str) and arg.startswith(prefix)}
            if len(matches) > 1:
                raise ValueError(f"ambiguous retained archive for {name}")
            filename = next(iter(matches), legacy.get(name))
        else:
            filename = archives.get(name) if isinstance(archives, dict) else None
        if (not isinstance(filename, str) or relative(filename).name != filename
                or not filename.endswith(".rlib") or "workspace/" + filename not in data["files"]):
            raise ValueError(f"missing retained archive for {name}: rebuild the workspace libraries")
        result[name] = (crate, options.pack / "lib/workspace" / filename)

    # Recompute the old bindings from the dependency-only plan. Never
    # append another layer of --extern entries to a precompiled graph.
    if bindings(base["units"], *plan, result, relative) != data["units"]:
        raise ValueError("retained workspace library bindings changed")
    return base, result


def export(options, data, args, work, env, inventory, relative, before, loads):
    selected = packages(data, options.precompile, relative)
    required, test_only = edges(options.source, data, selected, relative, loads)
    groups = library_groups(options, selected)
    # Check every dependency closure before invoking any build scripts.
    plans = {key: edges(options.source, data, names, relative, loads) for key, names in groups.items()}
    if options.export_pack.exists() or options.export_pack.is_symlink():
        raise ValueError("choose a new directory for --export-pack")
    reused = {}
    previous = data["files"]
    combined = options.rebuild_libraries or options.reuse_library_group
    original = options.pack / ("dependencies.json" if combined else "pack.json")
    if options.reuse_library_group:
        key = options.reuse_library_group
        data, reused = retained(options, data, selected, groups[key], plans[key], relative, loads)
    fresh = {name: path for name, path in selected.items() if name not in reused}
    with tempfile.TemporaryFile() as stream:
        subprocess.run([*args, "--message-format=json-render-diagnostics"],
                       cwd=work, env=env, stdout=stream, check=True)
        stream.seek(0)
        artifacts = outputs(stream, work, options.target_dir, fresh)
        artifacts.update(reused)

    output = options.export_pack
    with tempfile.TemporaryDirectory(prefix=".local-libs-", dir=output.parent) as temp:
        pack = Path(temp) / "pack"
        pack.mkdir()
        libs = pack / "lib"
        manifest = original.read_bytes()
        if json.loads(manifest) != data:
            raise ValueError("dependency manifest changed during export")
        (pack / "dependencies.json").write_bytes(manifest)
        # The target helper supplies the original, verified platform
        # manifest even when the active kit has newer RustV packages.
        target_manifest = getattr(options, "pack_target_manifest", None)
        if target_manifest and "target_sdk" in data["toolchain"]:
            (pack / "target-sdk.version").write_bytes(target_manifest)
        copy_libraries(options.pack / "lib", libs)
        result = deepcopy(data)
        if inventory(libs, options.jobs) != data["files"]:
            raise ValueError("dependency pack changed during export")
        folder = libs / "workspace"
        copy_entries((src for _, src in artifacts.values()), folder)
        result["units"] = bindings(data["units"], required, test_only, artifacts, relative)
        if inputs(options.source, selected, inventory) != before:
            raise ValueError("workspace library sources changed during export")
        local = {"workspace/" + k: v for k, v in inventory(folder, options.jobs).items()}
        for _, archive in reused.values():
            name = "workspace/" + archive.name
            if local[name] != previous[name]:
                raise ValueError("retained workspace library changed during export")
        result["files"].update(local)
        result["workspace_libraries"] = {
            "inputs": before, "key": options.library_key, "dependencies": hashlib.sha256(manifest).hexdigest(),
            "archives": {name: path.name for name, (_, path) in artifacts.items()},
        }
        if groups:
            result["workspace_libraries"]["groups"] = {
                key: {"packages": names, "units": bindings(data["units"], *plans[key], artifacts, relative)}
                for key, names in groups.items()
            }
        result["format"] = 3
        (pack / "pack.json").write_text(json.dumps(result, sort_keys=True, indent=2) + "\n", encoding="utf-8")
        pack.rename(output)
    if reused:
        print("Reused workspace libraries:", ", ".join(sorted(reused)))
    print(f"Exported {len(artifacts)} workspace libraries in {output}")
