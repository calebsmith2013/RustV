# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the real driver, a native Cargo entry point and a RustV module."""
from pathlib import Path
import errno
import json
import os
import shutil
import subprocess
import sys
import tempfile


def main(compiler):
    def project(*args, fail=False, raw=False, stderr=False, jobs=None, temp=None, cwd=None):
        env = os.environ.copy()
        env["RUSTV_RAW_ERRORS"] = "1" if raw else "0"
        if jobs is not None:
            env["RUSTV_PROJECT_JOBS"] = str(jobs)
        if temp is not None:
            env["TMPDIR"] = str(temp)
        if args[0] == "test":
            env["CARGO_TARGET_DIR"] = str(root / "unrelated cache")
        run = subprocess.run([compiler, "project", *args], env=env, cwd=cwd, capture_output=True)
        assert (run.returncode != 0) == fail, (args, run.stdout, run.stderr)
        return run.stderr if fail or stderr else run.stdout

    with tempfile.TemporaryDirectory(prefix="rustv mixed ") as tree:
        root = Path(tree)
        conversion_workers(root, project)
        workspace(root, project)
        lockfile(root, project)
        lockfile_paths(root, project)
        lockfile_standalone(root, project)
        lockfile_standalone_membership(root, project)
        if os.name == "posix":
            lockfile_non_utf8(root, project)
        diagnostics(root, project)
        original = root / "original"
        (original / "src").mkdir(parents=True)
        (original / "Cargo.toml").write_text(
            '[package]\nname="mixed"\nversion="0.1.0"\nedition="2021"\n'
        )
        src = original / "src/main.rs"
        body = b"""mod score;
mod digest;
mod caption;
fn read(values: Vec<u64>) -> Option<u64> {
    values.into_iter().next()
}
fn main() {
    let score = score::rustv::rv_score(read(vec![7]).unwrap_or(0));
    std::fs::write("actual.txt", score.to_string()).unwrap();
}
#[test]
fn isolated_target() {
    assert!(std::env::var_os("CARGO_TARGET_DIR").is_none());
    let mut bytes = [42, 99, 0];
    assert_eq!(digest::rustv::rv_change(&mut bytes, &[7]), 42);
    assert_eq!(bytes, [7, 99, 0]);
    let line = caption::rustv::native::View::Read(b"A1");
    assert_eq!(caption::rustv::rv_read(line, |c| c >= 65), Some("a".to_owned()));
}
"""
        src.write_bytes(body)
        data = original / "bytes.bin"
        data.write_bytes(bytes(range(256)))
        (original / "target").mkdir()
        (original / "target/ignore.rs").write_text("not valid syntax")
        port = root / "port"
        project("import", original, "-o", port)
        project("import", original, "-o", port, fail=True)
        entry = port / "src/main.rv"
        assert entry.read_bytes() == project("translate", src)
        assert b"fn read(list<int> values) -> option<int>" in entry.read_bytes()
        assert not (port / "src/main.rs").exists()
        assert not (port / "target").exists()
        assert project("lower", entry) == body
        module = port / "src/score.rv"
        module.write_text("// use native; is not an import here\n"
                          'fn note() -> text { return "use native;"; }\n'
                          "fn score(int n) -> int { let mut xs = [n; 2]; "
                          "xs[1] += xs[0]; return xs[1]; }\n")
        (port / "src/digest.rv").write_text(
            "use std math;\nuse  native ;\n"
            "export fn change(native.Buffer dst, native.View src) -> int {\n"
            "    let previous = native.u8(native.view(dst), 0);\n"
            "    native.put_u8(dst, 0, native.u8(src, 0));\n"
            "    return previous;\n"
            "}\n"
        )
        (port / "src/caption.rv").write_text(
            'use native; use std text; // export fn is not requested\n'
            'fn kind() -> text { return "export fn"; }\n'
            'fn read(native.View line, fn(int) -> bool accept) -> option<text> {\n'
            '    let some(c) = native.utf8_codepoint(line, 0) else { return none(); };\n'
            '    if !accept(c) { return none(); }\n'
            '    let mut result = "";\n'
            '    text_push_codepoint(result, c);\n'
            '    return some(text.lower(result));\n'
            '}\n'
        )
        project("verify", port)
        emitted = root / "generated"
        project("emit", port, "-o", emitted)
        assert (emitted / "src/main.rs").read_bytes() == body
        assert b"pub fn rv_score" in (emitted / "src/score.rs").read_bytes()
        assert b"&mut [u8]" in (emitted / "src/digest.rs").read_bytes()
        assert b"rv_read" in (emitted / "src/caption.rs").read_bytes()
        assert (emitted / "bytes.bin").read_bytes() == data.read_bytes()
        modules = root / "modules"
        project("emit", port, "-o", modules, "--modules-only")
        assert (modules / "src/main.rs").read_bytes() == body
        assert not (modules / "bytes.bin").exists()
        assert not (modules / "Cargo.toml").exists()
        assert not (port / ".rustv").exists()
        project("run", port, "--", "--offline", "--quiet")
        assert (port / "actual.txt").read_bytes() == b"14"
        assert (port / ".rustv/target/debug").is_dir()
        # Program arguments after Cargo's -- delimiter belong to the app.
        project("run", port, "--", "--offline", "--quiet", "--", "--target-dir")
        custom = root / "test target"
        project("test", port, "--", "--offline", "--target-dir", custom)
        assert (custom / "debug").is_dir()
        assert not (root / "unrelated cache").exists()
        project("test", port, "--", "--offline", f"--target-dir={custom}")
        assert src.read_bytes() == body
        module.write_text("fn score(int n) -> int { return n + ; }")
        bad = root / "bad"
        assert b"score.rv" in project("emit", port, "-o", bad, fail=True)
        assert not bad.exists()
        collision = original / "src/main.rv"
        collision.write_text("unrelated file")
        assert b"conflicts" in project("import", original, "-o", bad, fail=True)
        assert not bad.exists()
        if os.name == "posix":
            collision.unlink()
            collision.symlink_to(data)
            assert b"regular" in project("import", original, "-o", bad, fail=True)
            assert not bad.exists()
    print("native and synchronous RustV project tests passed")


