# SPDX-License-Identifier: GPL-3.0-only
"""Rebuild an application with two explicitly precompiled local libraries."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

KIT = Path(sys.argv[1] if len(sys.argv) > 1 else "build").resolve()
SUFFIX = ".exe" if os.name == "nt" else ""
COMPILER = KIT / ("rustv1" + SUFFIX)
TARGET = sys.argv[2] if len(sys.argv) > 2 else None
KEY = ["--library-key", "a" * 64]
LEAF = ["--library-key", "c" * 64]
GROUP = ["--library-group", LEAF[1] + "=leaf"]
RETAIN = ["--reuse-library-group", LEAF[1]]


def write(path, text):
    path.parent.mkdir(exist_ok=True, parents=True)
    path.write_text(text, encoding="utf-8")


def package(path, name, code, deps="", main=False):
    write(path / "Cargo.toml", f"""[package]
name = "{name}"
version = "0.1.0"
edition = "2021"
[dependencies]
{deps}
""")
    write(path / "src" / ("main.rs" if main else "lib.rs"), code)


with tempfile.TemporaryDirectory(prefix="RustV application libraries ") as tmp:
    base = Path(tmp).resolve()
    root = base / "input"
    env = dict(os.environ, CARGO_HOME=str(base / "empty"), CARGO_NET_OFFLINE="true",
               PYTHONDONTWRITEBYTECODE="1")
    app = root / "apps/main"
    lib = root / "libs/util"
    write(root / "RustV.toml", "[workspace]\n")
    write(root / "Cargo.toml", """[workspace]
resolver = "2"
members = ["libs/*", "apps/*"]
exclude = ["vendor/add"]
[workspace.dependencies]
util = { path = "libs/util" }
""")
    package(root / "vendor/add", "add", "pub fn plus(n: u64) -> u64 { n + 1 }\n")
    package(root / "libs/leaf", "leaf", "pub fn count() -> u64 { add::plus(5) }\n",
            'add = { path = "../../vendor/add" }')
    package(lib, "util", "pub fn count() -> u64 { leaf::count() + 1 }\n",
            'leaf = { path = "../leaf" }')
    write(lib / "build.rs", """fn main() {
    assert!(std::env::var_os("RUSTV_FAIL_IF_BUILD_SCRIPT").is_none());
}
""")
    package(root / "apps/helper", "helper", "pub fn read() -> u64 { util::count() }\n",
            "util.workspace = true")
    package(app, "example", """mod policy;
