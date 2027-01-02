"""Build and move programs containing binary assets and UTF-8 text."""
import os
import json
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
driver = Path(sys.argv[1]).resolve() if len(sys.argv) > 1 else ROOT / "build/rustv1"
sdk = driver.parent
bundled = (sdk / "backend").is_dir()

with tempfile.TemporaryDirectory(prefix="rustv files ") as tmp:
    root = Path(tmp)
    scratch = root / "tmp"
    scratch.mkdir()
    env = {"HOME": tmp, "PATH": "", "CARGO_HOME": tmp, "CARGO_NET_OFFLINE": "true",
           "TMPDIR": str(scratch), "SDL_VIDEO_DRIVER": "unavailable", "SDL_AUDIO_DRIVER": "unavailable"}
    if not bundled:
        env.update({**os.environ, **env, "PATH": os.environ["PATH"], "HOME": os.environ["HOME"]})

    def call(*args, error=None):
        proc = subprocess.run([driver, *args], cwd=root, capture_output=True, timeout=60, env=env)
        assert proc.returncode == (1 if error else 0), (args, proc)
        if error:
            assert error in proc.stderr.decode(), (error, proc)
        assert not list(scratch.glob(".rustv-*")) and not list(root.glob(".rustv-*"))
        return proc.stdout

    virtual = root / "absent parent" / "virtual.rv"
    snapshot = json.dumps([[str(virtual), "fn note() {} // embed_text is only a comment\n"]])
    checked = subprocess.run([driver, "lsp", "--check-snapshot"], input=snapshot, text=True,
                             cwd=root, capture_output=True, timeout=12, env=env)
    assert checked.returncode == 0, checked

    project = root / "My instruments"
    folder = project / "notes"
    (folder / "art").mkdir(parents=True)
    main = project / "main.rv"
    extra = folder / "extra.rv"
    title = project / "title.txt"
    picture = folder / "art" / "1 snow 雪.bin"
    title.write_text("Nuit de lune ☽")
    picture.write_bytes(bytes.fromhex("00feab7f0a0102"))
    (folder / "title.txt").write_text("♩")
    (folder / "empty").write_bytes(b"")
    main.write_text('''
fn main() -> result<unit> {
    print(embed_text("title.txt"));
    if embed_bytes("title.txt") == b"" || art() != hex"00feab7f0a0102" {
        return err("bytes");
    }
    print(note());
    return ok(());
}
''')
    extra.write_text('''
fn art() -> bytes { return embed_bytes("art/1 snow 雪.bin"); }
fn note() -> text {
    if embed_bytes("empty") != b"" || embed_text("empty") != "" { return "wrong"; }
    return embed_text("title.txt");
}
''')
    exe = root / "app"
    expected = "Nuit de lune ☽\n♩\n".encode()
    call("build", main, extra, "-o", exe)
    assert expected == subprocess.check_output([exe], cwd=root, env=env)
    original = exe.stat()
    call("build", extra, main, "-o", exe)
    if bundled and "user.rustv.build.v1" in os.listxattr(exe):
        assert (original.st_ino, original.st_ctime_ns) == (exe.stat().st_ino, exe.stat().st_ctime_ns)
    before = title.stat()
    title.write_text("Jour de lune ☽")
    os.utime(title, ns=(before.st_atime_ns, before.st_mtime_ns))
    call("build", main, extra, "-o", exe)
    expected = expected.replace(b"Nuit", b"Jour")
    assert expected == subprocess.check_output([exe], cwd=root, env=env)
    assert call("run", extra, main) == expected
    bad = project / "bad.rv"
    escaped = project / "other"
    escaped.symlink_to(root)
    linked = project / "linked-title.txt"
    linked.symlink_to(title)
    (root / "outside").write_bytes(b"private test data")
    if hasattr(os, "mkfifo"):
        os.mkfifo(project / "pipe")
    huge = project / "huge"
    with huge.open("wb") as f:
        f.truncate(32 * 1024 * 1024)
    bad_text = project / "invalid.txt"
    bad_text.write_bytes(b"\xff")
    for value, error in [
        ('embed_text("")', "relative asset path"),
        ('embed_bytes("a//b")', "relative asset path"),
        ('embed_bytes("./title.txt")', "relative asset path"),
        ('embed_text("C:/outside")', "relative asset path"),
        ('embed_text("/outside")', "relative asset path"),
        ('embed_bytes("../outside")', "relative asset path"),
        ('embed_text("other/outside")', "regular files and directories"),
        ('embed_text("linked-title.txt")', "regular files and directories"),
        ('embed_text("invalid.txt")', "UTF-8"),
        ('embed_text("notes")', "regular file"),
        ('embed_text("missing")', "cannot embed"),
        ('embed_bytes(variable)', "literal asset path"),
        ('embed_text("title.txt"); let b = embed_bytes("huge")', "32 MiB"),
        *([('embed_text("pipe")', "regular file")] if hasattr(os, "mkfifo") else []),
    ]:
        bad.write_text('fn main() {\n    let data = ' + value + ';\n}')
        proc = subprocess.run([driver, "build", bad, "-o", exe], cwd=root, capture_output=True,
                              timeout=12, env=env)
        assert proc.returncode == 1 and b"bad.rv:2:" in proc.stderr and error in proc.stderr.decode(), (value, proc)
        assert b"private test data" not in proc.stderr and not list(scratch.iterdir())
    bad.write_text('export fn nope() -> int { let data = embed_bytes("title.txt"); return 0; }')
    call("emit-header", bad, "-o", root / "include.h", error="embedded files require")
    alias = root / "alias.png"
    os.link(picture, alias)
    for target in [alias, picture, title]:
        call("build", main, extra, "-o", target, error="aliases source asset")
    if (sdk / "lantern-engine").is_dir():
        call("preview", main, extra, "-o", alias, error="aliases source asset")
    if (sdk / "lantern-web").is_dir():
        out = root / "alias.html"
        os.link(picture, out)
        call("web", extra, main, "-o", out, error="aliases source asset")
    assert picture.read_bytes() == bytes.fromhex("00feab7f0a0102")

    sync = root / "embedded.rs"
    call("emit-sync", main, extra, "-o", sync)
    standalone = sync.read_bytes()
    assert b'include_bytes!' not in standalone and bytes(project) not in standalone
    call("emit-sync", extra, main, "-o", sync)
    assert standalone == sync.read_bytes()
    module = root / "extra.rs"
    call("emit-module", extra, "-o", module)
    assert bytes(project) not in module.read_bytes() and b"include_bytes!" not in module.read_bytes()
    picture.unlink()
    call("build", main, extra, "-o", exe, error="cannot embed")
    project.rename(root / "moved")
    assert subprocess.check_output([exe], cwd=scratch, env=env) == expected
    if not bundled:
        with sync.open("ab") as f:
            f.write(b"\nfn main() { rustv::rv_main().unwrap(); }\n")
        subprocess.run(["rustc", "--edition=2021", sync, "-o", root / "sync"], cwd=root, check=True)
        assert subprocess.check_output([root / "sync"], cwd=scratch, env=env) == expected
    print("Embedded files passed relocation, asset changes, aliases, diagnostics and emitted modules" +
          (" with an empty PATH" if bundled else ""))