def conversion_workers(root, project):
    def snapshot(folder):
        return {p.relative_to(folder): p.read_bytes() for p in folder.rglob("*") if p.is_file()}

    original = root / "worker sources"
    (original / "src").mkdir(parents=True)
    (original / "Cargo.toml").write_text("[workspace]\n")
    (original / "asset.bin").write_bytes(bytes(range(255, -1, -1)))
    for i in range(36):
        body = f"// λ {i}\r\nfn item_{i}(v: Vec<u64>) -> usize {{ v.len() }}\r\n"
        (original / f"src/item_{i}.rs").write_bytes(body.encode())
    single = root / "one worker"
    port = root / "many workers"
    project("import", original, "-o", single, jobs=1)
    project("import", original, "-o", port, jobs=6)
    assert snapshot(single) == snapshot(port)
    roundtrip = root / "roundtrip"
    project("emit", port, "-o", roundtrip, jobs=5)
    assert snapshot(original) == snapshot(roundtrip)

    # Keep the actual checked lowering for tools that immediately assemble
    # a mixed backend. It is an output snapshot, never a source of truth.
    checked = root / "with checked output"
    project("import", original, "-o", checked, "--keep-lowered", jobs=4)
    native = {n: v for n, v in snapshot(checked).items() if ".rustv" not in n.parts}
    assert native == snapshot(single) and not (single / ".rustv").exists()
    lowered = checked / ".rustv/lowered"
    assert snapshot(lowered) == {p: v for p, v in snapshot(original).items() if p.suffix == ".rs"}
    (lowered / "src/item_1.rs").write_bytes(b"stale")
    emitted = root / "after snapshot edit"
    project("emit", checked, "-o", emitted)
    assert snapshot(emitted) == snapshot(original)
    project("import", original, "-o", checked, "--keep-lowered", fail=True)
    invalid = original / "src/invalid.rs"
    invalid.write_text("fn unfinished(")
    failed = root / "failed import"
    project("import", original, "-o", failed, "--keep-lowered", fail=True)
    assert not failed.exists()
    invalid.unlink()
    project("emit", checked, "-o", failed, "--keep-lowered", fail=True)
    assert not failed.exists()

    # Ordinary modules invoke separate emit-sync processes. Simultaneous
    # translations must never share a scratch directory or an output file.
    for i in range(12):
        (port / f"src/value_{i}.rv").write_text(f"fn score_{i}() -> int {{ return {i}; }}\n")
    project("verify", port, jobs=4)
    first, second = root / "sequential", root / "concurrent"
    project("emit", port, "-o", first, jobs=1)
    project("emit", port, "-o", second, jobs=4)
    assert snapshot(first) == snapshot(second)
    staged = Path(os.fsdecode(project("stage", port, jobs=4)).strip())
    previous = snapshot(staged)
    reuse_translations(port, staged, project)
    assert previous == snapshot(staged)
    index = staged.parent / ".rustv-native-v1"
    known = index.read_bytes()
    for i in (33, 7, 25):
        (port / f"src/item_{i}.rv").write_bytes(b"use rust native;\nfn broken(\n")
    serial = project("stage", port, jobs=1, fail=True)
    parallel = project("stage", port, jobs=6, fail=True)
    assert serial == parallel, (serial, parallel)
    assert parallel.index(b"item_25.rv") < parallel.index(b"item_33.rv") < parallel.index(b"item_7.rv")
    assert previous == snapshot(staged)
    assert index.read_bytes() == known
    failed = root / "incomplete"
    project("emit", port, "-o", failed, jobs=4, fail=True)
    assert not failed.exists()
    assert b"RUSTV_PROJECT_JOBS" in project("verify", port, jobs=0, fail=True)


