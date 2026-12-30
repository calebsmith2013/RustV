# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the read-only export checks with real local references and worktrees."""
from pathlib import Path
import os
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def check(driver, work):
    binary = work / ("check.exe" if os.name == "nt" else "check")
    subprocess.run([driver, "build", "--sdk-only", ROOT / "tests/programs/storage/git_export.rv",
                    "-o", binary], check=True, cwd=ROOT, timeout=180)
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(HOME=str(work), GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull,
               GIT_ALLOW_PROTOCOL="file", GIT_AUTHOR_NAME="Fixture", GIT_COMMITTER_NAME="Fixture",
               GIT_AUTHOR_EMAIL="test@example.test", GIT_COMMITTER_EMAIL="test@example.test")
    repo = work / "checkout"

    def git(*args):
        return subprocess.check_output(["git", *args], cwd=repo, env=env, text=True, timeout=30).strip()

    def expect(message, selected="source", alternate=""):
        line = subprocess.check_output([binary, selected, alternate], env=env, text=True, cwd=repo,
                                       timeout=30).strip()
        assert message in line, (line, message)

    repo.mkdir()
    git("init", "-q", "-b", "main")
    git("remote", "add", "origin", "source")
    (repo / ".gitignore").write_text("ignored\n", encoding="utf-8")
    git("add", ".gitignore")
    git("commit", "-qm", "seed")
    base = git("rev-parse", "HEAD")
    expect("not reachable")
    git("update-ref", "refs/remotes/origin/main", base)
    expect("eligible")
    expect("eligible", "alternate", "source")
    # A rewrite or a later URL can change which checkout is eligible.
    # Verify both selected spellings without removing anything.
    config = repo / ".git/config"
    ordinary = config.read_bytes()
    git("config", "url.redirect:.insteadOf", "source")
    expect("origin differs")
    expect("eligible", "redirect:")
    config.write_bytes(ordinary)
    git("config", "--add", "remote.origin.url", "replacement")
    expect("origin differs")
    expect("eligible", "replacement")
    config.write_bytes(ordinary)
    expect("eligible")
    # An ordinary status can suppress edits on either kind of index
    # entry. Check content before admitting a checkout for deletion.
    tracked = repo / ".gitignore"
    original = tracked.read_bytes()
    for flag in ("assume-unchanged", "skip-worktree"):
        git("update-index", "--" + flag, tracked.name)
        index = (repo / ".git/index").read_bytes()
        expect("eligible")
        for data in (b"changed\n", b"local-only changes\n"):
            tracked.write_bytes(data)
            expect("modified, untracked, or ignored")
        tracked.unlink()
        expect("modified, untracked, or ignored")
        tracked.write_bytes(original)
        expect("eligible")
        # A malformed attributes file interrupts the direct comparison.
        # Ordinary status cannot certify a masked checkout in its place.
        attrs = repo / ".git/info/attributes"
        attrs.parent.mkdir(exist_ok=True)
        attrs.write_bytes(b"* binary\0\n")
        expect("checkout comparison is incomplete")
        attrs.unlink()
        assert (repo / ".git/index").read_bytes() == index
        git("update-index", "--no-" + flag, tracked.name)
        # A new staged path can also have its status suppressed.
        saved = repo / "local"
        saved.write_text("only in the index and checkout")
        git("add", saved.name)
        git("update-index", "--" + flag, saved.name)
        index = (repo / ".git/index").read_bytes()
        expect("modified, untracked, or ignored")
        assert (repo / ".git/index").read_bytes() == index
        git("update-index", "--no-" + flag, saved.name)
        git("rm", "--cached", "-q", saved.name)
        saved.unlink()
    attrs.write_bytes(b"* binary\0\n")
    expect("checkout comparison is incomplete")
    attrs.unlink()
    expect("eligible")
    operation = repo / ".git/rebase-apply"
    operation.mkdir()
    expect("operation is in progress")
    operation.rmdir()
    expect("eligible", "other", "source")
    expect("origin differs", "other")
    for name in ("untracked", "ignored"):
        file = repo / name
        file.touch()
        expect("modified, untracked, or ignored")
        file.unlink()
    if hasattr(os, "mkfifo"):
        folder = repo / "pipes"
        folder.mkdir()
        os.mkfifo(folder / "queue")
        expect("modified, untracked, or ignored")
        (folder / "queue").unlink()
        folder.rmdir()
    # The parent stores a commit ID. It cannot establish that files
    # or private history inside a populated module were exported.
    child = repo / "module"
    git("update-index", "--add", "--cacheinfo", f"160000,{base},module")
    git("commit", "-qm", "module")
    git("update-ref", "refs/remotes/origin/main", "HEAD")
    child.mkdir(exist_ok=True)
    expect("eligible")
    (child / "private").write_text("unpublished")
    expect("modified, untracked, or ignored")
    (child / "private").unlink()
    git("init", "-q", "-b", "child", str(child))
    expect("modified, untracked, or ignored")
    shutil.rmtree(child)
    expect("modified, untracked, or ignored")
    git("reset", "-q", "--hard", base)
    git("update-ref", "refs/remotes/origin/main", base)
    expect("eligible")
    # An empty untracked directory is harmless. An ignored directory,
    # even if empty, and a nested Git repository must be retained.
    empty = repo / "empty"
    empty.mkdir()
    expect("eligible")
    empty.rmdir()
    ignored = repo / "ignored"
    ignored.mkdir()
    expect("modified, untracked, or ignored")
    ignored.rmdir()
    nested = repo / "nested"
    git("init", "-q", "-b", "nested", str(nested))
    expect("modified, untracked, or ignored")
    shutil.rmtree(nested)
    tracked = repo / ".gitignore"
    tracked.write_text("edited\n", encoding="utf-8")
    expect("modified, untracked, or ignored")
    git("stash", "push", "-q")
    expect("stashed work")
    git("stash", "clear")
    git("switch", "-q", "--detach")
    expect("detached HEAD")
    git("switch", "-q", "main")
    other = work / "linked"
    git("worktree", "add", "-q", "-b", "other", str(other))
    expect("linked worktrees")
    # Losing the directory does not release its registration for cleanup.
    moved = work / "moved"
    other.rename(moved)
    expect("linked worktrees")
    moved.rename(other)
    git("worktree", "remove", str(other))
    git("update-ref", "refs/notes/extra", base)
    expect("additional local Git references")
    git("update-ref", "-d", "refs/notes/extra")
    git("tag", "blob", git("rev-parse", "HEAD:.gitignore"))
    expect("cannot be verified as a commit")
    git("tag", "-d", "blob")
    git("switch", "-q", "other")
    git("commit", "--allow-empty", "-qm", "unpublished")
    git("switch", "-q", "main")
    expect("not reachable")
    git("tag", "-a", "annotated", "-m", "keep", "other")
    tip = git("rev-parse", "other")
    git("branch", "-D", "other")
    expect("not reachable")
    # A packed tag still records the unpublished commit even when
    # its tag object is unavailable. Restore it for the later GC pass.
    git("pack-refs", "--all")
    tag = git("rev-parse", "refs/tags/annotated")
    obj = repo / ".git/objects" / tag[:2] / tag[2:]
    saved = obj.read_bytes()
    obj.unlink()
    try:
        expect("not reachable")
    finally:
        obj.write_bytes(saved)
    git("update-ref", "refs/remotes/peer/side", tip)
    expect("eligible")
    # A stale packed row must not conceal a damaged loose ref. Reference
    # locks do not count as independent tips. Preserve native names.
    loose = repo / ".git/refs/heads/observed"
    loose.parent.mkdir(parents=True, exist_ok=True)
    lock = loose.with_suffix(".lock")
    lock.write_bytes(b"in progress\n")
    expect("eligible")
    lock.unlink()
    malformed = loose.with_name("bad..name")
    malformed.write_text(base + "\n")
    expect("invalid loose reference name")
    malformed.unlink()
    loose.write_bytes(b"invalid\n")
    expect("corrupted loose reference")
    loose.unlink()
    if os.name != "nt":
        loose.symlink_to("main")
        expect("unsupported reference file")
        loose.unlink()
        raw_path = os.fsencode(loose) + b"\xff"
        with open(raw_path, "wb") as raw:
            raw.write((base + "\n").encode())
        expect("eligible")
        git("pack-refs", "--all")
        expect("eligible")
        git("update-ref", "-d", os.fsdecode(b"refs/heads/observed\xff"))
    # Neither remote main nor a tag covers another local branch by itself.
    # Preserve a branch until its tip is published, even when the other
    # local tips are ancestors of remote-tracking references.
    git("switch", "-q", "-c", "topic", tip)
    git("commit", "--allow-empty", "-qm", "topic")
    topic = git("rev-parse", "HEAD")
    git("commit", "--allow-empty", "-qm", "later")
    later = git("rev-parse", "HEAD")
    git("switch", "-q", "main")
    git("branch", "-f", "topic", topic)
    expect("not reachable")
    git("update-ref", "refs/remotes/second/later", later)
    expect("eligible")
    git("update-ref", "-d", "refs/remotes/peer/side")
    expect("eligible")
    git("update-ref", "-d", "refs/remotes/second/later")
    expect("not reachable")
    git("update-ref", "refs/remotes/peer/side", later)
    git("gc", "--quiet")
    expect("eligible")
    assert git("rev-parse", "HEAD") == base and not git("status", "--porcelain")
    print(driver.name, "checked ignored files, private refs, annotated tags, stashes and reachability")


if __name__ == "__main__":
    for name in sys.argv[1:] or ["build/rustv2"]:
        with tempfile.TemporaryDirectory(prefix="Git export ", dir=ROOT / "build") as folder:
            check(Path(name).resolve(), Path(folder))
