# SPDX-License-Identifier: GPL-3.0-only
"""Build plain and mixed programs, then verify whole-set failure behavior."""

import os
from pathlib import Path
import struct
import subprocess
import sys
import tempfile

from multi_target import run, snapshot
from portable_sdk import SUFFIX, cache_environment, check_target


MANIFEST = """[[program]]
name = "plain-app"
sources = ["show.rv", "shared value.rv"]

[[program]]
name = "mixed"
rust-host = "show.rs"
sdk-crates = ["serde_json"]
deny-warnings = true
sources = ["shared value.rv"]
"""


def edit_file_list(driver, work, target, native):
    work.mkdir()
    cache = work / "cache"
    output = work / "out"
    exe = output / target / ("edit.exe" if "-windows-" in target else "edit")
    links = cache / "rustv-v1" / target
    modules = cache / "rustv-incremental/edit" / target / "rustv-app"
    env = cache_environment(target)

    def build(sources, value, *, hit=False, manifest="app.toml", incremental=True, **settings):
        file = work / manifest
        file.write_text(f'[[program]]\nname = "edit"\nsources = [{sources}]\n', encoding="utf-8")
        args = [driver, "build", "--programs", file, "--out-dir", output,
                "--target", target, "--cache-dir", cache]
        if incremental:
            args.append("--incremental")
        result = subprocess.run(args, cwd=work, env={**env, **settings},
                                capture_output=True, timeout=180, text=True)
        if value is None:
            assert result.returncode != 0 and "unfinished.rv" in result.stderr, result.stderr
            assert not exe.exists()
            return
        assert result.returncode == 0, result.stderr
        assert (f"reused {target} " in result.stderr) == hit, result.stderr
        check_target(exe, target)
        if native:
            assert subprocess.check_output([exe], timeout=15).strip() == value
        exe.unlink()

    (work / "main.rv").write_text("fn main() { print(int_text(value())); }\n", encoding="utf-8")
    (work / "nested").mkdir()
    helper = work / "nested/main.rv"
    helper.write_text("fn value() -> int { return 41; }\n", encoding="utf-8")
    original = '"main.rv", "nested/main.rv"'
    build(original, b"41")
    helper.write_text("fn value() -> int {\n    return 41; // unchanged\n}\n", encoding="utf-8")
    build(original, b"41", hit=True)
    link, = links.glob("*.rvc")
    module, = modules.iterdir()
    # An ignored name leaves the entry intact. A compiler override
    # bypasses reads and writes. A tracked setting participates in the key.
    build(original, b"41", hit=True, RUSTV_TEST_LABEL="ignored")
    build(original, b"41", RUSTC_RUSTV_TEST_LABEL="override")
    build(original, b"41", hit=True)
    build(original, b"41", ZIG_RUSTV_TEST_LABEL="first")
    build(original, b"41", hit=True, ZIG_RUSTV_TEST_LABEL="first")
    build(original, b"41", ZIG_RUSTV_TEST_LABEL="second")

    first = work / "added.rv"
    first.write_text("fn extra() -> int { return 1; }\n", encoding="utf-8")
    helper.write_text("fn value() -> int { return 41 + extra(); }\n", encoding="utf-8")
    build('"added.rv", ' + original, b"42")
    build(original + ', "added.rv"', b"42", hit=True)
    first.rename(work / "other.rv")
    build('"other.rv", ' + original, b"42")
    helper.write_text("fn value() -> int { return 43; }\n", encoding="utf-8")
    build(original, b"43")
    assert list(links.glob("*.rvc")) == [link] and list(modules.iterdir()) == [module]

    # The same name in a different manifest owns its own link and intermediates.
    build(original, b"43", manifest="another.toml")
    assert len(list(links.glob("*.rvc"))) == len(list(modules.iterdir())) == 2
    build(original, b"43", hit=True, manifest="nested/../app.toml")

    # Changing compilation mode invalidates the executable. An unsuccessful
    # edit must leave the last good link available for the restored list.
    build(original, b"43", incremental=False)
    (work / "unfinished.rv").write_text("fn unfinished() {\n", encoding="utf-8")
    build('"unfinished.rv", ' + original, None, incremental=False)
    build(original, b"43", hit=True, incremental=False)
    build('"other.rv", ' + original, b"43", incremental=False)
    build(original + ', "other.rv"', b"43", hit=True, incremental=False)
    assert len(list(links.glob("*.rvc"))) == len(list(modules.iterdir())) == 2
    assert not list(cache.rglob("*.rs"))