def reuse_translations(port, staged, project):
    def stage():
        return project("stage", port, jobs=4, stderr=True)

    def overwrite(path, data):
        old = path.stat()
        assert old.st_size == len(data)
        path.write_bytes(data)
        os.utime(path, ns=(old.st_atime_ns, old.st_mtime_ns))

    # Only the native translations qualify. The 12 synchronous modules
    # still use the separate compiler on every refresh.
    index = staged.parent / ".rustv-native-v1"
    table = index.read_bytes()
    assert b"reused 36 native translations" in stage()
    assert index.read_bytes() == table
    original = port / "src/item_11.rv"
    target = staged / "src/item_11.rs"
    source, output = original.read_bytes(), target.read_bytes()
    edited = output.replace(b"item_11", b"other11")
    assert edited != output
    overwrite(original, source.replace(b"item_11", b"other11"))
    assert b"reused 35 native translations" in stage()
    assert target.read_bytes() == edited
    overwrite(target, output)
    assert b"reused 35 native translations" in stage()
    assert target.read_bytes() == edited
    target.unlink()
    assert b"reused 35 native translations" in stage()
    assert target.read_bytes() == edited
    overwrite(original, source)
    assert b"reused 35 native translations" in stage()
    assert target.read_bytes() == output
    assert index.read_bytes() == table
    # Simulate a different importer, a partial write, and a workspace
    # created by a version without the table.
    for bad in (bytes([table[0] ^ 1]) + table[1:], table[:-1], None):
        if bad is None:
            index.unlink()
        else:
            index.write_bytes(bad)
        assert b"reused" not in stage()
        assert index.read_bytes() == table and target.read_bytes() == output


