"""Verify bundled Linux build reuse, invalidation and concurrent publication."""
from concurrent.futures import ThreadPoolExecutor
import errno
import os
from pathlib import Path
import subprocess
import sys
import tempfile

sdk = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(prefix="rustv-reuse-") as temp:
    work = Path(temp)
    box = ["bwrap", "--die-with-parent", "--unshare-all", "--clearenv", "--ro-bind", sdk, "/sdk",
           "--bind", work, "/work", "--dev", "/dev", "--proc", "/proc", "--tmpfs", "/tmp",
           "--setenv", "PATH", "", "--setenv", "HOME", "/work", "--chdir", "/work"]
    driver = ["/sdk/rustv1", "build"]
    out = work / "app"
    main = work / "main.rv"
    helper = work / "helper.rv"
    main.write_text('fn main() { print(marker()); }\n')
    a = 'fn marker() -> text {return "one";}\n'
    b = a.replace("one", "two")
    helper.write_text(a)
    sources = ["main.rv", "helper.rv"]

    def build(files=sources, switches=(), check=True, compiler=driver):
        return subprocess.run([*box, *switches, *compiler, *files, "-o", "app"],
                              capture_output=True, check=check, timeout=60)

    def marker():
        return subprocess.check_output([*box, "/work/app"], text=True).strip()

    def identity():
        st = out.stat()
        return st.st_ino, st.st_ctime_ns, st.st_mode

    build()
    assert marker() == "one"
    original = out.read_bytes()
    # Some filesystems cannot store user extended attributes. The ordinary
    # compile path must still be usable on those installations.
    try:
        os.setxattr(helper, "user.rustv.test", b"x")
    except OSError as err:
        if err.errno not in (errno.ENOTSUP, errno.EPERM):
            raise
        helper.write_text(b)
        build()
        assert marker() == "two"
        sys.exit(0)
    assert len(os.getxattr(out, "user.rustv.build.v1")) == 64
    initial = identity()
    build(reversed(sources))
    assert identity() == initial, "unchanged sources relinked"

    # Missing, truncated and oversized attributes require a rebuild.
    # Subsequent builds can reuse the recovered 64-byte receipt.
    for value in (None, b"x" * 63, b"x" * 65):
        if value is None:
            os.removexattr(out, "user.rustv.build.v1")
        else:
            os.setxattr(out, "user.rustv.build.v1", value)
        damaged = identity()
        build()
        initial = identity()
        assert initial != damaged and out.read_bytes() == original
        assert len(os.getxattr(out, "user.rustv.build.v1")) == 64
        build()
        assert identity() == initial

    build(compiler=[*driver, "-O"])
    optimized = identity()
    assert optimized != initial and marker() == "one"
    build(compiler=[*driver, "--optimize"])
    assert identity() == optimized, "equivalent optimization flags relinked"
    build()
    initial = identity()
    assert initial != optimized and out.read_bytes() == original

    # Use an existing mount point to exercise two driver names in one SDK.
    alias = ["--ro-bind", sdk / "rustv1", "/sdk/VERSION"]
    build(switches=alias, compiler=["/sdk/VERSION", "build"])
    alias_build = identity()
    assert alias_build != initial and out.read_bytes() == original
    build(switches=alias, compiler=["/sdk/VERSION", "build"])
    assert identity() == alias_build

    old = helper.stat()
    helper.write_text(b)
    os.utime(helper, ns=(old.st_atime_ns, old.st_mtime_ns))
    build()
    assert marker() == "two" and out.read_bytes() != original
    second = out.read_bytes()
    replacement = work / "replacement"
    replacement.write_bytes(second + b"changed executable")
    replacement.chmod(out.stat().st_mode)
    os.setxattr(replacement, "user.rustv.build.v1", os.getxattr(out, "user.rustv.build.v1"))
    os.replace(replacement, out)
    build()
    assert out.read_bytes() == second
    out.chmod(0o600)
    build()
    assert marker() == "two" and out.stat().st_mode & 0o111
    current = identity()

    # A replaced SDK linker must be invoked. Keep the previous executable when
    # a recompile fails, including when the previous output carried a receipt.
    partial = work / "partial-linker"
    (work / "partial.rv").write_text("""
use std fs;
fn main() -> int {
    let a=args(); let mut i=0;
    while i+1<list_len(a) {
        if fs.display(a[i])=="-o" {
            write_bytes(fs.display(a[i+1]),b"partial");
            write_bytes("saw-partial",b"yes"); return 1;
        }
        i=i+1;
    }
    return 1;
}
""")
    subprocess.run([*box, *driver, "partial.rv", "-o", "partial-linker"], check=True)
    result = build(switches=["--setenv", "RUSTV_INCREMENTAL_DIR", "/work/incremental",
                             "--ro-bind", partial, "/sdk/backend/rustv-linker"], check=False)
    assert result.returncode and (work / "saw-partial").read_bytes() == b"yes"
    assert identity() == current and marker() == "two", "partial incremental output replaced the last successful build"
    broken = work / "broken-linker"
    broken.write_bytes(b"invalid linker")
    broken.chmod(0o755)
    result = build(switches=["--ro-bind", broken, "/sdk/backend/rustv-linker"], check=False)
    assert result.returncode and identity() == current and marker() == "two"
    helper.write_text("fn broken(\n")
    assert build(check=False).returncode and identity() == current
    helper.write_text(b)
    build(switches=["--setenv", "RUSTV_FORCE_REBUILD", "1"])
    assert identity() != current and out.read_bytes() == second

    # Linker instrumentation must run even if the program is unchanged.
    archive = work / "link.tar"
    instrumented = ["--setenv", "LLD_REPRODUCE", "/work/link.tar"]
    for _ in range(2):
        build(switches=instrumented)
        assert archive.stat().st_size > 0
        archive.unlink()

    alternate = work / "alternate.rv"
    alternate.write_text(a)
    with ThreadPoolExecutor(max_workers=2) as pool:
        builds = [pool.submit(build, ["main.rv", source]) for source in ["helper.rv", "alternate.rv"]]
        for job in builds:
            job.result()
    last = marker()
    assert last in ("one", "two")
    winner = ["main.rv", "alternate.rv" if last == "one" else "helper.rv"]
    current = identity()
    build(winner)
    assert identity() == current and marker() == last
    assert not list(work.glob(".rustv-build-*"))

    # A regular-file link may contribute to the receipt. Changing its
    # target invalidates the build. A directory link disables reuse.
    native = work / "native"
    native.mkdir()
    library = native / os.fsdecode(b"extra-\xff")
    library.write_bytes(b"extra")
    (native / "link").symlink_to(library.name)
    mounted = ["--ro-bind", native, "/sdk/packages"]
    build(switches=mounted)
    start = identity()
    build(switches=mounted)
    assert identity() == start
    library.write_bytes(b"edited")
    build(switches=mounted)
    assert identity() != start
    (native / "loop").symlink_to(".")
    for _ in range(2):
        start = identity()
        build(switches=mounted)
        assert identity() != start and marker() == "two"

    # The backend requires UTF-8 arguments. The final name, containing
    # directory and receipt key must still preserve the requested bytes.
    folder = work / os.fsdecode(b"apps-\xfe")
    folder.mkdir()
    opaque = os.fsdecode(b"tool-\xff")
    for target in (work / opaque, folder / "app", folder / opaque):
        command = [*box, *driver, *sources, "-o", target.relative_to(work)]
        subprocess.run(command, check=True)
        saved = target.stat()
        assert subprocess.check_output([*box, "./" + str(target.relative_to(work))]).strip() == b"two"
        assert len(os.getxattr(target, "user.rustv.build.v1")) == 64
        subprocess.run(command, check=True)
        assert target.stat().st_ino == saved.st_ino and target.stat().st_ctime_ns == saved.st_ctime_ns
        target.unlink()
    duplicate = work / opaque
    duplicate.hardlink_to(out)
    original = out.read_bytes()
    failure = subprocess.run([*box, *driver, *sources, "-o", opaque], capture_output=True)
    assert failure.returncode and b"cannot stage" in failure.stderr and b"panicked" not in failure.stderr
    assert duplicate.samefile(out) and out.read_bytes() == original
    duplicate.unlink()
    assert not list(work.glob(".rustv-*")) and not list(folder.iterdir())