def exercise(kit, driver, work):
    help_text = "\n".join(run(driver, work, "--help"))
    assert "--programs" in help_text and "--program NAME" in help_text
    targets = run(driver, work, "targets")
    root = kit / "targets" if (kit / "targets").is_dir() else kit
    pack = root / targets[0] if root != kit else kit
    lines = (pack / "sdk.version").read_text(encoding="utf-8").splitlines()
    host, = [s.split()[1] for s in lines if s.startswith("host: ")]
    primary = host if host in targets else targets[0]
    edit_file_list(driver, work / "file edits", primary, primary == host)

    project = work / "source π"
    project.mkdir()
    file = project / "tools.toml"
    file.write_text(MANIFEST, encoding="utf-8")
    source = project / "show.rv"
    source.write_text("fn main() { print(int_text(total())); }\n", encoding="utf-8")
    shared = project / "shared value.rv"
    shared.write_text("fn total() -> int { return 42; }\n", encoding="utf-8")
    native = project / "show.rs"
    original = '''include!(env!("RUSTV_MODULE"));
fn main() {
    println!("{}", serde_json::to_string(&rustv::rv_total()).unwrap());
}
'''
    native.write_text(original, encoding="utf-8")
    out = work / "artifacts"
    args = ["build", "--programs", file, "--out-dir", out, "--cache-dir", work / "cache"]

    # Validate an unselected row too. Repeated separators and inner dots
    # name the same source, even though the field preserves its spelling.
    for bad, problem in (
        ('name = "cOm9"\nsources = ["show.rv"]', "invalid or duplicate program name"),
        ('name = "other"\nsources = ["src//one.rv", "src/./one.rv"]', "duplicate source"),
        ('name = "other"\ndeny-warnings = false', "require rust-host"),
        ('name = "other"\nrust-host = "show.rs"\ndeny-warnings = "yes"', "needs a boolean"),
    ):
        file.write_text(MANIFEST + "\n[[program]]\n" + bad + "\n", encoding="utf-8")
        run(driver, work, *args, "--program", "plain-app", fail=problem)
        assert not out.exists()
    file.write_text(MANIFEST, encoding="utf-8")

    def verify(triple, expected):
        for name in ("plain-app", "mixed"):
            exe = out / triple / (name + (".exe" if "-windows-" in triple else ""))
            check_target(exe, triple)
            if triple == host:
                assert subprocess.check_output([exe], timeout=15).strip() == expected

    run(driver, work, *args, "--all-targets", "--jobs", "2", "--sdk-root", root,
        RUSTV_TARGET_DIR=str(work / "ignored"))
    assert len(snapshot(out)) == 2 * len(targets)
    for target in targets:
        slots = work / "cache/rust-hosts/mixed" / target / "rust-host"
        assert any(slots.iterdir())
    assert not list((work / "cache").rglob("*.rs"))
    for target in targets:
        verify(target, b"42")

    windows = "x86_64-pc-windows-gnu"
    if windows in targets:
        sdk = root / windows if root != kit else kit
        if ("prebuilt-runtime" in (sdk / "sdk.version").read_text(encoding="utf-8").splitlines()
                and "CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER" not in os.environ):
            # Rust hosts must still recompile includes and relink. Wall clock
            # timestamps in the linker would make an identical build differ.
            for name in ("plain-app.exe", "mixed.exe"):
                pe = (out / windows / name).read_bytes()
                header, = struct.unpack_from("<I", pe, 60)
                assert pe[header + 8:header + 12] == bytes(4), "non-reproducible PE timestamp"

    # Repeat the same manifest. Check the final destination after all targets
    # succeed, including the outer staging directory used by --programs.
    if "RUSTV_FORCE_REBUILD" not in os.environ:
        hashes = snapshot(out)
        stamps = {}
        for relative in hashes:
            path = out / relative
            os.utime(path, (1_600_000_000, 1_600_000_000))
            stamps[relative] = path.stat().st_mtime_ns
        run(driver, work, *args, "--all-targets", "--jobs", "2", "--sdk-root", root)
        repeated = snapshot(out)
        assert repeated.keys() == hashes.keys()
        for relative, digest in hashes.items():
            if repeated[relative] == digest:
                assert (out / relative).stat().st_mtime_ns == stamps[relative], f"rewrote {relative}"

    chosen = ["--target", primary]
    variants = run(driver, work, "sdk-crates", "--variants")
    selected, = [line.split()[1] for line in variants if line.startswith(f"{primary} serde_json#")]
    file.write_text(MANIFEST.replace("serde_json", selected), encoding="utf-8")
    explicit = work / "explicit cache"
    run(driver, work, *args[:-2], *chosen, "--incremental-dir", explicit)
    assert (explicit / "plain-app" / primary / "rustv-app").is_dir()
    assert (explicit / "mixed" / primary / "rust-host").is_dir()
    assert not list(explicit.rglob("*.rs"))
    verify(primary, b"42")
    versions = run(driver, work, "sdk-crates", "--versions")
    choices = [line.split()[1] for line in versions if line.startswith(f"{primary} serde_json@")]
    if choices:
        version, = choices
        file.write_text(MANIFEST.replace("serde_json", version), encoding="utf-8")
    else:
        file.write_text(MANIFEST, encoding="utf-8")
    shared.write_text("fn total() -> int { return 43; }\n", encoding="utf-8")
    run(driver, work, *args, *chosen, "--jobs", "2", "--sdk-only",
        RUSTV_INCREMENTAL_DIR=str(work / "incremental"))
    assert (work / "incremental/mixed" / primary / "rust-host").is_dir()
    for target in targets:
        verify(target, b"43" if target == primary else b"42")

    file.write_text(MANIFEST, encoding="utf-8")
    # Partial builds still validate the manifest, but they should not require
    # libraries or compile sources used only by other programs.
    before = snapshot(out)
    suffix = ".exe" if "-windows-" in primary else ""
    plain = Path(primary) / ("plain-app" + suffix)
    mixed = Path(primary) / ("mixed" + suffix)
    file.write_text(MANIFEST.replace("serde_json", "unavailable"), encoding="utf-8")
    shared.write_text("fn total() -> int { return 45; }\n", encoding="utf-8")
    native.write_text('compile_error!("omitted");\n', encoding="utf-8")
    result = run(driver, work, *args, *chosen, "--program", "plain-app", "--incremental")
    assert [Path(line).name for line in result] == [plain.name]
    roots = work / "cache/rustv-incremental"
    assert any((roots / "plain-app" / primary / "rustv-app").iterdir())
    assert not (roots / "mixed").exists()
    assert not list(roots.rglob("*.rs"))
    after = snapshot(out)
    assert {k for k in before if after[k] != before[k]} == {plain}
    run(driver, work, *args, *chosen, "--program", "mixed", fail="missing or ambiguous SDK crate")
    assert snapshot(out) == after
    native.write_text(original, encoding="utf-8")
    file.write_text(MANIFEST, encoding="utf-8")
    result = run(driver, work, *args, *chosen, "--program", "mixed")
    assert [Path(line).name for line in result] == [mixed.name]
    verify(primary, b"45")
    shared.write_text("fn total() -> int { return 43; }\n", encoding="utf-8")
    result = run(driver, work, "build", "--program", "mixed", *args[1:], *chosen,
                 "--program", "plain-app")
    assert [Path(line).name for line in result] == [plain.name, mixed.name]
    verify(primary, b"43")
    before = snapshot(out)
    for flags, message in [
        (["--program"], "missing value for --program"),
        (["--program", "Mixed"], "unknown program"),
        (["--program", "mixed", "--program", "absent"], "unknown program"),
        (["--program", "mixed", "--program", "mixed"], "duplicate program selection"),
    ]:
        run(driver, work, *args, *chosen, *flags, fail=message)
    run(driver, work, "build", "--program", "mixed", source, "-o", "bad",
        fail="--program requires --programs")
    run(driver, work, "build", "--incremental", source, "-o", "bad",
        fail="--incremental requires --cache-dir")
    run(driver, work, *args, "--incremental", "--incremental", fail="unexpected --incremental")
    assert snapshot(out) == before

    # The first program succeeds, the second fails. Neither output may change.
    before = snapshot(out)
    shared.write_text("fn total() -> int { return 44; }\n", encoding="utf-8")
    native.write_text('compile_error!("stop here");\n', encoding="utf-8")
    run(driver, work, *args, *chosen, "--jobs", "1", fail="mixed: build failed")
    assert snapshot(out) == before and not list(out.rglob(".rustv-*"))
    native.write_text(original, encoding="utf-8")
    run(driver, work, *args, *chosen, "--jobs", "1")
    verify(primary, b"44")
    before = snapshot(out)

    for text, error in [
        ("", "expected at least one"),
        (MANIFEST.replace('name = "mixed"', 'name = "PLAIN-app"'), "duplicate program"),
        (MANIFEST.replace("plain-app", "CON"), "invalid or duplicate"),
        (MANIFEST.replace("plain-app", "../outside"), "invalid or duplicate"),
        (MANIFEST.replace('"show.rv"', '"../show.rv"'), "relative .rv"),
        (MANIFEST.replace('"show.rs"', '"../show.rs"'), "relative .rs"),
        (MANIFEST.replace('"show.rv"', '"shared value.rv"'), "duplicate source"),
        (MANIFEST.replace("serde_json", "missing_library"), "missing or ambiguous SDK crate"),
        (MANIFEST.replace("serde_json", selected + "0"), "missing or ambiguous SDK crate"),
        (MANIFEST.replace('"serde_json"', f'"{selected}", "serde_json"'), "duplicate SDK crate"),
        (MANIFEST.replace('"serde_json"', '"serde_json", "serde_json"'), "duplicate SDK crate"),
        (MANIFEST.replace('"serde_json"', '"--not-an-option"'), "invalid SDK crate"),
        (MANIFEST.replace('rust-host = "show.rs"', ""), "require rust-host"),
        (MANIFEST.replace("true", "1"), "needs a boolean"),
        (MANIFEST.replace("deny-warnings", "unexpected"), "unknown program key"),
        ('[[program]]' + '\nname = "test"\n', "needs sources"),
        ("#" * 65537, "exceeds 64 KiB"),
    ]:
        file.write_text(text, encoding="utf-8")
        run(driver, work, *args, *chosen, fail=error)
    file.write_text(MANIFEST, encoding="utf-8")
    run(driver, work, "build", "--programs", file, fail="--out-dir")
    run(driver, work, *args, *chosen, "--rust-host", native, fail="--programs")
    run(driver, work, *args, *chosen, "-o", "bad", fail="--programs")
    # The plain program embeds an existing file at the *other* program's
    # final path. Temporary staging must not hide this output alias.
    links = project / "links"
    collision = links / primary / ("mixed.exe" if "-windows-" in primary else "mixed")
    collision.parent.mkdir(parents=True)
    collision.write_bytes(b"preserve")
    saved = source.read_bytes()
    asset = collision.relative_to(project).as_posix()
    source.write_text(f'fn main() {{ print(embed_text("{asset}")); }}\n', encoding="utf-8")
    run(driver, work, "build", "--programs", file, "--out-dir", links, *chosen,
        "--jobs", "1", fail="output aliases source")
    run(driver, work, "build", "--programs", file, "--out-dir", links, *chosen,
        "--program", "mixed", fail="output aliases source")
    assert collision.read_bytes() == b"preserve"
    source.write_bytes(saved)
    if os.name == "posix":
        collision.unlink()
        os.link(source, collision)
        run(driver, work, "build", "--programs", file, "--out-dir", links, *chosen,
            "--program", "mixed", fail="output aliases source")
        assert collision.read_bytes() == saved
        collision.unlink()
        outside = work / "outside.rv"
        source.rename(outside)
        source.symlink_to(outside)
        run(driver, work, *args, *chosen, fail="inside the project")
        source.unlink()
        outside.rename(source)
        temp = out / "elsewhere"
        (out / primary).rename(temp)
        (out / primary).symlink_to(temp, target_is_directory=True)
        run(driver, work, *args, *chosen, fail="expected a target directory")
        (out / primary).unlink()
        temp.rename(out / primary)
    assert snapshot(out) == before and not list(work.rglob(".rustv-*"))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("usage: python3 tests/sdk/portable_programs.py SDK")
    sdk = Path(sys.argv[1]).resolve()
    for stage in ("rustv0", "rustv1"):
        with tempfile.TemporaryDirectory(prefix="portable programs ") as temp:
            exercise(sdk, sdk / (stage + SUFFIX), Path(temp))
        print(stage, "passed program manifest checks")