def diagnostics(root, project):
    port = root / "source locations"
    (port / "src").mkdir(parents=True)
    (port / "Cargo.toml").write_text(
        '[package]\nname="locations"\nversion="0.1.0"\nedition="2021"\n'
    )
    (port / "RustV.toml").write_text("[workspace]\n")
    native = (
        'use rust native;\nmod rules;\nfn demo(text value, int count) -> int {\n'
        '    let label = "猫"; let invalid: bool = count;\n    count\n}\n'
    )
    source = port / "src/lib.rv"
    source.write_text(native)
    rules = port / "src/rules.rv"
    rules.write_text('// ordinary RustV\nfn plus(int n) -> int {\n'
                     '    let x = "🐡";\n    return n + false;\n}\n')
    # Without Cargo, the RustV checker must still reject a bad operand.
    for args in [("lower", rules), ("verify", port), ("emit", port, "-o", root / "bad")]:
        output = project(*args, fail=True)
        assert b"rules.rv:4:16: error[E0308]" in output, output
    assert not (root / "bad").exists()
    command = ("check", port, "--", "--offline", "--color=never")
    for options in [("--message-format=short",), ("--message-format", "short")]:
        output = project(*command, *options, fail=True).replace(b"\\", b"/")
        col = native.splitlines()[3].index("count") + 1
        assert f"src/lib.rv:4:{col}: error[E0308]".encode() in output, output
        # RvAdd requires equal operand types. Point at the offending operand.
        assert b"src/rules.rv:4:16: error[E0308]" in output, output
    raw = project(*command, "--message-format=short", fail=True, raw=True)
    assert b"rules.rs:" in raw and b"lib.rs:3:" in raw, raw
    human = project(*command, fail=True)
    assert b"rules.rs:" in human and b"lib.rs:3:" in human, human
    # Check a reordered parameter in a temporary workspace as well.
    (port / "RustV.toml").unlink()
    temp = None
    if os.name == "posix":
        temp = root / "temporary alias"
        (root / "scratch").mkdir()
        temp.symlink_to(root / "scratch", target_is_directory=True)
    output = project(*command, "--message-format=short", fail=True, temp=temp)
    assert b"lib.rv:4:" in output and b"rules.rv:4:16: error[E0308]" in output, output
    rules.write_text("fn plus(int n) -> int { return n + 1; }")
    source.write_text('use rust native;\nmod rules;\npub fn demo(text e, int i) -> int { 5 }')
    warnings = project(*command, "--message-format=short", stderr=True)
    assert b"lib.rv:3:18: warning: unused variable" in warnings, warnings
    assert b"lib.rv:3:25: warning: unused variable" in warnings, warnings
    source.write_text('use rust native;\nmod rules;\npub fn demo(text e, Missing i) -> int { 5 }')
    mapped = project(*command, "--message-format=short", fail=True)
    assert b"lib.rv:3:21: error[" in mapped and b"Missing" in mapped, mapped


def lockfile(root, project):
    app = root / ".portable app"
    (app / "src").mkdir(parents=True)
    manifest = app / "Cargo.toml"
    package = '[package]\nname="portable"\nversion="0.1.0"\nedition="2021"\n'
    manifest.write_text(package)
    # Cargo should only resolve dependencies. A compile would fail immediately.
    source = app / "src/lib.rv"
    source.write_text('use rust native;\ncompile_error!("unexpected compilation");\n')
    lock = app / "Cargo.lock"
    command = ("generate-lockfile", app, "--", "--offline")
    stale = app / ".rustv-Cargo.lock-123-0"
    stale.write_text("stale")
    project(*command)
    before = lock.read_bytes()
    assert b'name = "portable"' in before
    assert stale.read_text() == "stale"
    staged = Path(os.fsdecode(project("stage", app)).strip())
    assert not (staged / stale.name).exists()
    stamp = lock.stat().st_mtime_ns
    project(*command)
    assert lock.stat().st_mtime_ns == stamp
    project("generate-lockfile", app, "--", "--manifest-path", manifest, fail=True)
    assert lock.read_bytes() == before
    # A resolver failure must not replace the source lockfile.
    manifest.write_text(package + '[dependencies]\nmissing={path="../absent"}\n')
    project(*command, fail=True)
    assert lock.read_bytes() == before
    manifest.write_text(package.replace("0.1.0", "0.2.0"))
    source.write_text("use rust native;\npub fn count() -> int { 1 }\n")
    project("generate-lockfile", app)
    assert b'version = "0.2.0"' in lock.read_bytes()
    shutil.rmtree(app / ".rustv")
    project("check", app, "--", "--offline", "--locked")
    if os.name != "nt":
        original = root / "actual lockfile"
        lock.rename(original)
        lock.symlink_to(original)
        assert b"regular lockfile" in project(*command, fail=True)
        assert lock.is_symlink() and b'version = "0.2.0"' in original.read_bytes()