fn main() { println!("{}", policy::rustv::rv_next(helper::read())); }
#[test] fn packed_unit() { assert_eq!(policy::rustv::rv_next(helper::read()), leaf::count() + 2); }
""", """helper = { path = "../helper" }
[dev-dependencies]
leaf = { path = "../../libs/leaf" }
""", main=True)
    write(app / "src/lib.rs", "pub fn value() -> u64 { helper::read() }\n")
    write(app / "build.rs", """fn main() {
    assert!(std::env::var_os("RUSTV_SKIP_APP_SCRIPT").is_none());
}
""")
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=root, env=env, check=True)
    project = base / "project"
    subprocess.run([COMPILER, "project", "import", root, "-o", project], env=env, check=True)
    edit = project / "apps/main/src/policy.rv"
    write(edit, "fn next(int n) -> int { return n + 1; }\n")
    pack = base / "dependencies"
    export = base / "workspace pack"
    destination = base / "fresh target"
    producer = base / "producer"

    def run(action, archive, *flags, output=None, error=None):
        cmd = [COMPILER, "project", action, project, "--pack", archive, "--package", "example", *flags]
        if output:
            cmd.extend(["--target-dir", output])
        if action == "build":
            cmd.extend(["--jobs", "2"])
        if TARGET:
            cmd.extend(["--target", TARGET])
            if env.get("RUSTV_TEST_SDK_ROOT"):
                cmd.extend(["--sdk-root", env["RUSTV_TEST_SDK_ROOT"]])
        if env.get("RUSTV_TEST_BUNDLED"):
            cmd.append("--bundled")
        result = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=180)
        if error:
            assert result.returncode and error in result.stderr, result.stderr
        else:
            assert result.returncode == 0, result.stderr
        return result.stderr + result.stdout

    def libraries_only(archive, output, *flags):
        env["RUSTV_SKIP_APP_SCRIPT"] = "yes"
        try:
            log = run("build", archive, *flags, "--libraries-only", output=output)
        finally:
            del env["RUSTV_SKIP_APP_SCRIPT"]
        assert all(f"Compiling {name} " in log for name in ("leaf", "util")), log
        assert all(f"Compiling {name} " not in log for name in ("example", "helper", "add")), log
        assert not (output / ".native-pack/home/registry").exists()
        profile = output / (TARGET or "") / "debug"
        files = [p for p in profile.rglob("*") if p.is_file()]
        assert any(p.name.startswith("libutil") and p.suffix == ".rlib" for p in files), files
        for path in files:
            assert not path.name.startswith(("example", "libexample", "libhelper")), path

    # A kit with the unit test adapter can consume the same export for
    # compile-only and filtered runs. The development edge belongs only to
    # the harness, even when the package also builds a normal library.
    if (KIT / "native_test.rv").is_file():
        tests = base / "test dependencies"
        shared = base / "test export"
        out = base / "test build"
        flags = ["--test-bin", "example"]
        save = [*KEY, "--export-pack", shared, "--precompile", "leaf", "--precompile", "util", *GROUP]
        run("prepare", tests, *flags)
        libraries_only(tests, base / "test producer", *flags, *save)
        shutil.rmtree(tests)
        bindings = json.loads((shared / "pack.json").read_bytes())["units"]
        for kind in ("test", "lib"):
            unit = bindings["apps/main/example." + kind]
            assert any(value.startswith("leaf=workspace/") for value in unit) == (kind == "test")
        env["RUSTV_FAIL_IF_BUILD_SCRIPT"] = "yes"
        log = run("build", shared, *flags, *KEY, output=out)
        assert "Compiling example " in log and "Compiling helper " in log
        assert not any(f"Compiling {name} " in log for name in ("leaf", "add", "util"))
        if not TARGET:
            run("test", shared, *flags, *save, output=out, error="--export-pack requires build")
            log = run("test", shared, *flags, *KEY, "--filter", "packed_unit", output=out)
            assert "1 passed" in log and "Compiling " not in log
        del env["RUSTV_FAIL_IF_BUILD_SCRIPT"]
        group_out = base / "partial test build"
        log = run("build", shared, *flags, *LEAF, output=group_out)
        assert "Compiling util " in log and not any(f"Compiling {n} " in log for n in ("leaf", "add"))
        if not TARGET:
            log = run("test", shared, *flags, *LEAF, "--filter", "packed_unit", output=group_out)
            assert "1 passed" in log and "Compiling " not in log
            log = run("test", shared, *flags, "--rebuild-libraries", "--filter", "packed_unit",
                      output=base / "rebuilt unit")
            assert "1 passed" in log and "Compiling util " in log and "Compiling add " not in log
        print("Verified unit test library selection and development bindings")

    run("prepare", pack)
    original = (pack / "pack.json").read_bytes()
    source_mode = "--rebuild-libraries"
    run("build", pack, source_mode, output=producer, error="original dependency manifest")
    run("build", pack, "--libraries-only", output=producer, error="--libraries-only requires")
    flags = [*KEY, "--export-pack", export, "--precompile", "util"]
    run("build", pack, *flags, "--precompile", "example", output=producer, error="outside the precompiled set")
    run("build", pack, *flags, "--precompile", "util", output=producer, error="distinct workspace")
    run("build", pack, *flags, "--precompile", "unknown", output=producer, error="distinct workspace")
    run("build", pack, *KEY, "--export-pack", pack / "nested", "--precompile", "util",
        output=producer, error="separate directory")
    run("build", pack, *flags, output=producer, error="also precompile")
    assert not export.exists()
    flags += ["--precompile", "leaf"]
    run("build", pack, *GROUP, output=producer, error="--library-group requires")
    for key in ("bad", KEY[1]):
        run("build", pack, *flags, "--library-group", key + "=leaf", output=producer, error="distinct SHA-256")
    run("build", pack, *flags, *GROUP, *GROUP, output=producer, error="distinct SHA-256")
    for names in ("", "unknown", "leaf,util", "leaf,leaf"):
        run("build", pack, *flags, "--library-group", LEAF[1] + "=" + names, output=producer, error="proper subset")
    run("build", pack, *flags, "--library-group", LEAF[1] + "=util", output=producer, error="also precompile")
    assert not export.exists()
    libraries_only(pack, producer, *flags, *GROUP)
    print("Verified library-only export without compiling the application or running its build script")
    assert (pack / "pack.json").read_bytes() == original
    run("build", pack, *flags, output=producer, error="choose a new directory")
    info = json.loads((export / "pack.json").read_bytes())
    assert (export / "dependencies.json").read_bytes() == original
    target_manifest = pack / "target-sdk.version"
    if target_manifest.is_file():
        assert (export / target_manifest.name).read_bytes() == target_manifest.read_bytes()
    else:
        assert not (export / target_manifest.name).exists()
    assert set(info["workspace_libraries"]["archives"]) == {"util", "leaf"}
    assert info["format"] == 3 and len(info["workspace_libraries"]["inputs"]) == 2
    leaf = info["workspace_libraries"]["groups"][LEAF[1]]
    assert leaf["packages"] == ["leaf"]
    assert any(s.startswith("leaf=workspace/") for s in leaf["units"]["libs/util/util.lib"])
    assert all(not s.startswith("util=workspace/") for unit in leaf["units"].values() for s in unit)
    assert str(base) not in str(info)
    assert len(list((export / "lib/workspace").glob("*.rlib"))) == 2
    assert not list((pack / "lib").rglob("libutil*.rlib"))
    # Cargo outputs may be rewritten in place after exporting. Neither a
    # workspace archive nor an external dependency can be a hard link.
    for name in info["workspace_libraries"]["archives"].values():
        archive = export / "lib/workspace" / name
        original_file = next(producer.rglob(name))
        assert not original_file.samefile(archive)
        expected = archive.read_bytes()
        assert original_file.read_bytes() == expected
        original_file.write_bytes(b"new producer output")
        assert archive.read_bytes() == expected
    external = next((pack / "lib").rglob("libadd*.rlib"))
    copied = export / external.relative_to(pack)
    assert not external.samefile(copied)
    saved = copied.read_bytes()
    external.write_bytes(b"old producer being replaced")
    assert copied.read_bytes() == saved
    shutil.rmtree(producer)
    shutil.rmtree(pack)
    export = export.rename(base / "moved")
    copied = export / external.relative_to(pack)
    env["RUSTV_FAIL_IF_BUILD_SCRIPT"] = "yes"
    run("build", export, output=destination, error="--library-key")
    run("build", export, "--library-key", "b" * 64, output=destination, error="input mismatch")
    assert not destination.exists()
    log = run("build", export, *KEY, output=destination)
    assert "Compiling example " in log and "Compiling helper " in log
    for name in ("leaf", "add", "util"):
        assert "Compiling " + name + " " not in log
    assert not (destination / ".native-pack/home/registry").exists()
    suffix = SUFFIX if not TARGET else (".exe" if "windows" in TARGET else "")
    binary = destination / (TARGET or "") / "debug" / ("example" + suffix)
    assert binary.is_file()
    if not TARGET:
        assert subprocess.check_output([binary], text=True).strip() == "8"
    before = binary.stat().st_mtime_ns
    assert "Compiling " not in run("build", export, *KEY, output=destination)
    assert binary.stat().st_mtime_ns == before
    write(edit, "fn next(int n) -> int { return n + 2; }\n")
    assert "Compiling example " in run("build", export, *KEY, output=destination)
    if not TARGET:
        assert subprocess.check_output([binary], text=True).strip() == "9"
    library = project / "libs/util/src/lib.rv"
    source = library.read_bytes()
    old = library.stat()
    library.write_bytes(source.replace(b"+ 1", b"+ 2"))
    os.utime(library, ns=(old.st_atime_ns, old.st_mtime_ns))
    run("build", export, *KEY, output=destination, error="library sources changed")

    # Refresh one library in a clean directory. The group is identified by
    # both its caller-supplied key and its complete, current source snapshot.
    fresh = base / "refreshed group"
    refresh = base / "refresh producer"
    save = ["--export-pack", fresh, *KEY, "--precompile", "util", "--precompile", "leaf"]
    run("build", export, *save, *GROUP, *RETAIN, output=refresh, error="requires --libraries-only")
    save.append("--libraries-only")
    run("build", export, *save, *RETAIN, output=refresh, error="matching --library-group")
    run("build", export, *save, *RETAIN, *GROUP, source_mode, output=refresh, error="without --rebuild")
    run("build", export, *save, "--reuse-library-group", "bad", output=refresh, error="SHA-256")
    run("build", export, *save, "--library-group", "b" * 64 + "=leaf", "--reuse-library-group", "b" * 64,
        output=refresh, error="input mismatch")
    run("build", export, *save, "--library-group", LEAF[1] + "=util", *RETAIN,
        output=refresh, error="group packages changed")
    assert not refresh.exists() and not fresh.exists()
    save.extend([*RETAIN, *GROUP])
    run("build", export, *save, output=destination, error="separate target directory")

    # A single installed export must be sufficient for editing its own
    # libraries, even after removing the original pack and producer.
    alternate = base / "from source"
    run("build", export, source_mode, *KEY, output=alternate, error="only for a new export")
    recipe = export / "dependencies.json"
    recipe.write_bytes(original + b" ")
    run("build", export, source_mode, output=alternate, error="original dependency manifest")
    recipe.write_bytes(original)
    assert not alternate.exists()
    run("build", export, source_mode, output=destination, error="separate target directory")
    del env["RUSTV_FAIL_IF_BUILD_SCRIPT"]
    # The intermediate library changed, but its dependency can stay frozen.
    partial = base / "partial"
    run("build", export, *LEAF, output=destination, error="separate target directory")
    log = run("build", export, *LEAF, output=partial)
    assert all(f"Compiling {name} " in log for name in ("util", "helper", "example"))
    assert all(f"Compiling {name} " not in log for name in ("leaf", "add"))
    assert not (partial / ".native-pack/home/registry").exists()
    if not TARGET:
        assert subprocess.check_output([partial / binary.relative_to(destination)], text=True).strip() == "10"
    assert "Compiling " not in run("build", export, *LEAF, output=partial)
    base_source = project / "libs/leaf/src/lib.rv"
    saved_leaf = base_source.read_bytes()
    base_source.write_bytes(saved_leaf + b"\n// new input\n")
    run("build", export, *LEAF, output=partial, error="library sources changed")
    run("build", export, *save, output=refresh, error="retained workspace library sources changed")
    base_source.write_bytes(saved_leaf)
    print("Verified partial workspace rebuild, group cache isolation and retained source checks")
    copied.write_bytes(saved + b"modified dependency")
    run("build", export, *LEAF, output=partial, error="library inventory mismatch")
    run("build", export, source_mode, output=alternate, error="library inventory mismatch")
    copied.write_bytes(saved)
    # Reject stale, unsafe or unbound archives before invoking the producer.
    record = export / "pack.json"
    original_record = record.read_bytes()
    active = info["workspace_libraries"]
    retained = export / "lib/workspace" / active["archives"]["leaf"]
    contents = retained.read_bytes()
    retained.write_bytes(contents + b"wrong bytes")
    run("build", export, *save, output=refresh, error="library inventory mismatch")
    retained.write_bytes(contents)
    assert not fresh.exists()
    for filename, reason in [("../wrong.rlib", "invalid pack path"), ("missing.rlib", "missing retained"),
                             (active["archives"]["util"], "bindings changed")]:
        invalid = json.loads(original_record)
        invalid["workspace_libraries"]["archives"]["leaf"] = filename
        record.write_text(json.dumps(invalid), encoding="utf-8")
        run("build", export, *save, output=base / reason, error=reason)
        assert not fresh.exists()
    record.write_bytes(original_record)

    env["RUSTV_SKIP_APP_SCRIPT"] = "yes"
    log = run("build", export, *save, output=refresh)
    assert "Reused workspace libraries: leaf" in log and "Compiling util " in log
    assert all(f"Compiling {name} " not in log for name in ("leaf", "add", "example", "helper"))
    assert not (refresh / ".native-pack/home/registry").exists()
    assert not (fresh / retained.relative_to(export)).samefile(retained)
    refreshed_leaf = fresh / retained.relative_to(export)
    assert refreshed_leaf.read_bytes() == contents
    retained.write_bytes(b"replacing the previous export")
    assert refreshed_leaf.read_bytes() == contents
    retained.write_bytes(contents)
    assert (fresh / "dependencies.json").read_bytes() == original
    assert json.loads((fresh / "pack.json").read_bytes())["workspace_libraries"]["groups"] == active["groups"]
    assert record.read_bytes() == original_record
    # Exercise the direct-binding fallback for an older group with no index.
    previous = json.loads(original_record)
    del previous["workspace_libraries"]["archives"]
    record.write_text(json.dumps(previous), encoding="utf-8")
    another = base / "legacy fresh"
    log = run("build", export, "--export-pack", another, *save[2:], output=base / "legacy refresh")
    assert "Reused workspace libraries: leaf" in log and "Compiling leaf " not in log
    assert (another / retained.relative_to(export)).read_bytes() == contents
    record.write_bytes(original_record)
    del env["RUSTV_SKIP_APP_SCRIPT"]
    check = base / "independent consumer"
    log = run("build", fresh, *KEY, output=check)
    assert "Compiling example " in log
    assert all(f"Compiling {name} " not in log for name in ("leaf", "util", "add"))
    if not TARGET:
        assert subprocess.check_output([check / binary.relative_to(destination)], text=True).strip() == "10"
    print("Verified independent library group refresh, archive verification and consumer output")

    # A group can retain leaf and util while rebuilding helper. Only util
    # has a direct consumer outside the group in the application graph.
    upper = base / "previous three"
    key = "e" * 64
    save_three = [*KEY, "--libraries-only", "--precompile", "leaf", "--precompile", "util",
                  "--precompile", "helper", "--library-group", key + "=util,leaf"]
    run("build", export, source_mode, *save_three, "--export-pack", upper, output=base / "three producer")
    previous = json.loads((upper / "pack.json").read_bytes())
    group = previous["workspace_libraries"]["groups"][key]
    assert all(not arg.startswith("leaf=workspace/") for args in group["units"].values() for arg in args)
    for legacy in (False, True):
        if legacy:
            filenames = previous["workspace_libraries"].pop("archives")
            assert filenames == {name: f"lib{name}.rlib" for name in ("leaf", "util", "helper")}
            (upper / "pack.json").write_text(json.dumps(previous), encoding="utf-8")
        replacement = base / f"three refreshed {legacy}"
        if legacy:
            # An unindexed, noncanonical transitive filename must never
            # be inferred from the crate name or an archive glob.
            old = upper / "lib/workspace/libleaf.rlib"
            moved = old.rename(old.with_name("libleaf-abc123.rlib"))
            changed = json.loads((upper / "pack.json").read_bytes())
            files = changed["files"]
            files["workspace/" + moved.name] = files.pop("workspace/" + old.name)
            (upper / "pack.json").write_text(json.dumps(changed), encoding="utf-8")
            run("build", upper, *save_three, "--reuse-library-group", key, "--export-pack", replacement,
                output=base / "unbound leaf", error="missing retained archive for leaf")
            assert not replacement.exists()
            moved.rename(old)
            (upper / "pack.json").write_text(json.dumps(previous), encoding="utf-8")
        env["RUSTV_FAIL_IF_BUILD_SCRIPT"] = "yes"
        log = run("build", upper, *save_three, "--reuse-library-group", key, "--export-pack", replacement,
                  output=base / f"reuse two {legacy}")
        assert "Reused workspace libraries: leaf, util" in log and "Compiling helper " in log
        assert all(f"Compiling {n} " not in log for n in ("example", "add", "util", "leaf"))
        target = base / f"three consumer {legacy}"
        log = run("build", replacement, *KEY, output=target)
        assert "Compiling example " in log
        assert all(f"Compiling {n} " not in log for n in ("helper", "add", "util", "leaf"))
        if not TARGET:
            assert subprocess.check_output([target / binary.relative_to(destination)], text=True).strip() == "10"
        del env["RUSTV_FAIL_IF_BUILD_SCRIPT"]
    print("Verified transitive dependency retention in both indexed and earlier library-only exports")

    log = run("build", export, source_mode, output=alternate)
    assert "Compiling add " not in log
    assert all("Compiling " + name + " " in log for name in ("leaf", "util", "helper", "example"))
    assert not (alternate / ".native-pack/home/registry").exists()
    if not TARGET:
        assert subprocess.check_output([alternate / binary.relative_to(destination)], text=True).strip() == "10"
    assert "Compiling " not in run("build", export, source_mode, output=alternate)

    # Refresh from the new local outputs and consume the result independently.
    updated = base / "new export"
    log = run("build", export, source_mode, "--export-pack", updated, *KEY,
              "--precompile", "util", "--precompile", "leaf", output=alternate)
    assert "Compiling " not in log
    assert (updated / "dependencies.json").read_bytes() == original
    if target_manifest.is_file():
        assert (updated / target_manifest.name).read_bytes() == target_manifest.read_bytes()
    assert len(list((updated / "lib/workspace").glob("*.rlib"))) == 2
    env["RUSTV_FAIL_IF_BUILD_SCRIPT"] = "yes"
    consumer = base / "new target"
    log = run("build", updated, *KEY, output=consumer)
    assert all("Compiling " + name + " " not in log for name in ("leaf", "add", "util"))
    if not TARGET:
        assert subprocess.check_output([consumer / binary.relative_to(destination)], text=True).strip() == "10"

    library.write_bytes(source)
    archive = next((export / "lib/workspace").glob("*.rlib"))
    old = archive.stat()
    data = archive.read_bytes()
    archive.write_bytes(data[:-1] + bytes([data[-1] ^ 1]))
    os.utime(archive, ns=(old.st_atime_ns, old.st_mtime_ns))
    run("build", export, *KEY, output=destination, error="library inventory mismatch")
    print("Verified workspace library closure, relocation, edits, input keys, damage and source rebuilds")
