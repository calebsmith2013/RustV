# SPDX-License-Identifier: GPL-3.0-only
"""Move a locked local workspace. Check edits, embedded files and failures."""
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
driver = Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "build/rustv1").resolve()

with tempfile.TemporaryDirectory(prefix="RustV lock ") as tmp:
    work = Path(tmp)
    tree = work / "one"
    project = tree / "project"
    dep = tree / "blue sky"
    dep.mkdir(parents=True)
    project.mkdir()

    def run(*args, error=None, cwd=None):
        result = subprocess.run([driver, *args], cwd=cwd or project, timeout=120,
                                capture_output=True, encoding="utf-8")
        if error is None:
            assert result.returncode == 0, (args, result)
        else:
            assert result.returncode and error in result.stderr, (args, result)
        return result.stdout.strip()

    manifest = project / "RustV.toml"
    main = project / "main.rv"
    lib = dep / "lib.rv"
    leaf = tree / "leaf.rv"
    pic = dep / "colors.txt"
    lock = project / "RustV.lock"
    manifest.write_text('[package]\nname = "sky"\n[dependencies]\ncolors = "../blue sky"\n')
    main.write_text('fn main() { print(color()); }\n')
    (project / "main_test.rv").write_text('use std test; fn test_color() { test.equal(color(), "azure!"); }\n')
    lib.write_text('fn color() -> text { return embed_text("colors.txt") + ending(); }\n')
    leaf.write_text('fn ending() -> text { return "!"; }\n')
    (dep / "RustV.toml").write_text('[dependencies]\nending = {path = "../leaf.rv"}\n')
    pic.write_bytes(b"azure")
    run("build", "--locked", error="missing")
    run("lock", "--check", error="missing")
    run("lock", "--check", "--check", error="usage: rustv lock")
    run("lock", "--locked", error="usage: rustv lock")
    run("lock", "--check", "--locked", "--workspace", error="use lock --check")
    assert not lock.exists()
    run("lock")
    data = lock.read_bytes()
    assert run("lock", manifest, "--check").startswith("Verified ")
    assert run("lock", "--check", project).startswith("Verified ")
    assert lock.read_bytes() == data
    assert bytes(str(work), "utf-8") not in data and b"../blue sky/lib.rv" in data
    assert hashlib.sha256(b"azure").hexdigest().encode() in data and b"main.rv" not in data
    assert b"../leaf.rv" in data and b"../blue sky/RustV.toml" in data
    # Verify the wire format independently of both readers. The inner
    # dependency has an unambiguous short name and the directory has a space.
    expected = ["# RustV dependency lock v1", "dependency colors  ../blue sky",
                "dependency ending  ../leaf.rv"]
    for file in (dep / "RustV.toml", pic, lib, leaf):
        digest = hashlib.sha256(file.read_bytes()).hexdigest()
        expected.append(f"sha256 {digest}  ../{file.relative_to(tree).as_posix()}")
    assert data == ("\n".join(expected) + "\n").encode(), data
    lock.write_bytes(data.replace(b"\n", b"\r\n"))
    run("lock", "--check")
    lock.write_bytes(data.rstrip(b"\n"))
    run("lock", "--check", error="file order")
    lock.write_bytes(data)
    mtime = lock.stat().st_mtime_ns
    run("lock", manifest)
    assert lock.read_bytes() == data and lock.stat().st_mtime_ns == mtime
    main.write_text(main.read_text() + "// edit in root package\n")
    (dep / "other_test.rv").write_text("// dependency tests are not part of a build\n")
    run("lock", "--check")
    run("check", "--locked")
    run("check", "--fast", "--locked")
    assert run("run", "--locked") == "azure!"
    assert "1 passed" in run("test", "--locked")
    run("build", "--locked", "-o", lock, error="aliases")
    run("run", "--locked", main, error="requires a project")
    listing = run("sources", project)
    assert run("sources", "--locked", project) == listing
    assert run("sources", manifest, "--locked") == listing
    run("sources", "--locked", main, main, "--locked", error="duplicate --locked")
    run("sources", "--locked", main, main, error="requires a project")
    run("build", "--locked", project, "-o", lock, error="aliases")
    # Runtime arguments never become build flags.
    assert run("run", "--", "--locked") == "azure!"
    moved = work / "another folder"
    shutil.copytree(tree, moved)
    run("lock", "--check", cwd=moved / "project")
    for path in (pic, lib, leaf, dep / "RustV.toml"):
        before = path.read_bytes()
        change = b"# edited" if path.suffix == ".toml" else b"// edited"
        path.write_bytes(before + change)
        run("lock", "--check", error=path.name)
        run("check", "--locked", error=path.name)
        run("check", "--fast", "--locked", error=path.name)
        run("test", "--locked", error=path.name)
        run("package", "--compiled", "--locked", error=path.name)
        assert lock.read_bytes() == data
        path.write_bytes(before)
    extra = dep / "new.rv"
    extra.write_text("fn x() {}")
    run("run", "--locked", error="new.rv")
    run("lock")
    assert lock.read_bytes() != data
    run("lock", "--check")
    extra.unlink()
    run("lock")
    assert lock.read_bytes() == data
    if os.name != "nt":
        # Two literals can point to one file. Keep both spellings and pin
        # each only once, including a repeated embed with a different type.
        alias = dep / "also.txt"
        alias.symlink_to(pic.name)
        saved = lib.read_bytes()
        lib.write_bytes(saved + b'fn bytes_too() -> bytes { return embed_bytes("colors.txt"); }\n'
                               b'fn alias_text() -> text { return embed_text("also.txt"); }\n'
                               b'// embed_text("ignored.txt")\n')
        run("lock")
        rows = lock.read_text()
        for name in ("also.txt", "colors.txt"):
            assert rows.count(f"  ../blue sky/{name}\n") == 1, rows
        alias.unlink()
        alias.symlink_to(lib.name)
        run("lock", "--check", error="also.txt")
        alias.unlink()
        alias.symlink_to("../leaf.rv")
        run("lock", error="invalid dependency asset")
        assert lock.read_text() == rows
        alias.unlink()
        lib.write_bytes(saved)
        run("lock")
        assert lock.read_bytes() == data
    lock.write_text("owner file\n")
    run("lock", error="unrecognized")
    assert lock.read_text() == "owner file\n"
    if os.name != "nt":
        lock.unlink()
        lock.symlink_to(leaf)
        run("lock", error="regular lockfile")
        assert lock.is_symlink()
    print("Locked dependencies, nested assets, relocation, local edits and alias checks passed")