def lockfile_paths(root, project):
    app = root / ".path-app"
    sibling = root / "native-sibling"
    inner = app / "inner"
    for folder, name in [(app, "path_app"), (sibling, "native_sibling"), (inner, "inner")]:
        (folder / "src").mkdir(parents=True)
        (folder / "Cargo.toml").write_text(
            f'[package]\nname="{name}"\nversion="0.1.0"\nedition="2021"\n'
        )
    (sibling / "src/lib.rs").write_text("pub const VALUE: u64 = 20;")
    (inner / "src/lib.rs").write_text("pub const VALUE: u64 = 22;")
    manifest = app / "Cargo.toml"
    original = manifest.read_text() + (
        '[dependencies]\nnative_sibling={path="../native-sibling"}\n'
        'inner={path="../.path-app/inner"}\n'
    )
    manifest.write_text(original)
    (app / "src/main.rv").write_text(
        'use rust native;\nfn main() { println!("{}", native_sibling::VALUE + inner::VALUE); }\n'
    )
    project("generate-lockfile", app, "--", "--offline")
    for action in ("check", "build", "test"):
        project(action, app, "--", "--offline", "--locked")
    assert project("run", app, "--", "--offline", "--locked", "--quiet") == b"42\n"
    (app / "RustV.toml").write_text("[workspace]\n")
    assert project("run", app, "--", "--offline", "--locked", "--quiet") == b"42\n"
    assert manifest.read_text() == original


def lockfile_standalone(root, project):
    base = root / "standalone-config"
    app = base / "app"
    inner = app / "inner"
    dev = inner / "dev"
    patched = base / "patched"
    for folder, name, version in [
        (app, "standalone_app", "0.1.0"),
        (inner, "inner_local", "0.1.0"),
        (dev, "inner_dev", "0.1.0"),
        (patched, "patched_local", "1.0.0"),
    ]:
        (folder / "src").mkdir(parents=True)
        (folder / "Cargo.toml").write_text(
            f'[package]\nname="{name}"\nversion="{version}"\nedition="2021"\n'
        )
    (base / ".cargo").mkdir()
    (base / ".cargo/config.toml").write_text(
        '[patch.crates-io]\npatched_local={path="patched"}\n'
    )
    (app / "Cargo.toml").write_text(
        (app / "Cargo.toml").read_text()
        + '[dependencies]\ninner_local={path="inner"}\npatched_local="1.0.0"\n[workspace]\n'
    )
    (inner / "Cargo.toml").write_text(
        (inner / "Cargo.toml").read_text() + '[dev-dependencies]\ninner_dev={path="dev"}\n'
    )
    for folder in (inner, dev, patched):
        (folder / "src/lib.rs").write_text("pub fn value() -> u32 { 1 }\n")
    (app / "src/main.rv").write_text("use rust native;\nfn main() {}\n")
    project("generate-lockfile", app, "--", "--offline")
    lock = (app / "Cargo.lock").read_text()
    assert 'name = "inner_dev"' in lock
    assert 'name = "patched_local"' in lock
    for action in ("check", "build", "test", "run"):
        project(action, app, "--", "--offline", "--locked")
    if os.name == "posix":
        (root / "relative-temp").mkdir()
        for action in ("check", "build", "test", "run"):
            project(action, app, "--", "--offline", "--locked", temp="relative-temp", cwd=root)


def lockfile_standalone_membership(root, project):
    app = root / "standalone-membership"
    for folder, name, version in [
        (app, "membership_app", "0.1.0"),
        (app / "vendor/one", "duplicate", "1.0.0"),
        (app / "vendor/two", "duplicate", "2.0.0"),
        (app / "vendor/dev", "only_dev", "0.1.0"),
    ]:
        (folder / "src").mkdir(parents=True)
        (folder / "Cargo.toml").write_text(
            f'[package]\nname="{name}"\nversion="{version}"\nedition="2021"\n'
        )
        (folder / "src/lib.rs").write_text("pub fn value() -> u32 { 1 }\n")
    manifest = app / "Cargo.toml"
    manifest.write_text(
        manifest.read_text() + '[dependencies]\n'
        'one={package="duplicate",path="vendor/one"}\n'
        'two={package="duplicate",path="vendor/two"}\n'
    )
    with (app / "vendor/one/Cargo.toml").open("a") as source:
        source.write('[dev-dependencies]\nonly_dev={path="../dev"}\n')
    (app / "src/lib.rs").unlink()
    (app / "src/main.rs").write_text("fn main() {}\n")
    subprocess.run(["cargo", "generate-lockfile", "--offline"], cwd=app, check=True)
    original = (app / "Cargo.lock").read_text()
    assert 'name = "only_dev"' not in original
    (app / "src/main.rs").unlink()
    (app / "src/main.rv").write_text("use rust native;\nfn main() {}\n")
    for action in ("check", "build", "test", "run"):
        project(action, app, "--", "--offline", "--locked")
    project("generate-lockfile", app, "--", "--offline")
    assert (app / "Cargo.lock").read_text() == original
    project("check", app, "--", "--offline", "--locked")


def lockfile_non_utf8(root, project):
    app = root / os.fsdecode(b"non-utf8-\xff")
    try:
        app.mkdir()
    except OSError as err:
        if err.errno == errno.EILSEQ:
            return
        raise
    (app / "src").mkdir()
    (app / "Cargo.toml").write_text(
        '[package]\nname="non_utf8"\nversion="0.1.0"\nedition="2021"\n'
    )
    (app / "src/main.rv").write_text("use rust native;\nfn main() {}\n")
    project("generate-lockfile", app, "--", "--offline")
    assert b'name = "non_utf8"' in (app / "Cargo.lock").read_bytes()
    project("check", app, "--", "--offline", "--locked", "--target-dir", root / "utf8-target")
    sibling = root / "utf8-sibling"
    (sibling / "src").mkdir(parents=True)
    (sibling / "Cargo.toml").write_text(
        '[package]\nname="utf8_sibling"\nversion="0.1.0"\nedition="2021"\n'
    )
    (sibling / "src/lib.rs").write_text("pub fn value() -> u32 { 1 }\n")
    with (app / "Cargo.toml").open("a") as manifest:
        manifest.write('[dependencies]\nutf8_sibling={path="../utf8-sibling"}\n')
    project("generate-lockfile", app, "--", "--offline")
    assert b'name = "utf8_sibling"' in (app / "Cargo.lock").read_bytes()
    project("check", app, "--", "--offline", "--locked", "--target-dir", root / "utf8-target")


def workspace(root, project):
    app = root / "app with spaces"
    library = root / "score"
    for folder, name in [(app, "app"), (library, "score")]:
        (folder / "src").mkdir(parents=True)
        (folder / "Cargo.toml").write_text(
            f'[package]\nname="{name}"\nversion="0.1.0"\nedition="2021"\n'
        )
    (library / "src/lib.rv").write_text("fn points() -> int { return 17; }")
    source = app / "src/main.rv"
    source.write_text(
        'use rust native;\nfn main() { println!("{}", score::rustv::rv_points()); }\n'
    )
    manifest = app / "Cargo.toml"
    package = manifest.read_text()
    sibling = package + '[dependencies]\nscore={path="../score"}\n'
    manifest.write_text(sibling)
    settings = app / "RustV.toml"
    settings.write_text('[workspace]\nsiblings=["score"]\n')
    asset = app / "sprite.bin"
    asset.write_bytes(bytes(range(256)) * 257)
    first = Path(os.fsdecode(project("stage", app)).strip())
    # Stage a manifest with every supported style of path field. Only the
    # dependency values should change, including inside dotted and inline keys.
    probe = root / "path editing"
    (probe / "src").mkdir(parents=True)
    (probe / "src/main.rv").write_text("fn main() {}")
    probe_manifest = probe / "Cargo.toml"
    edits = (
        package
        + "[package.metadata.tools]\npath='src/../untouched'\n"
        + "[dependencies]\na={ path='src/../engine', version='*' } # α\n"
        + "[dev-dependencies.b]\npath = 'src/../engine'\n"
        + "[build-dependencies]\nc.path='src/../build'\n"
        + "[target.'cfg(unix)'.dependencies]\nd={path='src/../engine'}\n"
        + "[patch.crates-io]\ne={path='src/../engine'}\n"
        + "[replace]\n'f:1.0.0'.path='src/../engine'"
    ).replace("\n", "\r\n").encode()
    probe_manifest.write_bytes(edits)
    output = Path(os.fsdecode(project("stage", probe)).strip()) / "Cargo.toml"
    staged = edits.replace(b"'src/../engine'", b'"engine"').replace(b"'src/../build'", b'"build"')
    assert output.read_bytes() == staged + b'\r\n[workspace]\r\nexclude = ["build", "engine"]\r\n'
    assert probe_manifest.read_bytes() == edits
    # Ordinary RustV sources should not create a native translation index.
    assert not (output.parent.parent / ".rustv-native-v1").exists()
    existing = "\n[workspace.dependencies]\nx.path='src/../engine'\n"
    probe_manifest.write_bytes((package + existing).encode())
    project("stage", probe)
    assert output.read_bytes() == (package + existing.replace("'src/../engine'", '"engine"')).encode()
    probe_manifest.write_bytes(b"[workspace")
    assert b"Cargo.toml" in project("stage", probe, fail=True)
    assert output.read_bytes() == (package + existing.replace("'src/../engine'", '"engine"')).encode()
    assert first == app.resolve() / ".rustv/generated" / app.name
    assert (first.parent / "score/src/lib.rs").is_file()
    generated = first / "src/main.rs"
    old = generated.stat().st_mtime_ns
    assert (first / "sprite.bin").read_bytes() == asset.read_bytes()
    assert not (first / "sprite.bin").samefile(asset)
    assert project("run", app, "--", "--offline", "--quiet") == b"17\n"
    assert generated.stat().st_mtime_ns == old
    assert manifest.read_text() == sibling
    # A dependency resolution in the generated tree survives new stages.
    assert (first / "Cargo.lock").is_file()
    assert not (app / "Cargo.lock").exists()
    project("generate-lockfile", app, "--", "--offline")
    assert b'name = "score"' in (app / "Cargo.lock").read_bytes()
    assert (app / "Cargo.lock").read_bytes() == (first / "Cargo.lock").read_bytes()
    assert not (library / "Cargo.lock").exists()
    assert manifest.read_text() == sibling
    assert not (app / "src/main.rs").exists()
    (app / "Cargo.lock").unlink()
    project("check", app, "--", "--offline", "--locked")
    lock_contents = (first / "Cargo.lock").read_bytes()
    (app / "Cargo.lock").write_bytes(b"# supplied by the project\n" + lock_contents)
    project("stage", app)
    assert (first / "Cargo.lock").read_bytes() == (app / "Cargo.lock").read_bytes()
    (app / "Cargo.lock").unlink()
    # Only generated content is replaced. A bad dependency or translation
    # must keep the previous snapshot available, including its resources.
    score = library / "src/lib.rv"
    score.write_text("fn points() -> int { return 1 + ; }")
    assert b"lib.rv" in project("stage", app, fail=True)
    assert generated.stat().st_mtime_ns == old
    assert (first / "sprite.bin").exists()
    score.write_text("fn points() -> int { return 42; }")
    asset.rename(app / "renamed.bin")
    assert project("run", app, "--", "--offline", "--quiet") == b"42\n"
    assert not (first / "sprite.bin").exists()
    assert (first / "renamed.bin").exists()
    settings.write_text('[workspace.mounts]\nscoring="score"\n')
    manifest.write_text(package + '[dependencies]\nscore={path="scoring"}\n')
    project("check", app, "--", "--offline")
    assert (first / "scoring/src/lib.rs").exists()
    assert not (first.parent / "score").exists()
    assert not (app / "scoring").exists()
    # A local Rust package outside the staging directory stays in place.
    # Cargo should read relative configuration from the real project.
    dependency = root / "native geometry"
    (dependency / "src").mkdir(parents=True)
    (dependency / "Cargo.toml").write_text(package.replace('name="app"', 'name="geometry"'))
    (dependency / "src/lib.rs").write_text("pub const VALUE: u64 = 8;")
    (app / ".cargo").mkdir()
    (app / ".cargo/config.toml").write_text(
        '[env]\nLOCAL_ASSET={value="renamed.bin", relative=true}\n'
    )
    contents = source.read_text()
    source.write_text('use rust native;\nfn main() { println!("{}", geometry::VALUE '
                      '+ score::rustv::rv_points()); }\n'
                      '#[test] fn config() { assert_eq!(env!("LOCAL_ASSET"), '
                      + json.dumps(str(app.resolve() / "renamed.bin")) + '); }\n')
    mixed = manifest.read_text() + 'geometry={path="../native geometry"}\n'
    manifest.write_text(mixed)
    project("test", app, "--", "--offline", "--quiet")
    assert project("run", app, "--", "--offline", "--quiet") == b"50\n"
    assert manifest.read_text() == mixed
    assert not (first.parent / dependency.name).exists()
    source.write_text(contents)
    manifest.write_text(package + '[dependencies]\nscore={path="scoring"}\n')
    for invalid, problem in (
        ('[workspace]\nsiblings = { value = "score" }', "siblings must be an array"),
        ('[workspace]\nsiblings = [1]', "expected a project name"),
        ('[workspace]\nmounts = ["score"]', "mounts must be a table"),
        ('[workspace]\nmounts = { slot = false }', "expected a project name"),
        ('[workspace]\nsiblings = ["a:b"]', "single project directory"),
        ('[workspace]\nsiblings = ["bad."]', "single project directory"),
        ('[workspace]\nsiblings = ["bad "]', "single project directory"),
        ('[workspace]\nsiblings = ["bad\\tname"]', "single project directory"),
    ):
        settings.write_text(invalid)
        issue = project("stage", app, fail=True)
        assert (first / "scoring/src/lib.rs").exists()
        assert problem.encode() in issue, issue
    for invalid in ['[workspace]\nsiblings=["../outside"]', '[workspace]\nsiblings=[".rustv"]',
                    '[workspace]\nsiblings=["score","score"]', '[workspace.mounts]\n".."="score"',
                    '[workspace]\nsiblings=["missing"]', '[workspace]\nrun="anything"',
                    '[workspace.mounts]\nsrc="score"']:
        settings.write_text(invalid)
        project("stage", app, fail=True)
        assert (first / "scoring/src/lib.rs").exists()
    settings.write_text('[workspace.mounts]\nscoring="score"\n')
    if os.name == "posix":
        link = first / "outside"
        link.symlink_to(library, target_is_directory=True)
        assert b"non-regular" in project("stage", app, fail=True)
        link.unlink()
        assert score.read_text() == "fn points() -> int { return 42; }"
    unmanaged = root / "unmanaged"
    shutil.copytree(app, unmanaged, ignore=shutil.ignore_patterns(".rustv"))
    folder = unmanaged / ".rustv/generated"
    folder.mkdir(parents=True)
    (folder / "keep.txt").write_text("untouched")
    assert b"unmanaged" in project("stage", unmanaged, fail=True)
    assert (folder / "keep.txt").read_text() == "untouched"


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
