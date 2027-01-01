# SPDX-License-Identifier: GPL-3.0-only
"""Exercise fast-forward plans against local branches and changing references."""
from concurrent.futures import ThreadPoolExecutor
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import base64
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
from threading import Thread

ROOT = Path(__file__).resolve().parents[2]


def exercise(app, work):
    upstream = work / "source"
    clone = work / "clone"
    env = dict(os.environ, HOME=str(work), XDG_CONFIG_HOME=str(work / "xdg"), GIT_CONFIG_NOSYSTEM="1",
               GIT_CONFIG_GLOBAL=os.devnull, GIT_ALLOW_PROTOCOL="file",
               GIT_AUTHOR_NAME="Fixture", GIT_COMMITTER_NAME="Fixture",
               GIT_AUTHOR_EMAIL="fixture@example.test", GIT_COMMITTER_EMAIL="fixture@example.test")
    for key in ("GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "GIT_COMMON_DIR"):
        env.pop(key, None)

    def git(folder, *args):
        return subprocess.check_output(["git", *args], cwd=folder, text=True,
                                       env=env, timeout=30).strip()

    def commit(folder, name):
        (folder / name).write_text(name, encoding="utf-8")
        git(folder, "add", name)
        git(folder, "commit", "-qm", name)
        return git(folder, "rev-parse", "HEAD")

    # Local clones use the configured initial branch for an unborn
    # source. Neither its branch name nor its private config is copied.
    empty = work / "blank #remote"
    git(work, "init", "-q", "-b", "other", str(empty))
    git(empty, "config", "clone.privatesetting", "keep-local")
    (empty / ".git/hooks").mkdir(exist_ok=True)
    (empty / ".git/hooks/privatescript").write_bytes(b"private")
    dest = work / "initial clone"
    defaults = work / ".gitconfig"
    assert not defaults.exists()
    defaults.write_text("[init]\n defaultBranch = dev/topic\n", encoding="utf-8")
    try:
        subprocess.check_call([app, "clone", empty.name, dest], cwd=work, env=env, timeout=30)
        assert git(dest, "symbolic-ref", "HEAD") == "refs/heads/dev/topic"
        assert git(dest, "config", "branch.dev/topic.merge") == "refs/heads/dev/topic"
        assert git(dest, "config", "branch.dev/topic.remote") == "origin"
        assert Path(git(dest, "remote", "get-url", "origin")).resolve() == empty.resolve()
        assert not (dest / ".git/hooks/privatescript").exists()
        assert "keep-local" not in (dest / ".git/config").read_text(encoding="utf-8")
        assert not (dest / ".git/index").exists()
        assert not git(dest, "status", "--porcelain")
    finally:
        defaults.unlink()

    git(empty, "symbolic-ref", "HEAD", "refs/heads/branch/topic")
    (empty / "nested").mkdir()
    executable = empty / "nested" / "run"
    executable.write_bytes(b"committed\n")
    executable.chmod(0o755)
    git(empty, "add", "nested/run")
    if sys.platform.startswith("linux"):
        (empty / "current").symlink_to("nested/run")
        os.symlink(b"../missing-\xff", os.fsencode(empty / "nested/missing"))
        (empty / ".gitattributes").write_text("current ident text eol=crlf\n")
        git(empty, "add", "current", "nested/missing", ".gitattributes")
    original = commit(empty, "first")
    git(empty, "branch", "other", original)
    git(empty, "tag", "-a", "-m", "release", "v0", original)
    annotated = git(empty, "rev-parse", "refs/tags/v0")
    tip = commit(empty, "second")
    executable.write_bytes(b"uncommitted\n")
    for packed in (False, True):
        if packed:
            git(empty, "gc", "--quiet")
        copy = work / ("packed clone" if packed else "fresh clone")
        address = empty / ".git" if packed else empty
        subprocess.check_call([app, "clone", address, copy], cwd=work, env=env, timeout=30)
        assert git(copy, "rev-parse", "HEAD") == tip
        assert git(copy, "symbolic-ref", "HEAD") == "refs/heads/branch/topic"
        assert git(copy, "symbolic-ref", "refs/remotes/origin/HEAD") == "refs/remotes/origin/branch/topic"
        assert git(copy, "rev-parse", "refs/remotes/origin/other") == original
        assert git(copy, "rev-parse", "refs/tags/v0") == annotated
        assert git(copy, "rev-parse", "@{upstream}") == tip
        assert (copy / "nested/run").read_bytes() == b"committed\n"
        if sys.platform.startswith("linux"):
            assert os.readlink(copy / "current") == "nested/run"
            assert os.readlink(os.fsencode(copy / "nested/missing")) == b"../missing-\xff"
        if os.name != "nt" and git(empty, "config", "core.filemode") == "true":
            assert (copy / "nested/run").stat().st_mode & 0o100
        assert not git(copy, "status", "--porcelain")
        assert git(copy, "reflog", "show", "--format=%H", "HEAD").splitlines()[-1] == tip
        assert not (copy / ".git/hooks/privatescript").exists()
        git(copy, "fsck", "--no-dangling")

    # A file URL sends reachable history in a fresh pack. A loose
    # object without a reference must stay in the source.
    unattached = empty / "unreferenced"
    unattached.write_bytes(b"missing from this transfer\n")
    hidden = git(empty, "hash-object", "-w", str(unattached))
    git(empty, "gc", "--quiet")
    # If the runner exposes a second filesystem, local clones must
    # preserve even objects that a file URL intentionally leaves out.
    scratch = Path("/dev/shm")
    if (sys.platform.startswith("linux") and scratch.is_dir() and os.access(scratch, os.W_OK | os.X_OK)
            and scratch.stat().st_dev != work.stat().st_dev and shutil.disk_usage(scratch).free > 8 << 20):
        with tempfile.TemporaryDirectory(dir=scratch, prefix="rustv-git-") as elsewhere:
            other = Path(elsewhere) / "other drive"
            subprocess.check_call([app, "clone", empty, other], cwd=work, env=env, timeout=30)
            assert git(other, "rev-parse", "HEAD") == tip
            assert git(other, "cat-file", "-t", hidden) == "blob"
            assert not git(other, "status", "--porcelain")
            git(other, "fsck", "--no-dangling")
            for obj in (empty / ".git/objects").rglob("*"):
                if obj.is_file():
                    target = other / obj.relative_to(empty)
                    assert not os.path.samefile(obj, target)
                    assert obj.read_bytes() == target.read_bytes()
    copied = work / "file transfer"
    uri = empty.resolve().as_uri()
    subprocess.check_call([app, "clone", uri, copied], cwd=work, env=env, timeout=30)
    assert git(copied, "remote", "get-url", "origin") == uri
    assert git(copied, "rev-parse", "HEAD") == tip
    assert git(copied, "rev-parse", "refs/tags/v0") == annotated
    assert git(copied, "rev-parse", "refs/remotes/origin/other") == original
    assert (copied / "nested/run").read_bytes() == b"committed\n"
    if sys.platform.startswith("linux"):
        assert os.readlink(copied / "current") == "nested/run"
        assert os.readlink(os.fsencode(copied / "nested/missing")) == b"../missing-\xff"
    assert not git(copied, "status", "--porcelain")
    database = copied / ".git/objects"
    indexes = list((database / "pack").glob("*.idx"))
    assert len(indexes) == 1
    git(copied, "verify-pack", str(indexes[0]))
    git(copied, "fsck", "--no-dangling")
    assert hidden not in git(copied, "cat-file", "--batch-all-objects", "--batch-check=%(objectname)").splitlines()

    if sys.platform.startswith("linux"):
        # Gitlinks remain empty even when their commits are unavailable.
        modules = work / "nonrecursive"
        git(work, "init", "-q", "-b", "main", str(modules))
        git(modules, "update-index", "--add", "--cacheinfo", "160000," + "ac" * 20 + ",child")
        git(modules, "update-index", "--add", "--cacheinfo", "160000," + "bd" * 20 + ",other/nested")
        (modules / ".gitmodules").write_text('[submodule "alias"]\npath = child\nurl = ../absent\n')
        git(modules, "add", ".gitmodules")
        git(modules, "commit", "-qm", "child repositories")
        for i, source in enumerate((modules, modules.as_uri())):
            target = work / f"nonrecursive-{i}"
            subprocess.check_call([app, "clone", source, target], cwd=work, env=env, timeout=30)
            for child in ("child", "other/nested"):
                assert (target / child).is_dir() and not list((target / child).iterdir())
            assert git(target, "ls-files", "--stage") == git(modules, "ls-files", "--stage")
            assert git(target, "write-tree") == git(modules, "rev-parse", "HEAD^{tree}")
            assert not git(target, "status", "--porcelain")
            assert not (target / ".git/modules").exists()
            git(target, "fsck", "--no-dangling")

        # A direct HEAD can identify a branch by tip or require an
        # additional object outside the reach of every branch and tag.
        detached = work / "unnamed head"
        git(work, "init", "-q", "-b", "main", str(detached))
        first_id = commit(detached, "first")
        git(detached, "branch", "alternate")
        git(detached, "checkout", "-q", "--detach")
        defaults.write_text("[init]\n defaultBranch = main\n")
        try:
            same = work / "same tip"
            subprocess.check_call([app, "clone", detached, same], cwd=work, env=env, timeout=30)
            assert git(same, "symbolic-ref", "HEAD") == "refs/heads/main"
            new_id = commit(detached, "unattached")
            for i, source in enumerate((str(detached), detached.as_uri())):
                dest = work / f"direct head {i}"
                subprocess.check_call([app, "clone", source, dest], cwd=work, env=env, timeout=30)
                assert (dest / ".git/HEAD").read_text() == new_id + "\n"
                assert git(dest, "rev-parse", "origin/main") == first_id
                assert not git(dest, "for-each-ref", "refs/heads")
                assert not (dest / ".git/refs/remotes/origin/HEAD").exists()
                assert "[branch " not in (dest / ".git/config").read_text()
                assert (dest / "unattached").read_text() == "unattached"
                assert not git(dest, "status", "--porcelain")
                git(dest, "fsck", "--no-dangling")
            git(detached, "symbolic-ref", "HEAD", "refs/heads/not-created")
            git(detached, "tag", "released", first_id)
            git(detached, "pack-refs", "--all")
            for i, source in enumerate((str(detached), detached.as_uri())):
                dest = work / f"no default tip {i}"
                subprocess.check_call([app, "clone", source, dest], cwd=work, env=env, timeout=30)
                assert git(dest, "symbolic-ref", "HEAD") == "refs/heads/main"
                assert git(dest, "rev-parse", "origin/main") == first_id
                assert git(dest, "rev-parse", "released") == first_id
                assert not git(dest, "for-each-ref", "refs/heads")
                assert not (dest / ".git/refs/remotes/origin/HEAD").exists()
                assert not (dest / ".git/logs/HEAD").exists()
                assert not (dest / ".git/index").exists()
                assert not (dest / "first").exists()
                assert not git(dest, "status", "--porcelain")
                git(dest, "fsck", "--no-dangling")
            git(detached, "checkout", "-q", "--detach", new_id)
            git(detached, "branch", "-D", "main", "alternate")
            git(detached, "tag", "-d", "released")
            only = work / "commit without branches"
            subprocess.check_call([app, "clone", detached.as_uri(), only], cwd=work, env=env, timeout=30)
            assert (only / ".git/HEAD").read_text() == new_id + "\n"
            assert (only / "unattached").read_text() == "unattached"
            assert not git(only, "for-each-ref")
            assert not git(only, "status", "--porcelain")
            git(only, "fsck", "--no-dangling")
        finally:
            defaults.unlink()

    # Probe config before opening the repository. The installed engine
    # may only support SHA-1. Resolve file includes without opening a repo.
    alternate = work / "repo format"
    config = alternate / ".git/config"
    config.parent.mkdir(parents=True)
    def storage_format():
        return subprocess.check_output([app, "format"], cwd=alternate, text=True,
                                       env=env, timeout=30).strip()

    assert not (alternate / ".git/HEAD").exists()
    assert storage_format() == "classic"
    config.write_bytes(b'[core]\r\n\tbare = false\r\n[remote "origin"]\r\n\turl = "a;#b"\r\n'
                       b'[Extensions]\r\n\tobjectFormat = "SHA256" ; object IDs\r\n')
    assert storage_format() == "sha256"
    config.write_text("[extensions]\nobjectFormat = sha1\n", encoding="utf-8")
    assert storage_format() == "classic"
    (config.parent / "fmt").write_text("[extensions]\nobjectFormat = sha256\n", encoding="utf-8")
    config.write_text("[include]\npath = fmt\n", encoding="utf-8")
    assert storage_format() == "sha256"
    extra = config.parent / "settings"
    extra.mkdir()
    (extra / "first").write_bytes(b"[include]\npath=../fmt\n")
    config.write_bytes(b'[include]\npath="settings/first"\npath=absent\n')
    assert storage_format() == "sha256"
    config.write_bytes(config.read_bytes() + b"[extensions]\nobjectFormat=sha1\n")
    assert storage_format() == "classic"
    (work / "my config").write_bytes(b"[extensions]\r\nobjectFormat=sha\\\r\n256\r\n")
    config.write_bytes(b'[include]\npath = "~/my config"\n')
    assert storage_format() == "sha256"
    config.write_bytes(b'[includeIf "gitdir:**"]\npath=fmt\n')
    assert storage_format() == "classic"
    config.write_bytes(b'[include]\npath = config\n')
    cycle = subprocess.run([app, "format"], cwd=alternate, env=env, capture_output=True, timeout=30)
    assert cycle.returncode != 0 and b"maximum config include depth" in cycle.stderr
    config.write_bytes(b"[extensions]\nobjectFormat=sha1\n")

    # Keep a separate Git directory relative to the file that points
    # to it. Ignore whitespace around the path and keep embedded spaces.
    separate = work / "separate"
    store = work / "metadata store"
    git(work, "init", "-q", "-b", "main", "--separate-git-dir", str(store), str(separate))
    commit(separate, "file")
    pointer = separate / ".git"
    for target in (store, os.path.relpath(store, separate)):
        for pad in (b"", b" \t"):
            pointer.write_bytes(b"gitdir:" + pad + os.fsencode(target) + b"\r\n")
            report = subprocess.check_output([app, "report", "4096"], cwd=separate, env=env, timeout=30)
            assert report == b"all\0## main\0", report

    # Exercise the short-lived snapshot reader without opening an update
    # handle. An unsupported repository version still requires validation.
    classic = work / "ordinary"
    git(work, "init", "-q", "-b", "main", str(classic))
    commit(classic, "tracked")
    def inspect_checkout():
        return subprocess.check_output([app, "read", "HEAD", "tracked", "20"],
                                       cwd=classic, env=env, timeout=30)
    assert inspect_checkout() == b"=tracked"
    bare = work / "ordinary.git"
    git(work, "clone", "-q", "--bare", str(classic), str(bare))
    def inspect_bare():
        return subprocess.check_output([app, "read", "HEAD", "tracked", "20"],
                                       cwd=bare, env=env, timeout=30)
    assert inspect_bare() == b"=tracked"
    git(bare, "gc", "--quiet")
    assert inspect_bare() == b"=tracked"
    original = (classic / ".git/config").read_bytes()
    versioned = original + b"[core]\n\trepositoryformatversion = 1\n[extensions]\n"
    for flag in (b"objectFormat = sha1", b"noop = true", b"worktreeConfig = true",
                 b"preciousObjects = true", b"relativeWorktrees = true"):
        (classic / ".git/config").write_bytes(versioned + b"\t" + flag + b"\n")
        assert inspect_checkout() == b"=tracked", flag
    (classic / ".git/config").write_bytes(versioned + b"\tobjectFormat = invalid\n")
    assert inspect_checkout() == b"-"
    (classic / ".git/config").write_bytes(original)
    git(classic, "config", "core.repositoryformatversion", "99")
    assert inspect_checkout() == b"-"
    (classic / ".git/config").write_bytes(b"[core]\n\tbare = false\n\trepositoryformatversion = 1\n"
                                            b"[extensions]\n\tfixture = true\n")
    assert inspect_checkout() == b"-"
    (classic / ".git/config").write_bytes(b"[core]\n\tbare = false\n")
    assert inspect_checkout() == b"=tracked"

    # A shared handle reads new commits in the same repository. Refuse
    # a replacement at the same path even if its copied HEAD is valid.
    if os.name == "posix":
        (classic / ".git/config").write_bytes(original)
        def held(root, change):
            before = git(root, "rev-parse", "HEAD")
            with ThreadPoolExecutor(max_workers=1) as pool, subprocess.Popen(
                    [app, "held", "-"], cwd=root, stdin=subprocess.PIPE,
                    stdout=subprocess.PIPE, text=True, env=env) as process:
                try:
                    assert pool.submit(process.stdout.readline).result(timeout=30) == before + "\n"
                    changed = change()
                    result, _ = process.communicate("continue\n", timeout=30)
                    assert process.returncode == 0 and result == changed + "\n", (root, result)
                finally:
                    if process.poll() is None:
                        process.kill()
        held(classic, lambda: commit(classic, "another"))
        for root, target in [(classic, classic / ".git"), (classic, classic), (bare, bare)]:
            def replace():
                moved = work / "original-repository"
                target.rename(moved)
                shutil.copytree(moved, target)
                return "error Git repository changed since open"
            held(root, replace)
            shutil.rmtree(target)
            (work / "original-repository").rename(target)
        for version in ["1", "99"]:
            git(classic, "config", "core.repositoryformatversion", version)
            result = subprocess.run([app, "tree", "-"], cwd=classic, stdout=subprocess.PIPE,
                                    stderr=subprocess.PIPE, env=env, timeout=30)
            assert (result.returncode == 0) == (version == "1"), (version, result)
        (classic / ".git/config").write_bytes(original)
    git(bare, "config", "core.repositoryformatversion", "99")
    assert inspect_bare() == b"-"

    # A global message search pushes loose names before unshadowed
    # packed ones. Equal commit times expose the order of those pushes.
    tied = work / "same-time"
    git(work, "init", "-q", "-b", "main", str(tied))
    fixed = dict(env, GIT_AUTHOR_DATE="@1700000000 +0000", GIT_COMMITTER_DATE="@1700000000 +0000")
    def point(name, content):
        (tied / "file").write_text(content, encoding="utf-8")
        git(tied, "add", "file")
        tree = git(tied, "write-tree")
        oid = subprocess.check_output(["git", "commit-tree", tree, "-m", "shared message"],
                                      cwd=tied, env=fixed, text=True, timeout=30).strip()
        git(tied, "update-ref", "refs/heads/" + name, oid)
    def chosen():
        return subprocess.check_output([app, "read", ":/shared", "file", "100"], cwd=tied, env=env, timeout=30)
    point("z", "last")
    point("main", "first")
    assert chosen() == b"=last"
    git(tied, "pack-refs", "--all")
    point("zz", "new")
    assert chosen() == b"=last"
    point("z", "replacement")
    assert chosen() == b"=first"

    # Resolve linked checkouts from both the primary and a linked root.
    # A stale sibling must never hide the remaining valid registrations.
    group = work / "checkouts"
    git(work, "init", "-q", "-b", "main", str(group))
    def branch_line(root):
        raw = subprocess.check_output([app, "report", "4096"], cwd=root, env=env, timeout=30)
        return raw.split(b"\0")[1].decode()

    assert branch_line(group) == "## No commits yet on main"
    tip = commit(group, "start")
    # The two branch names can independently require the full reader.
    main = group / ".git/refs/heads/main"
    tracked = main.with_name("tracked")
    original = main.read_bytes()
    git(group, "config", "branch.main.remote", ".")
    git(group, "config", "branch.main.merge", "refs/heads/tracked")
    for head_bytes in (original, original.rstrip() + b" \n"):
        main.write_bytes(head_bytes)
        assert branch_line(group) == "## main...tracked [gone]"
        for other_bytes in (original, original.rstrip() + b" \r\n"):
            tracked.write_bytes(other_bytes)
            assert branch_line(group) == "## main...tracked"
        tracked.unlink()
    git(group, "config", "--remove-section", "branch.main")
    main.write_bytes(original)
    # HEAD has already been read. Its target may be followed through
    # another five symbolic references, but never a sixth.
    head_file = group / ".git/HEAD"
    target = "refs/heads/main"
    for index in range(6):
        link = f"refs/heads/chain-{index}"
        (group / ".git" / link).write_bytes(f"ref: {target}\n".encode())
        head_file.write_bytes(f"ref: {link}\n".encode())
        target = link
        if index < 5:
            assert branch_line(group) == "## main"
    excessive = subprocess.run([app, "report", "1"], cwd=group, env=env, timeout=30, capture_output=True)
    assert excessive.returncode and b"cannot resolve reference (>5 levels deep)" in excessive.stderr
    (group / ".git" / target).write_bytes(b"ref: refs/heads/missing\n")
    assert branch_line(group) == "## No commits yet on chain-5"
    head_file.write_bytes(b"ref: refs/heads/main\n")
    for index in range(6):
        (group / ".git/refs/heads" / f"chain-{index}").unlink()
    attached, detached, stale = (work / name for name in ("linked repo", "snapshot", "stale"))
    git(group, "worktree", "add", "-q", "-b", "other", str(attached))
    git(group, "worktree", "add", "-q", "--detach", str(detached))
    git(group, "worktree", "add", "-q", "--detach", str(stale))
    stale.rename(work / "unregistered location")
    # Linked checkouts have separate indices and share the committed tree.
    (attached / "start").write_bytes(b"linked edit")
    for checkout, label, extra in ((attached, b"other", b" M start\0"), (group, b"main", b"")):
        report = subprocess.check_output([app, "report", "4096"], cwd=checkout, env=env, timeout=30)
        assert report == b"all\0## " + label + b"\0" + extra, report
    git(attached, "restore", "--", "start")
    # Accept both kinds of pointer, including CRLF. Neither an incomplete
    # registration nor an invalid link may hide a usable checkout.
    registrations = group / ".git/worktrees"
    reverse = Path(git(attached, "rev-parse", "--absolute-git-dir")) / "gitdir"
    # Read the same shared refs from a relative and an absolute
    # commondir marker. The primary checkout has no marker at all.
    shared = reverse.parent / "commondir"
    pointer = shared.read_bytes()
    for target in (os.path.relpath(group / ".git", reverse.parent), group / ".git"):
        shared.write_bytes(os.fsencode(target) + b" \t\r\n")
        assert branch_line(attached) == "## other"
        assert branch_line(group) == "## main"
    shared.write_bytes(pointer)
    original = reverse.read_bytes()
    relative = os.path.relpath(attached / ".git", reverse.parent)
    reverse.write_bytes(os.fsencode(relative) + b"\r\n")
    incomplete = registrations / "empty"
    incomplete.mkdir()
    (incomplete / "HEAD").write_bytes(b"")
    broken = registrations / "broken"
    broken.mkdir()
    (broken / "HEAD").write_bytes(b"")
    (broken / "commondir").write_bytes(b"../..\n")
    (broken / "gitdir").write_bytes(os.fsencode(attached / ".git") + b"\0junk")
    for origin in (group, attached, detached):
        response = subprocess.check_output([app, "worktrees", "-"], cwd=origin, env=env,
                                           text=True, timeout=30)
        rows = [line.split("\t") for line in response.splitlines()]
        assert len(rows) == 3 and os.path.samefile(rows[0][0], group), rows
        for path, label in ((group, "main"), (attached, "other"), (detached, tip[:12])):
            item, = [row for row in rows if os.path.samefile(row[0], path)]
            assert item[1:] == [label, label], item

    reverse.write_bytes(original)

    # The primary checkout can be redirected relative to the Git
    # directory. A linked tree keeps its own root, even if core.bare
    # applies to the primary repository.
    redirected = work / "redirected view"
    redirected.mkdir()
    (redirected / "start").write_bytes(b"redirected")
    (redirected / "new").write_bytes(b"extra")
    for target in (os.path.relpath(redirected, group / ".git"), str(redirected)):
        git(group, "config", "core.worktree", target)
        for root in (group, group / ".git"):
            report = subprocess.check_output([app, "report", "4096"], cwd=root, env=env, timeout=30)
            assert report == b"all\0## main\0 M start\0?? new\0", report
        report = subprocess.check_output([app, "report", "4096"], cwd=attached, env=env, timeout=30)
        assert report == b"all\0## other\0", report
    git(group, "config", "--unset", "core.worktree")
    git(group, "config", "core.bare", "true")
    assert branch_line(attached) == "## other"
    git(group, "config", "core.bare", "false")

    # A symbolic worktree HEAD displays the final local branch, even
    # when that branch is packed. A tag keeps its own object ID.
    git(group, "tag", "-a", "-m", "worktree", "attached-tag", tip)
    tag_id = git(group, "rev-parse", "attached-tag")
    git(group, "pack-refs", "--all")
    git(group, "symbolic-ref", "refs/heads/via", "refs/heads/main")
    for target, label in (("refs/heads/via", "main"), ("refs/tags/attached-tag", tag_id[:12])):
        head_file.write_bytes(f"ref: {target}\n".encode())
        status = "## main" if label == "main" else "## HEAD (no branch)"
        assert branch_line(group) == status
        listing = subprocess.check_output([app, "worktrees", "-"], cwd=attached, env=env, text=True, timeout=30)
        assert listing.splitlines()[0].split("\t")[1:] == [label, label]
    head_file.write_bytes(b"ref: refs/heads/main\n")

    assert branch_line(attached) == "## other"
    assert branch_line(detached) == "## HEAD (no branch)"
    # Local tracking names may themselves be symbolic, loose or packed.
    git(group, "config", "branch.main.remote", ".")
    git(group, "config", "branch.main.merge", "refs/heads/via")
    assert branch_line(group) == "## main...via"
    git(group, "config", "branch.main.merge", "refs/heads/other")
    assert branch_line(group) == "## main...other"
    git(group, "config", "--remove-section", "branch.main")
    # An annotation does not change the ID. Per-worktree rows shadow
    # names in the primary checkout and symbolic targets retain bytes.
    local_ref = reverse.parent / "refs/worktree/topic"
    local_ref.parent.mkdir(parents=True, exist_ok=True)
    local_ref.write_bytes(tip.encode("ascii") + b"\tannotation\n")
    git(group, "config", "branch.other.remote", ".")
    git(group, "config", "branch.other.merge", "refs/worktree/topic")
    assert branch_line(attached) == "## other...refs/worktree/topic"
    local_ref.write_bytes(b"ref: refs/heads/other \t\r\n")
    assert branch_line(attached) == "## other...refs/worktree/topic"
    local_ref.unlink()
    assert branch_line(attached) == "## other...refs/worktree/topic [gone]"
    git(group, "config", "--remove-section", "branch.other")
    # Common, user and worktree files must stay separate. A later level
    # can override just the merge name and inherit the remote from XDG.
    xdg = work / "xdg/git/config"
    xdg.parent.mkdir(parents=True)
    xdg.write_bytes(b'[branch "main"]\nremote=.\nmerge=refs/heads/other\n')
    assert branch_line(group) == "## main...other"
    user = work / ".gitconfig"
    user.write_bytes(b'[includeIf "onbranch:ma[ij]n"]\npath=~/branches\n')
    (work / "branches").write_bytes(b'[branch "main"]\nmerge=refs/heads/via\n')
    assert branch_line(group) == "## main...via"
    assert branch_line(attached) == "## other"
    common = group / ".git/config"
    saved = common.read_bytes()
    linked_config = reverse.parent / "config.worktree"
    linked_config.write_bytes(b'[branch "other"]\nremote=.\nmerge=refs/heads/via\n')
    (group / ".git/tracking").write_bytes(b'[branch "other"]\nremote=.\nmerge=refs/heads/main\n')
    common.write_bytes(saved + b'\n[branch "main"]\nmerge=refs/heads/other\n'
                       b'[includeIf "gitdir/i:./WORKTREES/"]\npath=tracking\n')
    assert branch_line(group) == "## main...other"
    assert branch_line(attached) == "## other...main"
    common.write_bytes(common.read_bytes() + b'[extensions]\nworktreeConfig=true\n')
    assert branch_line(attached) == "## other...via"
    assert branch_line(group) == "## main...other"
    assert branch_line(detached) == "## HEAD (no branch)"
    common.write_bytes(saved)
    linked_config.unlink()
    user.unlink()
    xdg.unlink()
    assert branch_line(group) == "## main"
    assert branch_line(attached) == "## other"
    # Linked worktrees have a local HEAD and shared branch references.
    for path in (group, attached, detached):
        head = git(path, "rev-parse", "HEAD")
        response = subprocess.check_output([app, "tree", head], cwd=path, env=env, timeout=30)
        assert response.rstrip().endswith(b" start"), (path, response)

    # Tracked files remain visible after deletion and under ignored folders.
    listing = work / "listing"
    git(work, "init", "-q", "-b", "main", str(listing))
    (listing / "cache").mkdir()
    commit(listing, "cache/saved")
    commit(listing, "gone")
    (listing / "gone").unlink()
    (listing / ".gitignore").write_bytes(b"cache/\n!cache/*.keep\n**/temp/*\n*.out\n!log.out\n/root\n")
    (listing / ".git/info").mkdir(exist_ok=True)
    (listing / ".git/info/exclude").write_bytes(b"skip.*\n")
    custom = work / "extra ignores"
    custom.write_bytes(b"*.bin\n")
    git(listing, "config", "core.excludesFile", str(custom))
    (listing / "src/temp").mkdir(parents=True)
    (listing / "src/.gitignore").write_bytes(b"/part\n!*.out\n")
    for name in ("cache/scratch", "cache/new.keep", "log.out", "test.out", "src/note.out", "src/temp/a",
                 "src/root", "src/part", "root", "skip.py", "src/input.bin", "src/doc"):
        (listing / name).write_bytes(b"file")
    expected = (b".gitignore\0cache/new.keep\0cache/saved\0gone\0log.out\0"
                b"src/.gitignore\0src/doc\0src/note.out\0src/root\0")
    assert subprocess.check_output([app, "names", "-"], cwd=listing, env=env, timeout=30) == expected

    # Quoted LF is part of the pattern. Do not interpret the second
    # physical line as another exclusion. A dangling escape is dropped.
    if os.name != "nt":
        ignore = listing / ".git/info/exclude"
        ignore.write_bytes(b"skip.*\nfirst\\\nsecond\nhidden\\")
        for name in ("first\nsecond", "second", "hidden"):
            (listing / name).write_bytes(b"new")
        view = subprocess.check_output([app, "names", "-"], cwd=listing, env=env, timeout=30)
        assert view == expected.replace(b"log.out\0", b"log.out\0second\0"), view
        for name in ("first\nsecond", "second", "hidden"):
            (listing / name).unlink()
        # An empty rule after unquoting must never hide the whole tree.
        for rule in (b"\\", b"\\\r\n"):
            ignore.write_bytes(b"skip.*\n" + rule)
            view = subprocess.check_output([app, "names", "-"], cwd=listing, env=env, timeout=30)
            assert view == expected, view
        ignore.write_bytes(b"skip.*\n")

    # A gitlink remains one entry. A tracked path replaced by an ordinary
    # directory retains both the old index name and its new visible files.
    replaced = listing / "gone"
    replaced.mkdir()
    (replaced / "extra").write_bytes(b"untracked")
    head = git(listing, "rev-parse", "HEAD")
    git(listing, "update-index", "--add", "--cacheinfo", f"160000,{head},module")
    for name in ("module", "embedded", "no-files"):
        git(listing, "init", "-q", name)
    for name in ("module/local", "embedded/chunk", "no-files/temp.out"):
        (listing / name).write_bytes(b"file")
    expected = expected.replace(b"gone\0", b"embedded/\0gone\0gone/extra\0")
    expected = expected.replace(b"log.out\0", b"log.out\0module\0")
    assert subprocess.check_output([app, "names", "-"], cwd=listing, env=env, timeout=30) == expected

    # A submodule reports as one path. Distinguish an empty directory
    # from a missing checkout and an initialized nested repository.
    modules = work / "submodule-status"
    git(work, "init", "-q", "-b", "main", str(modules))
    child = modules / "module"
    git(modules, "init", "-q", "-b", "inner", "module")
    commit(child, "tracked")
    link = git(child, "rev-parse", "HEAD")
    git(modules, "update-index", "--add", "--cacheinfo", f"160000,{link},module")
    git(modules, "commit", "-qm", "record module")

    def module_status(expected):
        actual = subprocess.check_output([app, "report", "4096"], cwd=modules, env=env, timeout=30)
        assert actual == b"all\0## main\0" + expected, (actual, expected)

    module_status(b"")
    (child / "extra").write_bytes(b"untracked")
    module_status(b" M module\0")
    (modules / ".gitmodules").write_bytes(b'[submodule "other"]\npath = module\nignore = all\n')
    git(modules, "add", ".gitmodules")
    git(modules, "commit", "-qm", "different name")
    module_status(b" M module\0")
    (modules / ".gitmodules").write_bytes(b'[submodule "module"]\npath = module\nignore = all\n')
    git(modules, "add", ".gitmodules")
    git(modules, "commit", "-qm", "matching name")
    module_status(b"")
    git(modules, "config", "diff.ignoreSubmodules", "untracked")
    module_status(b"")
    (child / "tracked").write_bytes(b"modified")
    module_status(b" M module\0")
    git(modules, "config", "diff.ignoreSubmodules", "dirty")
    module_status(b"")
    # Dirty content may be ignored, but the recorded commit still matters.
    git(child, "symbolic-ref", "HEAD", "refs/heads/unborn")
    module_status(b" M module\0")
    git(child, "symbolic-ref", "HEAD", "refs/heads/inner")
    module_status(b"")
    git(child, "commit", "-qam", "new child")
    module_status(b" M module\0")
    git(modules, "config", "diff.ignoreSubmodules", "all")
    module_status(b"")
    child.rename(work / "stored-module")
    module_status(b" D module\0")
    child.mkdir()
    module_status(b"")

    # A deep edit makes each enclosing gitlink dirty. Each repository
    # applies its own ignore policy to the next link, including preflight.
    nested = work / "nested"
    git(work, "init", "-q", "-b", "main", str(nested))
    first = nested / "sub"
    second = first / "sub"
    third = second / "sub"
    for folder in (first, second, third):
        git(folder.parent, "init", "-q", "-b", "inner", "sub")
        commit(folder, "file")
    for folder in (third, second, first):
        link = git(folder, "rev-parse", "HEAD")
        git(folder.parent, "update-index", "--add", "--cacheinfo", f"160000,{link},sub")
        git(folder.parent, "commit", "-qm", "record child")

    def nested_status(dirty):
        report = subprocess.check_output([app, "report", "4096"], cwd=nested, env=env, timeout=30)
        assert report == b"all\0## main\0" + (b" M sub\0" if dirty else b""), report
        state = subprocess.check_output([app, "status", ""], cwd=nested, env=env, timeout=30)
        assert state.strip() == (b"dirty" if dirty else b"ready"), state

    nested_status(False)
    (third / "extra").write_bytes(b"new")
    nested_status(True)
    git(second, "config", "diff.ignoreSubmodules", "untracked")
    nested_status(False)
    (third / "file").write_bytes(b"modified")
    nested_status(True)
    git(first, "config", "diff.ignoreSubmodules", "dirty")
    nested_status(False)
    git(first, "config", "--unset", "diff.ignoreSubmodules")
    git(third, "commit", "-qam", "new head")
    nested_status(True)

    # A byte budget may end inside a rename. Do not emit a partial pair.
    status_dir = work / "plain-status"
    git(work, "init", "-q", "-b", "main", str(status_dir))
    git(status_dir, "config", "core.autocrlf", "false")
    git(status_dir, "config", "core.ignorecase", "false")
    git(status_dir, "config", "core.symlinks", "true")
    commit(status_dir, "before")
    commit(status_dir, "edit")
    git(status_dir, "mv", "before", "after")
    (status_dir / "after").write_bytes(b"edited after staging")
    (status_dir / "edit").write_bytes(b"Edit")
    (status_dir / "sub").mkdir()
    (status_dir / "sub/a").write_bytes(b"untracked")
    (status_dir / ".gitignore").write_bytes(b"*.log\n")
    (status_dir / "ignored.log").write_bytes(b"junk")
    initial = b"## main\0"
    pair = b"RM after\0before\0"
    rest = b" M edit\0?? .gitignore\0?? sub/\0"
    for budget, expected in ((len(initial + pair) - 1, b"short\0" + initial),
                             (len(initial + pair), b"short\0" + initial + pair),
                             (4096, b"all\0" + initial + pair + rest)):
        actual = subprocess.check_output([app, "report", str(budget)], cwd=status_dir, env=env, timeout=30)
        assert actual == expected, (actual, expected)

    # The checkout column distinguishes suppressed content changes
    # from a missing skip-worktree entry. A conflicted path needs no stat.
    git(status_dir, "reset", "-q", "--hard", "HEAD")
    git(status_dir, "clean", "-fdqx")

    def flagged_status(expected):
        actual = subprocess.check_output([app, "report", "4096"], cwd=status_dir, env=env, timeout=30)
        assert actual == b"all\0" + initial + expected, (actual, expected)

    # An emulated link stores its literal target even when checkout
    # filters would otherwise rewrite the file.
    git(status_dir, "config", "core.symlinks", "false")
    git(status_dir, "config", "core.trustctime", "false")
    target = status_dir / "pointer"
    target.write_bytes(b"$Id: spell $\r\n")
    oid = git(status_dir, "hash-object", "-w", "--no-filters", "pointer")
    git(status_dir, "update-index", "--add", "--cacheinfo", f"120000,{oid},pointer")
    (status_dir / ".git/info/attributes").write_bytes(b"pointer text ident\n")
    flagged_status(b"A  pointer\0")
    target.write_bytes(b"$Id: other $\r\n")
    flagged_status(b"AM pointer\0")
    target.unlink()
    flagged_status(b"AD pointer\0")
    git(status_dir, "reset", "-q", "--hard", "HEAD")
    (status_dir / ".git/info/attributes").unlink()
    git(status_dir, "config", "core.symlinks", "true")
    git(status_dir, "config", "--unset", "core.trustctime")

    # A staged edit can still be paired with the deleted path. The
    # unstaged edit belongs in the second column of the same row.
    (status_dir / "source").write_bytes(b"first\nsecond\nthird\n")
    git(status_dir, "add", "source")
    git(status_dir, "commit", "-qm", "rename source")
    git(status_dir, "mv", "source", "destination")
    (status_dir / "destination").write_bytes(b"first\nsecond\nchanged\n")
    git(status_dir, "add", "destination")
    flagged_status(b"R  destination\0source\0")
    (status_dir / "destination").write_bytes(b"changed after staging")
    flagged_status(b"RM destination\0source\0")
    git(status_dir, "config", "status.renames", "false")
    flagged_status(b"AM destination\0D  source\0")
    git(status_dir, "config", "--unset", "status.renames")
    git(status_dir, "reset", "-q", "--hard", "HEAD")
    if os.name != "nt":
        git(status_dir, "mv", "source", "destination")
        (status_dir / "source").symlink_to("before")
        git(status_dir, "add", "source")
        flagged_status(b"R  destination\0source\0A  source\0")
        git(status_dir, "reset", "-q", "--hard", "HEAD")
        (status_dir / "destination").symlink_to("before")
        git(status_dir, "add", "destination")
        git(status_dir, "commit", "-qm", "rename destination link")
        (status_dir / "destination").unlink()
        (status_dir / "source").rename(status_dir / "destination")
        git(status_dir, "add", "-A")
        flagged_status(b"D  destination\0R  destination\0source\0")
        (status_dir / "destination").write_bytes(b"new content")
        flagged_status(b"DM destination\0R  destination\0source\0")
        git(status_dir, "reset", "-q", "--hard", "HEAD")
        # The final order for equal report paths comes from the index.
        # The pair sorts differently when the index folds ASCII case.
        folded = work / "folded-exchange"
        git(work, "init", "-q", "-b", "main", str(folded))
        git(folded, "config", "core.ignorecase", "true")
        git(folded, "config", "core.symlinks", "true")
        (folded / "a").write_bytes(b"moved")
        (folded / "Z").symlink_to("target")
        git(folded, "add", ".")
        git(folded, "commit", "-qm", "regular file and link")
        (folded / "Z").unlink()
        (folded / "a").rename(folded / "Z")
        (folded / "a").symlink_to("target")
        git(folded, "add", "-A")
        for tail in (b"", b"?? new\0"):
            if tail:
                (folded / "new").write_bytes(b"new")
            view = subprocess.check_output([app, "report", "4096"], cwd=folded, env=env, timeout=30)
            assert view == b"all\0## main\0T  Z\0R  Z\0a\0" + tail, view
        (folded / "a").unlink()
        (folded / "Z").write_bytes(b"edited")
        view = subprocess.check_output([app, "report", "4096"], cwd=folded, env=env, timeout=30)
        assert view == b"all\0## main\0T  Z\0RM Z\0a\0 D a\0?? new\0", view
        # Exchange the two entries. The rename and the type change
        # display the same path, but attach to different working files.
        (status_dir / "destination").unlink()
        (status_dir / "source").rename(status_dir / "destination")
        (status_dir / "source").symlink_to("before")
        git(status_dir, "add", "-A")
        flagged_status(b"R  destination\0source\0T  destination\0")
        (status_dir / "source").unlink()
        (status_dir / "destination").write_bytes(b"new content")
        flagged_status(b"RM destination\0source\0TD destination\0")
        git(status_dir, "reset", "-q", "--hard", "HEAD")
        git(status_dir, "rm", "-q", "destination")
    git(status_dir, "rm", "-q", "source")
    git(status_dir, "commit", "-qm", "remove source")

    # Replacing a directory with a link to the identical contents still
    # removes the indexed child. Do not follow a file or link in a parent.
    parent = status_dir / "block"
    (parent / "dir").mkdir(parents=True)
    (parent / "dir" / "name").write_bytes(b"checking")
    git(status_dir, "add", "block")
    git(status_dir, "commit", "-qm", "nested checkout")
    other = work / "moved-directory"
    parent.rename(other)
    flagged_status(b" D block/dir/name\0")
    parent.write_bytes(b"ordinary file")
    flagged_status(b" D block/dir/name\0?? block\0")
    parent.unlink()
    if os.name != "nt":
        parent.symlink_to(other)
        flagged_status(b" D block/dir/name\0?? block\0")
        parent.unlink()
    other.rename(parent)
    flagged_status(b"")

    if hasattr(os, "mkfifo"):
        pipe = status_dir / "pipe"
        os.mkfifo(pipe)
        flagged_status(b"")
        pipe.replace(status_dir / "edit")
        flagged_status(b" D edit\0")
        (status_dir / "edit").unlink()
        git(status_dir, "reset", "-q", "--hard", "HEAD")
    for flag, removed in (("assume-unchanged", b""), ("skip-worktree", b" D edit\0")):
        git(status_dir, "update-index", "--" + flag, "edit")
        (status_dir / "edit").write_bytes(b"changed")
        flagged_status(b"")
        (status_dir / "edit").unlink()
        flagged_status(removed)
        git(status_dir, "update-index", "--no-" + flag, "edit")
        git(status_dir, "reset", "-q", "--hard", "HEAD")
    (status_dir / "intent").write_bytes(b"text")
    git(status_dir, "add", "-N", "intent")
    flagged_status(b"AM intent\0")
    git(status_dir, "reset", "-q", "--hard", "HEAD")
    blob = git(status_dir, "rev-parse", "HEAD:edit")
    for bits, code in enumerate(("DD", "AU", "UD", "UA", "DU", "AA", "UU"), 1):
        rows = f"0 {'0'*40}\tedit\0"
        rows += "".join(f"100644 {blob} {i+1}\tedit\0" for i in range(3) if bits & (1 << i))
        subprocess.run(["git", "update-index", "-z", "--index-info"], cwd=status_dir, env=env,
                       input=rows.encode(), check=True, timeout=30)
        flagged_status(code.encode() + b" edit\0")

    if os.name == "posix":
        git(status_dir, "reset", "-q", "--hard", "HEAD")
        raw_name = os.fsdecode(b"\xffraw")
        (status_dir / raw_name).write_bytes(b"legacy")
        flagged_status(b"?? <invalid>\0")
        git(status_dir, "add", "--", raw_name)
        flagged_status(b"A  <invalid>\0")
        git(status_dir, "commit", "-qm", "raw path")
        git(status_dir, "mv", "--", raw_name, "renamed")
        flagged_status(b"R  renamed\0")
        # The undecodable source still contributes five bytes with its NUL.
        need = len(initial + b"R  renamed\0\xffraw\0")
        for budget, expected in ((need - 1, b"short\0" + initial), (need, b"all\0" + initial + b"R  renamed\0")):
            actual = subprocess.check_output([app, "report", str(budget)], cwd=status_dir, env=env, timeout=30)
            assert actual == expected, (actual, expected)

    # When the staged blob has LF endings, status must hash the normalized
    # content, even when CR and LF are read in different blocks.
    git(status_dir, "reset", "-q", "--hard", "HEAD")
    git(status_dir, "config", "core.autocrlf", "input")
    git(status_dir, "config", "core.safecrlf", "false")
    content = b"x" * 65535 + b"\r\nend\r\n"
    (status_dir / "edit").write_bytes(content)
    git(status_dir, "add", "edit")
    git(status_dir, "commit", "-qm", "lines")
    (status_dir / "edit").unlink()
    (status_dir / "edit").write_bytes(content)
    flagged_status(b"")
    (status_dir / "edit").write_bytes(content.replace(b"end", b"new"))
    flagged_status(b" M edit\0")

    # Explicit text converts CRLF even for binary-looking files. A bare
    # carriage return must survive at the boundary and at end of file.
    git(status_dir, "reset", "-q", "--hard", "HEAD")
    git(status_dir, "config", "core.autocrlf", "false")
    attrs = status_dir / ".gitattributes"
    attrs.write_bytes(b"* -text\n/edit text\n")
    forced = b"x" * 65535 + b"\r\n\0\rkeep\r\nlast\r"
    (status_dir / "edit").write_bytes(forced)
    git(status_dir, "add", ".gitattributes", "edit")
    git(status_dir, "commit", "-qm", "attributes")
    (status_dir / "edit").unlink()
    (status_dir / "edit").write_bytes(forced)
    flagged_status(b"")
    info = status_dir / ".git/info/attributes"
    info.write_bytes(b"edit -text\n")
    flagged_status(b" M edit\0")
    info.unlink()
    attrs.unlink()
    flagged_status(b" D .gitattributes\0")

    # Read the missing attributes from the index, even when HEAD has
    # different rules. A repository override still has priority.
    attrs.write_bytes(b"edit -text\n")
    git(status_dir, "add", ".gitattributes")
    attrs.unlink()
    flagged_status(b"MD .gitattributes\0 M edit\0")
    info.write_bytes(b"edit text\n")
    flagged_status(b"MD .gitattributes\0")
    info.unlink()
    git(status_dir, "reset", "-q", "--hard", "HEAD")

    # A configured file overrides the XDG default, even when missing.
    # A checkout rule for one attribute must not mask the others.
    outside = work / "shared-attributes"
    git(status_dir, "config", "core.attributesfile", str(outside))
    # A hard reset may have cached the LF checkout size or retained
    # the original CRLF size. Discard that stat data so these checks
    # always exercise the selected filter on the same staged object.
    blob = git(status_dir, "rev-parse", ":edit")
    git(status_dir, "update-index", "--cacheinfo", "100644", blob, "edit")
    outside.write_bytes(b"/edit text\n")
    attrs.write_bytes(b"edit diff\n")
    (status_dir / "edit").unlink()
    (status_dir / "edit").write_bytes(forced)
    flagged_status(b" M .gitattributes\0")
    outside.write_bytes(b"/edit -text\n")
    flagged_status(b" M .gitattributes\0 M edit\0")
    outside.unlink()
    flagged_status(b" M .gitattributes\0 M edit\0")
    git(status_dir, "config", "--unset", "core.attributesfile")

    # Macros expand in definition order, including references to a
    # different macro that changes later in the same file.
    attrs.write_bytes(b"[attr]base text\n[attr]clean base\n[attr]base binary\nedit clean\n")
    flagged_status(b" M .gitattributes\0")
    attrs.write_bytes(b"[attr]base text\n[attr]clean base\n[attr]base binary\nedit base\n")
    flagged_status(b" M .gitattributes\0 M edit\0")

    # An unregistered external driver cannot hide the built-in rules.
    # Test the same stat-free file before and after a negative pattern.
    attrs.write_bytes(b"* -text\n!other text filter=lfs working-tree-encoding=UTF-16\n")
    flagged_status(b" M .gitattributes\0")
    attrs.write_bytes(b"* -text\n!edit text filter=lfs working-tree-encoding=UTF-16\n")
    flagged_status(b" M .gitattributes\0 M edit\0")

    # Literal signs neither set text nor disable the legacy crlf rule.
    for sign in (b"+", b"-"):
        attrs.write_bytes(b"edit text=" + sign + b"\n")
        flagged_status(b" M .gitattributes\0 M edit\0")
        attrs.write_bytes(b"edit text=" + sign + b" crlf=input\n")
        flagged_status(b" M .gitattributes\0")

    # Collapse the first expanded ID before line cleaning. Split the
    # marker at the read boundary and override the attribute in info.
    attrs.write_bytes(b"edit ident text\n")
    prefix = b"v" * 65534
    expanded = prefix + b"$Id: " + b"0" * 40 + b" $\r\nend\r\n"
    # Keep the cached worktree size so the index requires a content check.
    (status_dir / "edit").write_bytes(expanded.replace(b"0", b"1"))
    git(status_dir, "add", ".gitattributes", "edit")
    git(status_dir, "commit", "-qm", "ident")
    (status_dir / "edit").unlink()
    (status_dir / "edit").write_bytes(expanded)
    flagged_status(b"")
    (status_dir / "edit").write_bytes(expanded.replace(b"end", b"new"))
    flagged_status(b" M edit\0")
    (status_dir / "edit").write_bytes(expanded)
    info.write_bytes(b"edit -ident\n")
    flagged_status(b" M edit\0")
    for sign in (b"+", b"-"):
        info.write_bytes(b"edit ident=" + sign + b"\n")
        flagged_status(b" M edit\0")
    info.unlink()

    # Verify full and short pages on both passes. A final bare CR
    # survives the newline conversion after the expanded identity.
    body = b"a" * 65535 + b"\r\n" + b"b" * 65534 + b"$Id: abc $\r\nlast\r"
    (status_dir / "edit").write_bytes(body)
    git(status_dir, "add", "edit")
    git(status_dir, "commit", "-qm", "streamed filters")
    (status_dir / "edit").unlink()
    (status_dir / "edit").write_bytes(body.replace(b"abc", b"def"))
    flagged_status(b"")
    (status_dir / "edit").write_bytes(body[:-1] + b"!")
    flagged_status(b" M edit\0")

    # Use checkout spelling for reads but the staged spelling in output.
    git(status_dir, "reset", "-q", "--hard", "HEAD")
    git(status_dir, "config", "core.ignorecase", "true")
    (status_dir / "before").rename(status_dir / "BEFORE")
    flagged_status(b"")
    (status_dir / "BEFORE").write_bytes(b"changed")
    flagged_status(b" M before\0")

    # Updating permits ignored files while rejecting other untracked paths.
    git(status_dir, "config", "core.ignorecase", "false")
    (status_dir / "BEFORE").rename(status_dir / "before")
    git(status_dir, "reset", "-q", "--hard", "HEAD")
    git(status_dir, "remote", "add", "origin", "source")
    (status_dir / ".gitignore").write_bytes(b"*.log\n")
    git(status_dir, "add", ".gitignore")
    git(status_dir, "commit", "-qm", "excludes")
    (status_dir / "trace.log").write_bytes(b"ignored")

    def preflight_status():
        return subprocess.check_output([app, "status", "source"], cwd=status_dir, env=env, timeout=30).strip()

    assert preflight_status() == b"ready"
    for flag, missing in (("assume-unchanged", b"ready"), ("skip-worktree", b"dirty")):
        git(status_dir, "update-index", "--" + flag, "edit")
        (status_dir / "edit").write_bytes(b"changed")
        assert preflight_status() == b"ready"
        (status_dir / "edit").unlink()
        assert preflight_status() == missing
        git(status_dir, "update-index", "--no-" + flag, "edit")
        git(status_dir, "reset", "-q", "--hard", "HEAD")
        assert preflight_status() == b"ready"
    (status_dir / "z").write_bytes(b"extra")
    assert preflight_status() == b"dirty"
    (status_dir / "z").unlink()
    (status_dir / "edit").write_bytes(b"modification")
    assert preflight_status() == b"dirty"

    # Check the same tree as loose and packed objects, including the mode,
    # path and ID of a submodule, symlink and executable without a checkout.
    objects = work / "objects"
    git(work, "init", "-q", "-b", "main", str(objects))
    seed = commit(objects, "plain")
    blob = git(objects, "rev-parse", "HEAD:plain")
    for mode, oid, name in (("100755", blob, "bin/runner"), ("120000", blob, "link"),
                            ("100644", blob, "dir/é 7"), ("160000", seed, "module")):
        git(objects, "update-index", "--add", "--cacheinfo", f"{mode},{oid},{name}")
    git(objects, "commit", "-qm", "objects")
    listing = subprocess.check_output(["git", "ls-tree", "-rz", "HEAD"], cwd=objects, env=env)
    expected = []
    for entry in listing.decode("utf-8").split("\0")[:-1]:
        fields, path = entry.split("\t", 1)
        mode, _, oid = fields.split()
        expected.append(f"{int(mode, 8)} {oid} {path}")
    for packed in (False, True):
        if packed:
            git(objects, "gc", "--quiet")
        output = subprocess.check_output([app, "tree", "-"], cwd=objects, env=env, timeout=30)
        assert output.decode("utf-8").splitlines() == expected, (packed, output, expected)

    # Look up files by commit, tree, annotated tag and index. The index
    # can change independently. Never follow a symlink or a submodule.
    tree = git(objects, "rev-parse", "HEAD^{tree}")
    git(objects, "tag", "-a", "-m", "release", "release", "HEAD")
    git(objects, "tag", "-a", "-m", "tree", "entries", tree)
    for label in ("release", "entries", "plain"):
        target = "HEAD:plain" if label == "plain" else label
        git(objects, "-c", "advice.nestedTag=false", "tag", "-a", "-m", label, "nested-" + label, target)
    # A resolved HEAD can be detached or point to an annotated tag. Report
    # the commit ID in each case, and walk the same root tree each time.
    tip = git(objects, "rev-parse", "HEAD")
    for target in (tip, "ref: refs/tags/release", "ref: refs/tags/nested-release", "ref: refs/heads/main"):
        (objects / ".git/HEAD").write_bytes((target + "\n").encode("ascii"))
        output = subprocess.check_output([app, "tree", tip], cwd=objects, env=env, timeout=30)
        assert output.decode("utf-8").splitlines() == expected, (target, output, expected)
    (objects / "plain").write_bytes(b"\xffA\0")
    git(objects, "add", "plain")

    def read(revision, name, limit=5):
        return subprocess.check_output([app, "read", revision, name, str(limit)],
                                       cwd=objects, env=env, timeout=30)

    # Pseudorefs belong to the checkout. A valid top-level name
    # precedes the same spelling in the branch namespace.
    git(objects, "branch", "ORIG_HEAD", tip)
    orig = objects / ".git/ORIG_HEAD"
    orig.write_bytes((seed + "\n").encode("ascii"))
    assert read("@", "dir/é 7") == b"=plain"
    # A whole @ expands before resolving the name. With a suffix,
    # only the first candidate is HEAD. An unborn HEAD can then select
    # a literal @ from a branch or tag.
    git(objects, "update-ref", "refs/heads/@", seed)
    assert read("@:dir", "é 7") == b"=plain"
    assert read("@~0", "dir/é 7") == b"=plain"
    git(objects, "symbolic-ref", "HEAD", "refs/heads/unborn")
    try:
        assert read("@", "dir/é 7") == b"-"
        assert read("@:dir", "é 7") == b"-"
        git(objects, "update-ref", "refs/tags/@", tip)
        assert read("@", "dir/é 7") == b"-"
        for op in ("@:", "@~0", "@^0", "@@{0}", "@^{tree}"):
            assert read(op, "dir/é 7") == b"=plain", op
        assert read("@:dir", "é 7") == b"=plain"
    finally:
        git(objects, "symbolic-ref", "HEAD", "refs/heads/main")
        for ref in ("refs/tags/@", "refs/heads/@"):
            git(objects, "update-ref", "-d", ref)
    assert read("ORIG_HEAD", "dir/é 7") == b"-"
    assert read("refs/heads/ORIG_HEAD", "dir/é 7") == b"=plain"
    orig.unlink()
    assert read("ORIG_HEAD", "dir/é 7") == b"=plain"
    git(objects, "branch", "-D", "ORIG_HEAD")

    # Position zero uses the current target. Upstream resolution must
    # select the tracking branch before applying parent or tree steps.
    git(objects, "update-ref", "refs/heads/previous", seed)
    git(objects, "config", "branch.main.remote", ".")
    git(objects, "config", "branch.main.merge", "refs/heads/previous")
    git(objects, "config", "branch.previous.remote", ".")
    git(objects, "config", "branch.previous.merge", "refs/heads/main")
    for branch in ("", "HEAD", "main", "refs/heads/main"):
        assert read(branch + "@{0}", "dir/é 7") == b"=plain"
        assert read(branch + "@{0}~", "dir/é 7") == b"-"
        for marker in ("@{u}", "@{upstream}"):
            assert read(branch + marker, "dir/é 7") == b"-"
            assert read(branch + marker + "^{tree}", "plain") == b"=plain"
            assert read(branch + marker + "@{0}", "plain") == b"=plain"
            assert read(branch + marker + "@{u}", "dir/é 7") == b"=plain"
            assert read(branch + marker + "@{u}@{1}", "dir/é 7") == b"-"
            assert read(branch + marker + "@{u}@{1}", "plain") == b"=plain"
    git(objects, "config", "--remove-section", "branch.previous")
    git(objects, "config", "--remove-section", "branch.main")
    git(objects, "branch", "-D", "previous")

    # A branch reflog records the previous tip. A linked checkout has
    # its own HEAD log and still shares named branch history.
    for expr in ("main@{1}", "refs/heads/main@{1}", "@{1}"):
        assert read(expr, "plain") == b"=plain"
        assert read(expr, "dir/é 7") == b"-"
    git(objects, "update-ref", "--create-reflog", "refs/heads/logged", seed)
    git(objects, "update-ref", "refs/heads/logged", tip)
    git(objects, "update-ref", "refs/heads/logged", seed)
    assert read("logged@{1}", "dir/é 7") == b"=plain"
    assert read("logged@{1}~", "dir/é 7") == b"-"
    assert read("logged@{2}", "plain") == b"=plain"
    sibling = work / "log sibling"
    git(objects, "worktree", "add", "-q", "--detach", str(sibling), seed)
    git(sibling, "checkout", "-q", "--detach", tip)
    for expr, contents in (("HEAD", b"=plain"), ("HEAD@{1}", b"-"), ("logged@{1}", b"=plain")):
        assert subprocess.check_output([app, "read", expr, "dir/é 7", "5"], cwd=sibling,
                                       env=env, timeout=30) == contents
    assert subprocess.check_output([app, "read", "@{-1}", "dir/é 7", "5"], cwd=sibling,
                                   env=env, timeout=30) == b"-"
    git(sibling, "checkout", "-q", "logged")
    git(sibling, "checkout", "-q", "--detach", seed)
    git(objects, "update-ref", "refs/heads/logged", tip)
    for expr, contents in (("@{-1}", b"=plain"), ("@{-1}~", b"-"), ("@{-2}", b"=plain")):
        assert subprocess.check_output([app, "read", expr, "dir/é 7", "5"], cwd=sibling,
                                       env=env, timeout=30) == contents
    movements = Path(git(sibling, "rev-parse", "--absolute-git-dir")) / "logs/HEAD"
    noise = f"{seed} {seed} Fixture <f@example.test> 1700000000 +0000\tcommit: unrelated\n"
    with movements.open("ab") as log:
        log.write(noise.encode("ascii") * 4100)
    assert subprocess.check_output([app, "read", "@{-1}", "dir/é 7", "5"], cwd=sibling,
                                   env=env, timeout=30) == b"=plain"
    # An unborn branch has no own history. Its linked checkout still
    # has a HEAD log, including names from previous checkout moves.
    head_file = movements.parent.parent / "HEAD"
    old_head = head_file.read_bytes()
    try:
        head_file.write_bytes(b"ref: refs/heads/newborn\n")
        for expr, path, contents in (("HEAD@{1}", "plain", b"=plain"), ("@{1}", "plain", b"-"),
                                     ("@{-1}", "dir/é 7", b"=plain"), ("HEAD@{9999}", "plain", b"-")):
            assert subprocess.check_output([app, "read", expr, path, "5"], cwd=sibling,
                                           env=env, timeout=30) == contents, expr
    finally:
        head_file.write_bytes(old_head)
    git(objects, "worktree", "remove", str(sibling))
    git(objects, "branch", "-D", "logged")

    # Dated selectors share the branch log. Use deliberately
    # unordered timestamps so sorting by date produces the wrong answer.
    git(objects, "branch", "timeline", seed)
    history = objects / ".git/logs/refs/heads/timeline"
    history.parent.mkdir(parents=True, exist_ok=True)
    history.write_bytes("".join(
        f"{before} {after} Fixture <f@example.test> {when} +0130\tmove\n"
        for before, after, when in [(tip, seed, 1600000000), (seed, tip, 1500000000),
                                     (tip, seed, 1700000000)]
    ).encode("ascii"))
    for when, contents in [(1400000000, b"-"), (1500000000, b"=plain"),
                           (1600000000, b"=plain"), (1700000000, b"-")]:
        assert read(f"timeline@{{{when}}}", "dir/é 7") == contents
    assert read("timeline@{1500000000}~", "dir/é 7") == b"-"
    for date in ("2017-07-14T02:40:00Z", "2017-07-14 08:25:00 +0545",
                 "2017-07-13 23:10:00-03:30", "2017-07-14 02:40 UTC", "2023-11-14T22:13:19Z",
                 "Fri, 14 Jul 2017 04:40:00 CEST", "Thu Jul 13 19:40:00 2017 -0700",
                 "2017-07-13T22:40 EDT", "Tue, 14 Nov 2023 17:13:19 EST"):
        assert read("timeline@{" + date + "}:dir", "é 7") == b"=plain", date
    for date in ("2017-07-14T02:39:59Z", "2023-11-14T22:13:20Z", "2147483648",
                 "Thu, 13 Jul 2017 19:39:59 PDT", "Wed Nov 15 07:13:20 2023 JST"):
        assert read("timeline@{" + date + "}", "dir/é 7") == b"-", date
    # A local ISO time uses the zone in effect at that calendar instant,
    # even if the test is running on the other side of a DST transition.
    import time
    for when, result in [(1499999999, b"-"), (1500000000, b"=plain"),
                         (1699999999, b"=plain"), (1700000000, b"-")]:
        stamp = time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(when))
        assert read("timeline@{" + stamp + "}", "dir/é 7") == result, stamp
    # Two days leave enough margin to test the live clock without
    # depending on the exact second or the machine's timezone.
    current = int(time.time())
    history.write_bytes("".join(
        f"{before} {after} Fixture <f@example.test> {when} +0130\tmove\n"
        for before, after, when in [(tip, seed, current - 14 * 86400),
                                     (seed, tip, current - 2 * 86400),
                                     (tip, seed, current - 3 * 3600)]
    ).encode("ascii"))
    for date in ("yesterday", "one day ago", "4.hours.ago", "one day 3 hours ago"):
        assert read("timeline@{" + date + "}", "dir/é 7") == b"=plain", date
    for date in ("now", "two hours ago", "last week", "8.days.ago", "last month",
                 "two.years.ago", "three Fridays ago", "2.mon"):
        assert read("timeline@{" + date + "}", "dir/é 7") == b"-", date
    # Let one entry span more than two windows and put the selected
    # change beyond two MiB. Setting a date before the whole log selects
    # the oldest new ID. A long run of commits does not count as a move.
    start = f"{seed} {tip} Fixture <f@example.test> 1500000000 +0000\tmove\n"
    back = f"{tip} {seed} Fixture <f@example.test> 1600000000 +0000\t"
    same = f"{seed} {seed} Fixture <f@example.test> 1700000000 +0000\t"
    history.write_bytes((start + back + "x" * 140000 + "\n" +
                         (same + "y" * 512 + "\n") * 4100).encode("ascii"))
    assert read("timeline@{1}", "dir/é 7") == b"-"
    assert read("timeline@{4101}", "dir/é 7") == b"=plain"
    assert read("timeline@{1400000000}", "dir/é 7") == b"=plain"
    git(objects, "branch", "-D", "timeline")

    # Message selectors use the RustV history walk. Check the resulting
    # commit, root tree, nested directory and non-directory blob by ID.
    assert read("HEAD^{/objects}", "dir/é 7") == b"=plain"
    for base in ("no-such-ref", "HEAD^90", "HEAD^{tree}", "HEAD^{/objects}^90"):
        assert read(base+"^{/objects}:dir", "é 7") == b"-"
    assert read("HEAD^{/plain}", "dir/é 7") == b"-"
    assert read(":/objects", "dir/é 7") == b"=plain"
    # The message ends in one LF. End-of-subject and end-of-line
    # assertions must remain distinct when resolving a local search.
    for pattern in (r"^objects$", r"\Aobjects\Z", r"\bobj\w+\b", r"(?i:^OBJECTS)$",
                    r"^obj(?:ects)\n\z", r"\x6fbjects\W$", r"objects\s\z", r"^obj(?=ects)", r"(?<=obj)ects",
                    r"(?<!no)objects(?!x)", r"^(?=(obj))\1ects$", r"^(?>obj)e\w++$"):
        assert read("HEAD^{/" + pattern + "}:dir", "é 7") == b"=plain", pattern
        assert read(":/" + pattern, "dir/é 7") == b"=plain", pattern
    for pattern in (r"objects\z", r"^object$", r"\Bobjects", r"objects\$", r"objects\d$",
                    r"(?<!obj)ects", r"^obj(?!ects)", r"^(?>o|obj)ects", r"^obj\w++s$"):
        assert read("HEAD^{/" + pattern + "}", "dir/é 7") == b"-", pattern
    assert read("HEAD^{/objects}^{tree}", "plain") == b"=plain"
    assert read("HEAD^{/objects}:dir", "é 7") == b"=plain"
    assert read("HEAD^{/objects}:plain", "plain") == b"-"
    assert read("HEAD^{/^obj.*s}:dir", "é 7") == b"=plain"
    assert read("HEAD^{/^[a-z]bje[^a]ts}:dir", "é 7") == b"=plain"
    assert read("HEAD^{/^[A-Z]bjects}:dir", "é 7") == b"-"
    assert read("HEAD^{/^[[:lower:]]bjects}:dir", "é 7") == b"=plain"
    assert read("HEAD^{/^[[:upper:]]bjects}:dir", "é 7") == b"-"
    assert read(":/^[[:digit:][:lower:]]bjects", "dir/é 7") == b"=plain"
    assert read(":/^[^[:alpha:]]bjects", "dir/é 7") == b"-"
    assert read(":/^o[a-z]{5}s", "dir/é 7") == b"=plain"
    assert read(":/^o[a-z]{3,4}s", "dir/é 7") == b"-"
    assert read("HEAD^{/(obj|plain)}^{/plain}", "dir/é 7") == b"-"
    assert read("HEAD^{/objects}~", "dir/é 7") == b"-"
    assert read("HEAD~^{/objects}", "dir/é 7") == b"-"
    assert read("HEAD^{/does-not-exist}", "dir/é 7") == b"-"
    assert read(":/does-not-exist", "dir/é 7") == b"-"
    assert read("HEAD^{/objects}^{/does-not-exist}~2", "dir/é 7") == b"-"

    # A packed commit, a tree and a loose annotated tag. Odd nibble
    # counts and uppercase spellings must preserve the same selection.
    tag = git(objects, "rev-parse", "release")
    for key in (tip, tree, tag):
        for width in (9, 12, 39):
            assert read(key[:width].upper(), "dir/é 7") == b"=plain"
    assert read(tip[:11] + "^0", "dir/é 7") == b"=plain"
    for width in (9, 12, 39):
        missing = "f" * width
        assert read(missing, "dir/é 7") == b"-"
        assert read("unused-42-g" + missing, "dir/é 7") == b"-"
    # A 40-digit spelling selects a real object first. A verified miss
    # can still be a branch. A describe suffix cannot select that branch.
    missing = "e" * 40
    git(objects, "update-ref", "refs/heads/" + seed, tip)
    git(objects, "update-ref", "refs/heads/" + missing, tip)
    try:
        assert read(seed, "dir/é 7") == b"-"
        assert read("refs/heads/" + seed, "dir/é 7") == b"=plain"
        assert read(missing, "dir/é 7") == b"=plain"
        assert read(missing + "^:dir", "é 7") == b"-"
        assert read("unused-1-g" + missing, "dir/é 7") == b"-"
        git(objects, "pack-refs", "--all")
        assert read(missing + "^0:dir", "é 7") == b"=plain"
        assert read(seed, "dir/é 7") == b"-"
    finally:
        for name in (seed, missing):
            git(objects, "update-ref", "-d", "refs/heads/" + name)
    # Describe suffixes are a last resort. A branch matching the entire
    # label overrides the abbreviated ID, even after packing refs.
    git(objects, "tag", "base-point", seed)
    described = git(objects, "describe", "--tags", "--long", "--match", "base-point", "HEAD")
    assert read(described, "dir/é 7") == b"=plain"
    assert read(described + "^", "dir/é 7") == b"-"
    assert read("v1-1-g" + tip.upper(), "dir/é 7") == b"=plain"
    assert read("v1-1-g" + tip[:11] + ":dir", "é 7") == b"=plain"
    git(objects, "branch", described, seed)
    # Shorthand lookup must not repair broken components or read the
    # suffix of an invalid describe name as a separate object.
    git(objects, "branch", "topic/child", tip)
    git(objects, "update-ref", "refs/remotes/test./HEAD", tip)
    def checked_names():
        assert read("topic/child", "dir/é 7") == b"=plain"
        assert read("test.", "dir/é 7") == b"=plain"
        for invalid in ("/topic/child", "topic//child", "refs//heads/topic/child",
                        "test./", "topic//child^0", "topic//child@{0}",
                        "bad//tag-1-g" + tip, ".bad-3-g" + tip[:9], "bad*-1-g" + tip):
            assert read(invalid, "dir/é 7") == b"-", invalid
    try:
        checked_names()
        git(objects, "pack-refs", "--all")
        checked_names()
    finally:
        git(objects, "update-ref", "-d", "refs/heads/topic/child")
        git(objects, "update-ref", "-d", "refs/remotes/test./HEAD")
    assert read(described, "dir/é 7") == b"-"
    git(objects, "pack-refs", "--all")
    # A loose tag directory has the same short spelling as a branch.
    # Check both the packed branch and a nested loose tag before listing.
    git(objects, "tag", "main/sub/name", seed)
    try:
        assert read("main", "dir/é 7") == b"=plain"
        assert read("main/sub/name", "dir/é 7") == b"-"
        assert read("main@{0}", "dir/é 7") == b"=plain"
    finally:
        git(objects, "tag", "-d", "main/sub/name")
    # A neighboring packed name need not decode as UTF-8.
    packed_file = objects / ".git/packed-refs"
    prior = packed_file.read_bytes()
    try:
        packed_file.write_bytes(prior + tip.encode("ascii") + b" refs/tags/unused-\xff\n")
        assert read("main@{0}", "dir/é 7") == b"=plain"
        assert read("main@{1}", "dir/é 7") == b"-"
        assert read("nested-release^{}", "dir/é 7") == b"=plain"
    finally:
        packed_file.write_bytes(prior)
    assert read(described, "dir/é 7") == b"-"
    git(objects, "branch", "-D", described)
    git(objects, "tag", "-d", "base-point")
    assert read(described, "dir/é 7") == b"=plain"

    # Resolve non-commit revisions before invoking a history command.
    # This checkout deliberately has no SDK Git engine.
    def reject_noncommits():
        for spec in (tree, tree[:12], "entries", "nested-entries^{tag}", "nested-entries^{}",
                     "HEAD:", "HEAD:dir", "HEAD:dir/", "HEAD:dir/é 7", "nested-release:plain",
                     "HEAD^{/objects}:dir/é 7", "HEAD~1:plain", "HEAD^{tree}:plain",
                     "nested-release^{commit}^{tree}", "HEAD^{tree}", "HEAD~1^{tree}",
                     blob, blob[:11], blob + "^{blob}", "nested-plain", "nested-plain^{}",
                     "nested-plain^{tag}^{blob}"):
            result = subprocess.check_output([app, "require-commit", spec], cwd=objects, env=env, timeout=30)
            assert result == b"revision must refer to a commit", (spec, result)

    def directory_snapshots():
        for spec in ("^", "~2", "^{/objects}", ":plain", ":2:dir/é 7", "HEAD^{tree", "HEAD@{0",
                     "HEAD^{tree}^", "nested-release^{}^{tag}", "HEAD^{unsupported}",
                     "release^0^{tag}", "HEAD^{commit}^{blob}", "HEAD^2147483648",
                     "entries^{tree}^{commit}", "HEAD^1tail:dir"):
            assert read(spec, "plain") == b"-", spec
        for base in ("HEAD", "HEAD^0", "HEAD^{tree}", tree, "release", "nested-entries", tip[:11]):
            assert read(base + ":", "dir/é 7") == b"=plain"
            for path in ("dir", "dir/"):
                assert read(base + ":" + path, "é 7") == b"=plain"
                assert read(base + ":" + path, "é 7", 4) == b"-"
        for path in ("/dir", "./dir", "dir//", "dir/.", "dir/é 7", "dir/../dir", "absent",
                     "dir/absent^", "dir/nonexistent@{1}", "plain/inside", "plain/", "dir/absent:child"):
            assert read("HEAD:" + path, "é 7") == b"-"

    directory_snapshots()
    reject_noncommits()
    assert read("nested-plain", "plain") == b"-"
    for revision in ("main", "refs/heads/main", "HEAD^0", "HEAD~0", "nested-release^{}",
                     "release^{tag}", "nested-release^{tag}^{tag}^{}", "entries^{tag}^{tree}",
                     "nested-release^{commit}", "release^{commit}^{tree}", "entries^{tree}"):
        assert read(revision, "dir/é 7") == b"=plain", revision
    for revision in ("main^", "HEAD^1", "HEAD~", "HEAD~1", "nested-release^1^{tree}", "release^{tag}~"):
        assert read(revision, "plain") == b"=plain", revision
        assert read(revision, "dir/é 7") == b"-", revision
    # Keep the requested depth compact even when the repository is short.
    for suffix in ("~4097", "~2147483647", "^65536", "~3000~1097"):
        assert read("main" + suffix, "plain") == b"-", suffix
    assert read("main~0~0~~0", "dir/é 7") == b"-"
    for revision in ("no-branch", "not-here^1", "missing~2:dir", "gone^{tree}:dir",
                     "refs/heads/not-here", "HEAD^47:dir", "HEAD~400:dir"):
        assert read(revision, "plain") == b"-", revision
    for revision in ("main^{blob}", "HEAD^{tag}", tree + "^{blob}", tree + "^{commit}",
                     tree + "^{tag}", "release^{blob}:dir", "entries^{commit}:dir"):
        assert read(revision, "plain") == b"-", revision
    for revision in ("main^2", "HEAD~~", "HEAD^2", "HEAD^{tree}^", "entries^{commit}", "main^{tag}",
                     "nested-release^{}^{tag}", "release^{commit}^{tag}", "release^0^{tag}"):
        assert read(revision, "plain") == b"-", revision
    for revision in ("HEAD", tree, "release", "entries", "nested-release", "nested-entries", "HEAD^{tree}", "-"):
        assert read(revision, "dir/é 7") == b"=plain"
        assert read(revision, "dir/é 7", 4) == b"-"
    assert read("-", "plain", 3) == "=�A\0".encode()
    assert read("-", "plain", 2) == b"-"
    git(objects, "gc", "--quiet")
    for revision in ("nested-release", "nested-entries"):
        assert read(revision, "dir/é 7") == b"=plain"
    directory_snapshots()
    reject_noncommits()
    # A shared clone stores its objects outside this checkout. Check
    # both the header path and full reads through the same alternate.
    shared = work / "shared objects"
    git(work, "clone", "-q", "--shared", "--no-checkout", str(objects), str(shared))
    assert (shared / ".git/objects/info/alternates").is_file()
    shared_blob = git(objects, "rev-parse", "HEAD:dir/é 7")
    def check_shared():
        for arguments, wanted in ((["size", shared_blob], b"5"),
                                    (["blob", shared_blob], b"706c61696e"),
                                    (["read", tip[:12], "dir/é 7", "5"], b"=plain")):
            assert subprocess.check_output([app, *arguments], cwd=shared, env=env, timeout=30) == wanted
        shared_tree = subprocess.check_output([app, "tree", tip], cwd=shared, env=env, timeout=30)
        assert (shared_blob + " dir/é 7").encode() in shared_tree

    check_shared()
    # Resolve links from the containing object directory, including
    # nested shared stores, a back edge, CRLF and a missing final LF.
    files = shared / ".git/objects"
    relay = work / "relay store"
    (relay / "info").mkdir(parents=True)
    (relay / "pack").mkdir()
    back = os.path.relpath(files, relay)
    source = os.path.relpath(objects / ".git/objects", relay)
    (relay / "info/alternates").write_bytes(os.fsencode(f"# nested\r\n{back}\r\n{source}"))
    (files / "info/alternates").write_bytes(os.fsencode(os.path.relpath(relay, files)))
    check_shared()

    # A stale entry or a wide list of object directories cannot
    # conceal the one store containing the requested commit.
    links = files / "info/alternates"
    previous = links.read_bytes()
    others = []
    for i in range(18):
        directory = work / f"extra store {i}"
        (directory / "pack").mkdir(parents=True)
        others.append(os.fsencode(directory))
    links.write_bytes(b"#" * 65537 + b"\n../missing\n" + b"\n".join(others * 4 + [previous]))
    check_shared()
    links.write_bytes(previous)

    # The abbreviated commit names the same object even when the
    # primary loose bucket and a linked pack both contain it.
    import zlib
    folder = files / tip[:2]
    folder.mkdir(exist_ok=True)
    body = subprocess.check_output(["git", "cat-file", "commit", tip], cwd=objects, env=env, timeout=30)
    (folder / tip[2:]).write_bytes(zlib.compress(b"commit %d\0" % len(body) + body))
    check_shared()

    # A loose update must win over the same packed name. Removing the
    # override exposes the packed entry and its annotated tag again.
    cached = objects / ".git/refs/tags/release"
    assert not cached.exists()
    cached.parent.mkdir(parents=True, exist_ok=True)
    cached.write_bytes(seed.encode() + b"\n")
    assert read("release", "dir/é 7") == b"-"
    cached.unlink()
    assert read("release", "dir/é 7") == b"=plain"
    git(objects, "symbolic-ref", "refs/remotes/test/HEAD", "refs/heads/main")
    assert read("test", "plain") == b"=plain"
    (objects / ".git/HEAD").write_bytes(b"ref: refs/tags/nested-release\n")
    output = subprocess.check_output([app, "tree", tip], cwd=objects, env=env, timeout=30)
    assert output.decode("utf-8").splitlines() == expected
    (objects / ".git/HEAD").write_bytes(b"ref: refs/heads/main\n")
    # The staged version can differ from HEAD and from the on-disk file.
    # Use extended flags, a long version-four strip count and both case modes.
    long_name = "a" * 160
    (objects / long_name).write_bytes(b"long")
    git(objects, "add", long_name)
    git(objects, "config", "core.ignorecase", "false")
    for version in (2, 3, 4):
        if version == 3:
            git(objects, "update-index", "--skip-worktree", "plain")
        git(objects, "update-index", "--index-version", str(version))
        index = objects / ".git/index"
        before = index.read_bytes()
        assert int.from_bytes(before[4:8], "big") == version
        assert read("-", "plain", 3) == "=�A\0".encode()
        assert read("-", "dir/é 7") == b"=plain"
        assert read("-", long_name) == b"=long"
        assert read("-", "PLAIN") == b"-"
        listing = subprocess.check_output([app, "names", "-"], cwd=objects, env=env, timeout=30)
        tracked = subprocess.check_output(["git", "ls-files", "-z"], cwd=objects, env=env, timeout=30)
        assert listing == tracked, (version, listing, tracked)
        assert index.read_bytes() == before
        index.write_bytes(before[:-20] + bytes(20))
        assert read("-", "plain", 3) == "=�A\0".encode()
        index.write_bytes(before[:-1] + bytes([before[-1] ^ 1]))
        assert read("-", "plain", 3) == b"-"
        index.write_bytes(before)
    # Preserve the distinction between a bare key and an empty value.
    local_config = objects / ".git/config"
    config_bytes = local_config.read_bytes()
    for setting, enabled in (("", True), (" =", False), (" = YES", True), (" = Off", False),
                             (" = -1", True), (" = 0x10", True), (" = 0k", False), (" = 2M", True)):
        local_config.write_bytes(config_bytes + f"\n[core]\nignorecase{setting}\n".encode())
        assert read("-", "PLAIN", 3) == ("=�A\0".encode() if enabled else b"-"), setting
    local_config.write_bytes(config_bytes)
    git(objects, "config", "core.ignorecase", "true")
    assert read("-", "PLAIN", 3) == "=�A\0".encode()
    git(objects, "update-index", "--no-skip-worktree", "plain")
    assert read("HEAD", "plain") == b"=plain"
    assert read("HEAD", "link") == b"=plain"
    assert read("HEAD:bin", "runner") == b"=plain"
    for wrong in ("bin", "module", "missing", "bin//runner", "bin/./runner",
                  "bin/../plain", "bin/runner/", "link/runner", "plain/runner"):
        assert read("HEAD", wrong) == b"-", wrong
    assert read(blob, "plain") == b"-"

    # Compare binary and lossy reads of loose and packed blobs, including
    # partial scalars, invalid leading bytes, valid Unicode and empty files.
    samples = (b"", b"\xf0\x9f\x92", b"\xe2\x82A", b"\xc0\x80\xed\xa0\x80",
               bytes(range(256)), "leaf ☃\0📦".encode(), b"abc" * 4096, bytes(range(256)) * 513)
    for n, data in enumerate(samples):
        (objects / f"sample-{n}").write_bytes(data)
    git(objects, "add", *[f"sample-{n}" for n in range(len(samples))])
    git(objects, "commit", "-qm", "byte samples")

    def blob_size(root, oid):
        return subprocess.check_output([app, "size", oid], cwd=root, env=env, timeout=30)

    def read_blob(oid):
        return subprocess.check_output([app, "blob", oid], cwd=objects, env=env, timeout=30)

    for packed in (False, True):
        if packed:
            git(objects, "gc", "--quiet")
        for n, data in enumerate(samples):
            name = f"sample-{n}"
            oid = git(objects, "rev-parse", f"HEAD:{name}")
            assert blob_size(objects, oid) == str(len(data)).encode(), (name, packed)
            assert read_blob(oid) == data.hex().encode(), (name, packed)
            assert read("HEAD", name, len(data)) == ("=" + data.decode("utf-8", "replace")).encode()
            if data:
                assert read("HEAD", name, len(data) - 1) == b"-"
        for spec in ("HEAD", "HEAD^{tree}", "release"):
            issue = read_blob(git(objects, "rev-parse", spec))
            assert issue.startswith(b"error the requested type does not match the type in the ODB"), issue

    # Force complete pack entries independently of the delta choices
    # made by the version of Git running this test.
    git(objects, "repack", "-adf", "--window=0")
    for n, data in enumerate(samples):
        oid = git(objects, "rev-parse", f"HEAD:sample-{n}")
        assert read_blob(oid) == data.hex().encode()

    # Build a known mixed chain. The offset delta reaches back more than
    # 127 bytes, then a reference delta selects that intermediate object.
    import hashlib

    def frame(data, window):
        stream = zlib.compressobj(wbits=window)
        return stream.compress(data) + stream.flush()

    def blob_id(data):
        return hashlib.sha1(b"blob 256\0" + data).digest()

    original = bytes(range(256))
    middle = original[:35] + b"hello" + original[40:]
    final = b"Z" + middle[1:]
    base_entry = b"\xb0\x10" + zlib.compress(original, 0)
    distance = len(base_entry)
    assert 128 <= distance < 16512
    backwards = bytes([0x80 | ((distance >> 7) - 1), distance & 127])
    change = b"\x80\x02\x80\x02\x90\x23\x05hello\x91\x28\xd8"
    first = b"\x6f" + backwards + frame(change, 9)
    second = b"\x79" + blob_id(middle) + frame(b"\x80\x02\x80\x02\x01Z\x91\x01\xff", 13)
    data = b"PACK\0\0\0\x02\0\0\0\x03" + base_entry + first + second
    trailer = hashlib.sha1(data)
    store = work / "packed"
    git(work, "init", "-q", "-b", "main", str(store))
    pack = store / ".git/objects/pack" / f"pack-{trailer.hexdigest()}.pack"
    pack.write_bytes(data + trailer.digest())
    for version in (1, 2):
        index = pack.with_suffix(".idx")
        index.unlink(missing_ok=True)
        git(store, "index-pack", "--strict", f"--index-version={version}", str(pack))
        assert index.read_bytes().startswith(b"\xfftOc") == (version == 2)
        for body in (original, middle, final):
            oid = blob_id(body).hex()
            assert blob_size(store, oid) == b"256"
            result = subprocess.check_output([app, "blob", oid], cwd=store, env=env, timeout=30)
            assert result == body.hex().encode(), oid

        # Keep the ID but give it an impossible pack offset. The object
        # is unreadable. Neither lookup may report an ordinary miss.
        clean = index.read_bytes()
        damaged = bytearray(clean)
        row = sorted(map(blob_id, (original, middle, final))).index(blob_id(original))
        position = 1024 + 24 * row if version == 1 else 1032 + 24 * 3 + 4 * row
        assert int.from_bytes(clean[position:position + 4], "big") == 12
        damaged[position:position + 4] = bytes(4)
        damaged[-20:] = hashlib.sha1(damaged[:-20]).digest()
        index.unlink()  # index-pack creates a read-only file.
        index.write_bytes(damaged)
        oid = blob_id(original).hex()
        issue = b"cannot verify Git object (" + oid.encode() + b")"
        assert issue in blob_size(store, oid)
        assert issue in subprocess.check_output([app, "blob", oid], cwd=store, env=env, timeout=30)
        index.write_bytes(clean)
        assert blob_size(store, oid) == b"256"

    # Physical order differs from ID order. Include empty blocks before
    # the base payload and more than 64 delta links in one indexed pack.
    deep = work / "deep"
    git(work, "init", "-q", "-b", "main", str(deep))
    wire = zlib.compress(original)
    padding = b"\x00\x00\x00\xff\xff" * 900
    entries = [b"\xb0\x10" + wire[:2] + padding + wire[2:]]
    previous = original
    for i in range(1, 98):
        delta = b"\x80\x02\x80\x02\x01" + bytes([i]) + b"\x91\x01\xff"
        entries.append(b"\x79" + blob_id(previous) + zlib.compress(delta))
        previous = bytes([i]) + previous[1:]
    payload = b"PACK\0\0\0\x02" + len(entries).to_bytes(4, "big") + b"".join(entries)
    stamp = hashlib.sha1(payload)
    target = deep / ".git/objects/pack" / f"pack-{stamp.hexdigest()}.pack"
    target.write_bytes(payload + stamp.digest())
    for version in (1, 2):
        target.with_suffix(".idx").unlink(missing_ok=True)
        git(deep, "index-pack", "--strict", f"--index-version={version}", str(target))
        for body in (original, previous):
            oid = blob_id(body).hex()
            assert blob_size(deep, oid) == b"256"
            result = subprocess.check_output([app, "blob", oid], cwd=deep, env=env, timeout=30)
            assert result == body.hex().encode(), (version, oid)

    # Exceed the shared open-pack limit. Check every ID, since the
    # filesystem determines which indexes are visited first.
    extra = []
    for i in range(18):
        body = bytes([i]) * 256
        payload = b"PACK\0\0\0\x02\0\0\0\x01\xb0\x10" + zlib.compress(body)
        stamp = hashlib.sha1(payload)
        path = pack.with_name("pack-" + stamp.hexdigest() + ".pack")
        path.write_bytes(payload + stamp.digest())
        git(store, "index-pack", "--strict", str(path))
        extra.append((blob_id(body).hex(), body))
    for oid, body in extra:
        assert blob_size(store, oid) == b"256"
        data = subprocess.check_output([app, "blob", oid], cwd=store, env=env, timeout=30)
        assert data == body.hex().encode()

    # Older loose files store an uncompressed type and length followed
    # by the compressed body. Use a different object directory so the
    # earlier pack cannot mask an invalid loose read.
    loose = work / "binary loose"
    git(work, "init", "-q", "-b", "main", str(loose))
    for body, header in [(b"", b"\x30"), (b"test", b"\x34"), (original, b"\xb0\x10")]:
        oid = hashlib.sha1(b"blob %d\0" % len(body) + body).hexdigest()
        path = loose / ".git/objects" / oid[:2] / oid[2:]
        path.parent.mkdir(exist_ok=True)
        path.write_bytes(header + zlib.compress(body))
        assert blob_size(loose, oid) == str(len(body)).encode()
        result = subprocess.check_output([app, "blob", oid], cwd=loose, env=env, timeout=30)
        assert result == body.hex().encode(), oid

    # The first compressed input window can contain only empty stored
    # blocks. A size query still stops after decoding a header prefix.
    padded = b"pad"
    image = b"blob 3\0" + padded
    key = hashlib.sha1(image).hexdigest()
    path = loose / ".git/objects" / key[:2] / key[2:]
    path.parent.mkdir(exist_ok=True)
    wire = zlib.compress(image)
    delayed = wire[:2] + b"\x00\x00\x00\xff\xff" * 900 + wire[2:]
    assert zlib.decompress(delayed) == image
    path.write_bytes(delayed)
    assert blob_size(loose, key) == b"3"
    missing = "1234567890" * 4
    assert b"cannot read header for (" + missing.encode() + b")" in blob_size(loose, missing)
    assert b"null OID cannot exist" in blob_size(loose, "0" * 40)
    # Full reads must authenticate the contents even after a successful
    # header read. Distinguish a damaged copy from a completely absent ID.
    def load(key):
        return subprocess.check_output([app, "blob", key], cwd=loose, env=env, timeout=30)

    assert load(key) == padded.hex().encode()
    assert b"no match for id (" + missing.encode() + b")" in load(missing)
    assert b"null OID cannot exist" in load("0" * 40)
    for damaged in (wire[:-1], wire[:-1] + bytes([wire[-1] ^ 1]),
                    zlib.compress(b"blob 3\0bad"), zlib.compress(b"blob 4\0pad")):
        path.write_bytes(damaged)
        assert b"cannot verify Git object (" + key.encode() + b")" in load(key)
    path.write_bytes(b"broken header")
    assert b"cannot verify Git object" in blob_size(loose, key)

    # Each compressed header advertises its own history limit. Test
    # complete reads and header-only queries on the same object path.
    body = original * 12
    image = b"blob %d\0" % len(body) + body
    oid = hashlib.sha1(image).hexdigest()
    path = loose / ".git/objects" / oid[:2] / oid[2:]
    path.parent.mkdir(exist_ok=True)
    for window in range(9, 16):
        path.write_bytes(frame(image, window))
        assert blob_size(loose, oid) == str(len(body)).encode()
        result = subprocess.check_output([app, "blob", oid], cwd=loose, env=env, timeout=30)
        assert result == body.hex().encode(), window

    # Compare reachability with Git itself, including criss-cross merges,
    # redundant parents, disconnected roots and reversed commit timestamps.
    graph = work / "histories"
    git(work, "init", "-q", "-b", "main", str(graph))
    base = commit(graph, "anchor")
    tree = git(graph, "rev-parse", "HEAD^{tree}")
    git(graph, "config", "branch.main.remote", ".")
    git(graph, "config", "branch.main.merge", "refs/heads/tracking")
    commits = [base]
    parents = ((0,), (0,), (1, 2), (2, 1), (3,), (4,), (6, 5), (7, 2), (), (9,), (8, 10))
    for i, group in enumerate(parents, 1):
        date = f"@{1400000000 - i} +0000"
        args = [arg for k in group for arg in ("-p", commits[k])]
        commits.append(subprocess.check_output(["git", "commit-tree", tree, "-m", str(i), *args],
            cwd=graph, text=True, timeout=30,
            env=dict(env, GIT_AUTHOR_DATE=date, GIT_COMMITTER_DATE=date)).strip())

    def compare_distance(local, tracking):
        git(graph, "update-ref", "refs/heads/main", commits[local])
        git(graph, "update-ref", "refs/heads/tracking", commits[tracking])
        result = git(graph, "rev-list", "--left-right", "--count", "main...tracking")
        ahead, behind = map(int, result.split())
        labels = [f"{label} {n}" for label, n in (("ahead", ahead), ("behind", behind)) if n]
        expected = "## main...tracking" + (" [" + ", ".join(labels) + "]" if labels else "")
        raw = subprocess.check_output([app, "report", "1024"], cwd=graph, env=env, timeout=30)
        assert raw.split(b"\0")[1].decode() == expected, (local, tracking, raw, expected)

    for left, right in ((1, 1), (3, 2), (2, 3), (3, 4), (5, 6), (7, 1),
                        (7, 8), (3, 9), (8, 10), (11, 8), (10, 11)):
        compare_distance(left, right)
    (graph / ".git/shallow").write_text(commits[3] + "\n", encoding="ascii")
    compare_distance(5, 2)
    compare_distance(5, 3)
    (graph / ".git/shallow").unlink()
    # The local replacement makes two unrelated histories share an ancestor.
    # Check both directions and ensure packed and loose objects agree.
    git(graph, "config", "advice.graftFileDeprecated", "false")
    grafts = graph / ".git/info/grafts"
    def anchor():
        return subprocess.check_output([app, "read", "HEAD^{/anchor}", "anchor", "6"],
                                       cwd=graph, env=env, timeout=30)

    grafts.write_bytes(f"{commits[9]} {commits[1]}\n".encode("ascii"))
    compare_distance(10, 2)
    assert anchor() == b"=anchor"
    compare_distance(1, 10)
    git(graph, "repack", "-a", "-d")
    compare_distance(10, 2)
    compare_distance(1, 10)
    grafts.unlink()
    compare_distance(10, 2)
    assert anchor() == b"-"

    if sys.platform.startswith("linux"):
        # The index must retain a link even when checkout deliberately
        # creates a plain file. No filter may rewrite its target bytes.
        plain_src = work / "plain-link-source"
        plain = work / "plain-link-clone"
        git(work, "init", "-q", "-b", "main", str(plain_src))
        (plain_src / ".gitattributes").write_bytes(b"latest ident text eol=crlf\n")
        literal = b"../missing\n$Id$\xff"
        os.symlink(literal, os.fsencode(plain_src / "latest"))
        git(plain_src, "add", ".")
        git(plain_src, "commit", "-qm", "link")
        assert not defaults.exists()
        defaults.write_text("[core]\n symlinks = false\n")
        try:
            subprocess.check_call([app, "clone", plain_src.as_uri(), plain], cwd=work, env=env, timeout=30)
        finally:
            defaults.unlink()
        git(plain, "config", "core.symlinks", "false")
        assert not (plain / "latest").is_symlink() and (plain / "latest").read_bytes() == literal
        assert git(plain, "ls-files", "--stage", "latest").startswith("120000 ")
        (plain_src / "latest").unlink()
        (plain_src / "latest").symlink_to("../updated")
        git(plain_src, "add", ".")
        git(plain_src, "commit", "-qm", "move link")
        (plain / "latest").write_bytes(b"local changes")
        moved = subprocess.check_output([app, "update", plain_src.as_uri()], cwd=plain, env=env, timeout=30)
        assert moved.strip() == b"dirty" and (plain / "latest").read_bytes() == b"local changes", moved
        (plain / "latest").write_bytes(literal)
        moved = subprocess.check_output([app, "update", plain_src.as_uri()], cwd=plain, env=env, timeout=30)
        assert moved.strip() == b"pulled", moved
        assert not (plain / "latest").is_symlink() and (plain / "latest").read_bytes() == b"../updated"
        assert git(plain, "write-tree") == git(plain_src, "rev-parse", "HEAD^{tree}")
        assert not git(plain, "status", "--porcelain")

        src, dst = work / "link-source", work / "link-checkout"
        git(work, "init", "-q", "-b", "main", str(src))
        commit(src, "middle")
        (src / ".gitattributes").write_text("latest ident text eol=crlf\n")
        git(src, "add", ".gitattributes")
        git(src, "commit", "-qm", "link attributes")
        git(work, "clone", "-q", str(src), str(dst))
        remote = git(dst, "remote", "get-url", "origin")
        def update_links(status=""):
            git(src, "add", "-A")
            git(src, "commit", "-qm", "change links")
            lines = subprocess.check_output([app, "apply", remote], cwd=dst, input="continue\n",
                                            text=True, env=env, timeout=30).splitlines()
            assert lines == ["behind", "pulled"], lines
            assert git(dst, "write-tree") == git(src, "rev-parse", "HEAD^{tree}")
            assert git(dst, "status", "--porcelain") == status
            assert not list((dst / ".git").glob(".checkout-*"))
            assert not list(dst.glob(".link-*"))
        target = b"../absent-\xfe/$Id$\n"
        os.symlink(target, os.fsencode(src / "latest"))
        (src / "more").mkdir()
        (src / "more/ref").symlink_to("../middle")
        update_links()
        assert os.readlink(os.fsencode(dst / "latest")) == target
        assert (dst / "more/ref").readlink() == Path("../middle")
        (src / "latest").unlink()
        (src / "latest").symlink_to("middle")
        (src / "more/ref").unlink()
        (src / "more/ref").write_bytes(b"ordinary\n")
        (src / "more/ref").chmod(0o755)
        update_links()
        assert os.readlink(dst / "latest") == "middle"
        assert not (dst / "more/ref").is_symlink() and (dst / "more/ref").stat().st_mode & 0o100
        (src / "latest").unlink()
        (src / "more/ref").unlink()
        (src / "more/ref").symlink_to("../absent")
        update_links()
        assert not (dst / "latest").is_symlink()
        assert os.readlink(dst / "more/ref") == "../absent"
        (src / "more/ref").unlink()
        update_links()
        assert not (dst / "more").exists()
        rules = src / ".gitattributes"
        (src / "lib").mkdir()
        (src / "lib/data.txt").write_bytes(b"initial\n")
        rules.write_bytes(b"*.txt text eol=crlf\n")
        update_links()
        assert (dst / "lib/data.txt").read_bytes() == b"initial\r\n"
        (src / "lib/.gitattributes").write_bytes(b"*.txt text eol=lf\n")
        (src / "lib/data.txt").write_bytes(b"local\n")
        (src / "other.txt").write_bytes(b"root\n")
        update_links()
        assert (dst / "lib/data.txt").read_bytes() == b"local\n"
        assert (dst / "other.txt").read_bytes() == b"root\r\n"
        (src / "lib/.gitattributes").unlink()
        (src / "lib/data.txt").write_bytes(b"inherited\n")
        update_links()
        assert (dst / "lib/data.txt").read_bytes() == b"inherited\r\n"
        rules.unlink()
        (src / "lib/data.txt").write_bytes(b"removed\n")
        # No write to other.txt. It now has unnormalized CRLF bytes and
        # the old index stat must not hide the change from Git.
        update_links("M other.txt")
        assert (dst / "other.txt").read_bytes() == b"root\r\n"
        assert (dst / "lib/data.txt").read_bytes() == b"removed\n"
        git(dst, "fsck", "--no-dangling")

    # A checked v2 index can take ordinary root additions directly. An
    # ignored destination must never be truncated, even after creating
    # earlier paths. The writer owns neither a preexisting lock nor a
    # colliding symlink. Exercise real SHA-1 index validation with Git.
    if os.name == "posix":
        src, dst = work / "add-source", work / "add-checkout"
        git(work, "init", "-q", "-b", "main", str(src))
        saved = commit(src, "middle")
        git(work, "clone", "-q", str(src), str(dst))
        git(dst, "config", "core.ignorecase", "false")
        git(dst, "update-index", "--index-version=2")
        remote = git(dst, "remote", "get-url", "origin")
        def apply_files():
            lines = subprocess.check_output([app, "apply", remote], cwd=dst, input="continue\n",
                                            text=True, env=env, timeout=30).splitlines()
            assert len(lines) == 2 and lines[0] == "behind", lines
            return lines[1]
        raw = b"\0new\r\n\xff"
        (src / "alpha").write_bytes(raw)
        (src / "alpha").chmod(0o755)
        (src / "omega").write_bytes(b"")
        git(src, "add", "alpha", "omega")
        git(src, "commit", "-qm", "two new files")
        index = dst / ".git/index"
        lock = dst / ".git/index.lock"
        before = index.read_bytes()
        lock.write_bytes(b"someone else")
        assert apply_files().startswith("error ")
        assert lock.read_bytes() == b"someone else" and not (dst / "alpha").exists()
        lock.unlink()
        (dst / ".git/info/exclude").write_bytes(b"omega\n")
        (dst / "omega").symlink_to("middle")
        answer = apply_files()
        assert answer.startswith("error cannot create Git checkout file"), answer
        assert not lock.exists() and index.read_bytes() == before
        assert (dst / "omega").is_symlink() and (dst / "middle").read_bytes() == b"middle"
        assert not (dst / "alpha").exists() and git(dst, "rev-parse", "HEAD") == saved
        (dst / "omega").unlink()
        assert apply_files() == "pulled"
        assert not lock.exists()
        assert (dst / "alpha").read_bytes() == raw and (dst / "alpha").stat().st_mode & 0o100
        assert (dst / "omega").read_bytes() == b""
        assert git(dst, "write-tree") == git(src, "rev-parse", "HEAD^{tree}")
        assert git(dst, "status", "--porcelain") == ""
        git(dst, "fsck", "--no-dangling")

        # When an insertion changes the preceding name, recompute the
        # strip count. Dropping 128 bytes crosses a varint boundary.
        long = "s" * 128
        for names in [(long + "1", long + "3", "u"), (long, long + "2", "t")]:
            git(dst, "update-index", "--index-version=4")
            for name in names:
                (src / name).write_bytes(name.encode())
            git(src, "add", "--", *names)
            git(src, "commit", "-qm", "insert compressed names")
            assert apply_files() == "pulled"
            assert index.read_bytes()[:8] == b"DIRC\0\0\0\4"
            assert git(dst, "ls-files", "--stage") == git(src, "ls-files", "--stage")
            assert git(dst, "write-tree") == git(src, "rev-parse", "HEAD^{tree}")
            assert git(dst, "status", "--porcelain") == ""
            git(dst, "fsck", "--no-dangling")

        # Apply attributes already tracked by the checkout. Store the
        # original blob IDs even though the bytes and sizes differ.
        (src / ".gitattributes").write_text("*.c text eol=crlf ident\n*.bin -text\n*.txt text=auto\n")
        git(src, "add", ".gitattributes")
        git(src, "commit", "-qm", "set line and identity rules")
        assert apply_files() == "pulled"
        git(dst, "config", "core.autocrlf", "true")
        bodies = {"header.c": b"$Id$\nmore\n", "plain.bin": b"raw\n", "name.txt": b"a\nb\n",
                  "nul.txt": b"n\0l\n", "auto": b"one\ntwo\n"}
        for name, data in bodies.items():
            (src / name).write_bytes(data)
        git(src, "add", "--", *bodies)
        git(src, "commit", "-qm", "add filtered files")
        assert apply_files() == "pulled"
        blob = git(src, "rev-parse", "HEAD:header.c")
        assert (dst / "header.c").read_bytes() == f"$Id: {blob} $\r\nmore\r\n".encode()
        for name in ["plain.bin", "nul.txt"]:
            assert (dst / name).read_bytes() == bodies[name]
        for name in ["name.txt", "auto"]:
            assert (dst / name).read_bytes() == bodies[name].replace(b"\n", b"\r\n")
        assert git(dst, "ls-files", "--stage") == git(src, "ls-files", "--stage")
        assert git(dst, "write-tree") == git(src, "rev-parse", "HEAD^{tree}")
        assert git(dst, "status", "--porcelain") == ""
        git(dst, "fsck", "--no-dangling")

        # Only additions under existing tracked directories are eligible.
        # If the last one collides, rollback removes only our earlier files.
        if sys.platform.startswith("linux") and Path("/proc/self/fd").is_dir():
            folder = Path("nested/deeper")
            (src / folder).mkdir(parents=True)
            (src / folder / "tracked").write_bytes(b"\0")
            (src / folder / ".gitattributes").write_bytes(b"*.c -text -ident\n")
            git(src, "add", "nested")
            git(src, "commit", "-qm", "track nested folder")
            assert apply_files() == "pulled"
            before_head = git(dst, "rev-parse", "HEAD")
            git(dst, "update-index", "--index-version=4")
            (dst / ".git/info/exclude").write_text("/nested/deeper/z.bin\n")
            first = folder / "a.c"
            last = folder / "z.bin"
            (src / first).write_bytes(b"$Id$\nend\n")
            (src / first).chmod(0o755)
            (src / last).write_bytes(b"\0nested")
            git(src, "add", "nested")
            git(src, "commit", "-qm", "add nested files")
            victim = work / "local-copy"
            victim.write_bytes(b"saved")
            (dst / last).symlink_to(victim)
            before = index.read_bytes()
            assert apply_files().startswith("error ")
            assert not (dst / first).exists() and not lock.exists()
            assert (dst / last).is_symlink() and victim.read_bytes() == b"saved"
            assert git(dst, "rev-parse", "HEAD") == before_head and index.read_bytes() == before
            (dst / last).unlink()
            assert apply_files() == "pulled"
            assert (dst / first).read_bytes() == b"$Id$\nend\n"
            assert (dst / first).stat().st_mode & 0o100
            assert (dst / last).read_bytes() == b"\0nested"
            assert index.read_bytes()[:8] == b"DIRC\0\0\0\4"
            assert git(dst, "ls-files", "--stage") == git(src, "ls-files", "--stage")
            assert git(dst, "write-tree") == git(src, "rev-parse", "HEAD^{tree}")
            assert not git(dst, "status", "--porcelain")
            git(dst, "fsck", "--no-dangling")

    # A commit can advance with no tree changes. Keep the complete
    # existing index, including its tree cache, and still respect its lock.
    if sys.platform.startswith("linux"):
        same_tree = work / "identical-tree"
        same_copy = work / "identical-checkout"
        git(work, "init", "-q", "-b", "main", same_tree)
        git(same_tree, "commit", "--allow-empty", "-qm", "start")
        git(work, "clone", "-q", same_tree, same_copy)
        git(same_tree, "commit", "--allow-empty", "-qm", "still empty")
        cached = same_copy / ".git/index"
        cached.unlink(missing_ok=True)

        def advance():
            return subprocess.check_output([app, "update", str(same_tree)], cwd=same_copy, env=env,
                                           text=True, timeout=30).strip()

        assert advance() == "pulled" and cached.read_bytes()[:4] == b"DIRC"
        first_tip = commit(same_tree, "unchanged")
        assert advance() == "pulled"
        for version in (2, 3, 4):
            git(same_copy, "update-index", "--index-version", str(version))
            git(same_copy, "write-tree")
            image = cached.read_bytes()
            stamp = (same_copy / "unchanged").stat()
            git(same_tree, "commit", "--allow-empty", "-qm", "same files")
            held = cached.with_name("index.lock")
            held.write_bytes(b"existing writer")
            assert advance().startswith("error the index is locked")
            assert held.read_bytes() == b"existing writer" and cached.read_bytes() == image
            assert git(same_copy, "rev-parse", "HEAD") == first_tip
            held.unlink()
            assert advance() == "pulled" and cached.read_bytes() == image
            first_tip = git(same_tree, "rev-parse", "HEAD")
            assert git(same_copy, "rev-parse", "HEAD") == first_tip
            after = (same_copy / "unchanged").stat()
            assert (after.st_ino, after.st_mtime_ns) == (stamp.st_ino, stamp.st_mtime_ns)
        git(same_copy, "fsck", "--no-dangling")

    # An ordinary parent fast-forward updates the gitlink without
    # changing the checked-out revision or local files in the child.
    if sys.platform.startswith("linux"):
        child = work / "gitlink-child"
        parent = work / "gitlink-parent"
        git(work, "init", "-q", "-b", "main", child)
        old = commit(child, "first")
        new = commit(child, "second")
        git(work, "init", "-q", "-b", "main", parent)
        (parent / ".gitmodules").write_text(
            '[submodule "lib"]\npath = deps/lib\nurl = ./unused\n', encoding="utf-8")
        git(parent, "add", ".gitmodules")
        git(parent, "update-index", "--add", "--cacheinfo", "160000," + old + ",deps/lib")
        git(parent, "commit", "-qm", "old module")
        for state in ("plain", "local", "initialized", "edited"):
            git(work, "clone", "-q", parent, work / ("gitlink-" + state))
        git(parent, "update-index", "--cacheinfo", "160000," + new + ",deps/lib")
        tip = commit(parent, "sibling")
        for state in ("plain", "local", "initialized", "edited"):
            directory = work / ("gitlink-" + state)
            nested = directory / "deps/lib"
            if state in ("initialized", "edited"):
                git(directory, "clone", "-q", child, nested)
                git(nested, "checkout", "-q", old)
            if state == "local":
                (nested / "keep").write_bytes(b"local")
            if state == "edited":
                (nested / "first").write_bytes(b"edited")
            prior = nested.stat()
            reply = subprocess.check_output([app, "update", str(parent)], cwd=directory,
                                            env=env, text=True, timeout=30).strip()
            assert nested.stat().st_ino == prior.st_ino
            if state == "edited":
                assert reply == "dirty" and (nested / "first").read_bytes() == b"edited"
                assert not (directory / "sibling").exists()
                assert git(directory, "rev-parse", ":deps/lib") == old
                continue
            assert reply == "pulled" and git(directory, "rev-parse", "HEAD") == tip
            assert git(directory, "rev-parse", ":deps/lib") == new
            if state == "initialized":
                assert git(nested, "rev-parse", "HEAD") == old
            elif state == "local":
                assert (nested / "keep").read_bytes() == b"local"
            else:
                assert not list(nested.iterdir())
            git(directory, "fsck", "--no-dangling")

    # Adding a gitlink creates an empty directory without opening the
    # child repository. A parent lock failure must leave no new paths.
    def check_new_module():
        source = work / "module-add"
        git(work, "init", "-q", "-b", "main", source)
        first = commit(source, "base")
        dest = work / "module-new"
        git(work, "clone", "-q", source, dest)
        (source / ".gitmodules").write_bytes(b'[submodule "lib"]\npath = deps/lib\nurl = ./missing\n')
        git(source, "add", ".gitmodules")
        for child in ("deps/lib", "deps/next/item"):
            git(source, "update-index", "--add", "--cacheinfo", "160000," + "12" * 20 + "," + child)
        git(source, "commit", "-qm", "add modules")

        def update():
            return subprocess.check_output([app, "update", str(source)], cwd=dest,
                                           env=env, text=True, timeout=30).strip()

        lock = dest / ".git/index.lock"
        lock.write_bytes(b"busy")
        assert update().startswith("error ") and lock.read_bytes() == b"busy"
        assert git(dest, "rev-parse", "HEAD") == first
        assert not (dest / "deps").exists() and not (dest / ".gitmodules").exists()
        lock.unlink()
        assert update() == "pulled"
        assert git(dest, "write-tree") == git(source, "rev-parse", "HEAD^{tree}")
        for child in ("deps/lib", "deps/next/item"):
            assert not list((dest / child).iterdir())
            assert git(dest, "rev-parse", ":" + child) == "12" * 20

    if sys.platform.startswith("linux"):
        check_new_module()

    # A clean uninitialized submodule can hold untracked user data.
    # Dropping the gitlink must never recursively remove that directory.
    def check_retirement():
        retire = work / "retire-module"
        git(work, "init", "-q", "-b", "main", retire)
        (retire / ".gitmodules").write_bytes(b'[submodule "lib"]\npath = deps/lib\nurl = ./unused\n')
        git(retire, "add", ".gitmodules")
        git(retire, "update-index", "--add", "--cacheinfo", "160000," + "ab" * 20 + ",deps/lib")
        git(retire, "commit", "-qm", "add module")
        original = git(retire, "rev-parse", "HEAD")
        for case in ("drop", "replace", "limit", "many"):
            upstream = work / ("upstream-" + case)
            git(work, "clone", "-q", retire, upstream)
            directory = work / ("retire-" + case)
            git(work, "clone", "-q", upstream, directory)
            nested = directory / "deps/lib"
            nested.mkdir(parents=True, exist_ok=True)
            (nested / "local").write_bytes(b"preserve")
            (upstream / "deps/lib").rmdir()
            git(upstream, "update-index", "--force-remove", "deps/lib")
            git(upstream, "rm", "-q", ".gitmodules")
            if case == "replace":
                (upstream / "deps").mkdir(exist_ok=True)
                (upstream / "deps/lib").write_bytes(b"replace")
                git(upstream, "add", "deps/lib")
            if case in ("limit", "many"):
                # Two removed paths leave room for 254 incoming files.
                for i in range(254 if case == "limit" else 255):
                    (upstream / str(i)).write_bytes(b"new")
                git(upstream, "add", ".")
            git(upstream, "commit", "-qm", "drop module")
            result = subprocess.run([app, "update", str(upstream)], cwd=directory, env=env,
                                    capture_output=True, timeout=30)
            assert (nested / "local").read_bytes() == b"preserve"
            if case in ("drop", "limit") and sys.platform.startswith("linux"):
                assert result.returncode == 0 and result.stdout.strip() == b"pulled", result
                if case == "limit":
                    assert (directory / "253").read_bytes() == b"new"
                assert git(directory, "write-tree") == git(upstream, "rev-parse", "HEAD^{tree}")
                assert not git(directory, "ls-files", "deps/lib", ".gitmodules")
                assert git(directory, "rev-parse", "HEAD") == git(upstream, "rev-parse", "HEAD")
            else:
                assert result.returncode == 0 and b"error cannot safely replace a Git submodule" in result.stdout, result
                assert git(directory, "rev-parse", "HEAD") == original
                assert git(directory, "rev-parse", ":deps/lib") == "ab" * 20
                assert not (directory / "0").exists()
            assert not (directory / ".git/index.lock").exists()

    check_retirement()

    # One replacement consumes two images. Test both the largest
    # matching RustV plan and the provider path just beyond its limit.
    def check_batch_lock(additions, version, cache=False, flag=None):
        source = work / f"large-change-{additions}"
        dest = work / f"large-update-{additions}"
        git(work, "init", "-q", "-b", "main", source)
        original = commit(source, "a")
        git(work, "clone", "-q", source, dest)
        if flag:
            (source / "z").write_bytes(b"base")
            git(source, "add", "z")
            git(source, "commit", "-qm", "preserved path")
            git(dest, "pull", "--ff-only", "-q")
            original = git(dest, "rev-parse", "HEAD")
            git(dest, "update-index", "--" + flag, "z")
            (dest / "z").write_bytes(b"private")
        git(dest, "update-index", "--index-version", str(version))
        if cache:
            git(dest, "update-index", "--untracked-cache")
            assert b"UNTR" in (dest / ".git/index").read_bytes()
        (source / "a").write_bytes(b"replacement")
        (source / "batch").mkdir()
        for i in range(additions):
            (source / "batch" / str(i)).write_bytes(b"new")
        git(source, "add", ".")
        git(source, "commit", "-qm", "large change")

        def update():
            return subprocess.check_output([app, "update", str(source)], cwd=dest,
                                           env=env, text=True, timeout=30).strip()

        index = dest / ".git/index"
        previous = index.read_bytes()
        lock = index.with_name("index.lock")
        for kind in (("file", "link") if os.name == "posix" else ("file",)):
            if kind == "link":
                lock.symlink_to("missing")
            else:
                lock.write_bytes(b"other writer")
            answer = update()
            assert answer.startswith("error the index is locked"), answer
            assert not (dest / "batch").exists() and (dest / "a").read_bytes() == b"a"
            assert index.read_bytes() == previous and git(dest, "rev-parse", "HEAD") == original
            if kind == "link":
                assert lock.is_symlink() and not (lock.parent / "missing").exists()
            else:
                assert lock.read_bytes() == b"other writer"
            lock.unlink()
        assert update() == "pulled"
        if flag:
            assert (dest / "z").read_bytes() == b"private"
            assert git(dest, "ls-files", "-v", "z") == ("h z" if flag == "assume-unchanged" else "S z")
        assert index.read_bytes()[4:8] == previous[4:8]
        assert git(dest, "write-tree") == git(source, "rev-parse", "HEAD^{tree}")
        assert (dest / "a").read_bytes() == b"replacement" and (dest / f"batch/{additions - 1}").read_bytes() == b"new"
        assert not lock.exists()
        assert not git(dest, "status", "--porcelain")
        (dest / "batch/0").write_bytes(b"mod")
        assert git(dest, "diff", "--name-only") == "batch/0"

    check_batch_lock(254, 2)
    check_batch_lock(255, 4)
    check_batch_lock(253, 2, cache=True)
    check_batch_lock(256, 4, cache=True)
    check_batch_lock(250, 2, flag="assume-unchanged")
    check_batch_lock(251, 3, flag="skip-worktree")
    check_batch_lock(257, 3, flag="skip-worktree")
    check_batch_lock(258, 4, flag="assume-unchanged")
    check_batch_lock(259, 4, flag="skip-worktree")

    # Start without an index, then add several children under new and
    # existing folders. No checkout file may be created before index.lock.
    first = work / "initial-tree"
    target_dir = work / "initial-checkout"
    git(work, "init", "-q", "-b", "main", first)
    git(first, "commit", "--allow-empty", "-qm", "empty")
    git(work, "clone", "-q", first, target_dir)
    index_path = target_dir / ".git/index"
    index_path.unlink(missing_ok=True)
    (first / "one/two").mkdir(parents=True)
    (first / "one/two/a").write_bytes(b"new")
    (first / "one/b").write_bytes(b"next")
    git(first, "add", "one")
    git(first, "commit", "-qm", "create directories")
    def first_update():
        return subprocess.check_output([app, "update", str(first)], cwd=target_dir, env=env,
                                       text=True, timeout=30).strip()
    assert first_update() == "pulled"
    assert git(target_dir, "write-tree") == git(first, "rev-parse", "HEAD^{tree}")
    (first / "one/new/sub").mkdir(parents=True)
    (first / "one/new/sub/b").write_bytes(b"a\0b")
    git(first, "add", "one")
    git(first, "commit", "-qm", "add a sibling directory")
    if sys.platform.startswith("linux") and Path("/proc/self/fd").is_dir():
        lock = index_path.with_name("index.lock")
        lock.write_bytes(b"another update")
        assert first_update().startswith("error ")
        assert not (target_dir / "one/new").exists()
        assert lock.read_bytes() == b"another update"
        lock.unlink()
    assert first_update() == "pulled"
    assert (target_dir / "one/two/a").read_bytes() == b"new"
    assert (target_dir / "one/new/sub/b").read_bytes() == b"a\0b"
    assert git(target_dir, "write-tree") == git(first, "rev-parse", "HEAD^{tree}")
    assert not git(target_dir, "status", "--porcelain")

    # Replace content and preserve a concurrent worktree edit.
    tracked = target_dir / "one/two/a"
    if sys.platform.startswith("linux"):
        tracked.chmod(0o640)
    (first / "one/two/a").write_bytes(b"changed\n")
    git(first, "add", "one")
    git(first, "commit", "-qm", "edit existing file")
    tracked.write_bytes(b"local")
    assert first_update() == "dirty"
    assert tracked.read_bytes() == b"local"
    tracked.write_bytes(b"new")
    assert first_update() == "pulled"
    assert tracked.read_bytes() == b"changed\n"
    if sys.platform.startswith("linux"):
        assert tracked.stat().st_mode & 0o777 == 0o640
    assert git(target_dir, "write-tree") == git(first, "rev-parse", "HEAD^{tree}")
    assert not list((target_dir / ".git").glob(".checkout-*"))

    if sys.platform.startswith("linux"):
        # Replace a tracked file with a subtree. Check a
        # conflicting worktree edit before exercising the fast-forward.
        leaf = first / "one/b"
        leaf.unlink()
        (leaf / "more").mkdir(parents=True)
        (leaf / "more/end").write_bytes(b"new child\n")
        git(first, "add", "one")
        git(first, "commit", "-qm", "replace file with directory")
        dest = target_dir / "one/b"
        previous = dest.read_bytes()
        dest.write_bytes(b"changed locally")
        assert first_update() == "dirty" and dest.read_bytes() == b"changed locally"
        dest.write_bytes(previous)
        assert first_update() == "pulled"
        assert (dest / "more/end").read_bytes() == b"new child\n"
        assert git(target_dir, "write-tree") == git(first, "rev-parse", "HEAD^{tree}")
        assert not list((target_dir / ".git").glob(".checkout-*"))
        assert not git(target_dir, "status", "--porcelain")

        # A directory can become a leaf only after every old child is
        # accounted for. An ignored edit is still someone else's data.
        git(first, "rm", "-qr", "one/b")
        leaf.write_bytes(b"again")
        git(first, "add", "one")
        git(first, "commit", "-qm", "replace directory with file")
        extra = dest / "more/untracked"
        (target_dir / ".git/info/exclude").write_text("untracked\n")
        extra.write_bytes(b"kept")
        tip = git(target_dir, "rev-parse", "HEAD")
        assert first_update().startswith("error ")
        assert git(target_dir, "rev-parse", "HEAD") == tip
        assert extra.read_bytes() == b"kept" and (dest / "more/end").read_bytes() == b"new child\n"
        assert not list((target_dir / ".git").glob(".checkout-*"))
        extra.unlink()
        assert first_update() == "pulled"
        assert dest.read_bytes() == b"again"
        assert git(target_dir, "write-tree") == git(first, "rev-parse", "HEAD^{tree}")
        assert not list((target_dir / ".git").glob(".checkout-*"))

    # A removed tracked subtree can contain ignored data. Never clean
    # recursively, including after the last tracked file is gone.
    ignored = target_dir / "one/new/sub/kept"
    (target_dir / ".git/info/exclude").write_text("kept\n")
    ignored.write_bytes(b"untracked")
    git(first, "rm", "-qr", "one")
    git(first, "commit", "-qm", "remove tracked files")
    tracked.write_bytes(b"local")
    assert first_update() == "dirty" and tracked.read_bytes() == b"local"
    tracked.write_bytes(b"changed\n")
    assert first_update() == "pulled"
    assert not tracked.exists() and not (target_dir / "one/b").exists()
    assert not (target_dir / "one/new/sub/b").exists() and ignored.read_bytes() == b"untracked"
    assert git(target_dir, "write-tree") == git(first, "rev-parse", "HEAD^{tree}")
    assert not list((target_dir / ".git").glob(".checkout-*"))
    assert not git(target_dir, "status", "--porcelain")

    # Use Git itself to advertise and serve a self-contained pack over
    # HTTP. Exercise both file content and remote-only references.
    remote = work / "smart-server"
    checkout = work / "smart-checkout"
    git(work, "init", "-q", "-b", "main", str(remote))
    old_tip = commit(remote, "original")
    git(remote, "branch", "side")
    git(remote, "tag", "-a", "v1", "-m", "earlier")
    (remote / "nested").mkdir()
    image = bytes(range(256)) * 257
    (remote / "nested/data.bin").write_bytes(image)
    git(remote, "add", ".")
    git(remote, "commit", "-qm", "files")
    calls = []

    class UploadPack(BaseHTTPRequestHandler):
        def serve_pack(self, advert):
            calls.append((self.command, self.path, self.headers.get("Authorization")))
            command = ["git", "upload-pack", "--stateless-rpc"]
            data = b""
            if advert:
                command.append("--advertise-refs")
            else:
                data = self.rfile.read(int(self.headers["Content-Length"]))
            response = subprocess.check_output([*command, "."], input=data, env=env,
                                               cwd=remote, timeout=30)
            if advert:
                response = b"001e# service=git-upload-pack\n0000" + response
            self.send_response(200)
            media = "advertisement" if advert else "result"
            self.send_header("Content-Type", "application/x-git-upload-pack-" + media)
            self.send_header("Content-Length", str(len(response)))
            self.end_headers()
            self.wfile.write(response)

        def do_GET(self):
            self.serve_pack(True)

        def do_POST(self):
            self.serve_pack(False)

        def log_message(self, *_):
            pass

    with ThreadingHTTPServer(("127.0.0.1", 0), UploadPack) as server:
        url = f"http://127.0.0.1:{server.server_port}/project.git"
        thread = Thread(target=server.serve_forever, kwargs={"poll_interval": 0.02})
        thread.start()
        try:
            subprocess.run([app, "clone-public", url, checkout], cwd=work, env=env,
                           check=True, timeout=45)
            assert calls == [("GET", "/project.git/info/refs?service=git-upload-pack", None),
                             ("POST", "/project.git/git-upload-pack", None)], calls
            assert git(checkout, "rev-parse", "origin/side") == old_tip
            original = git(checkout, "rev-parse", "HEAD")

            def public(mode, expected, address=url):
                value = subprocess.check_output([app, mode, address], cwd=checkout,
                                                env=env, timeout=45, text=True).strip()
                assert value == expected, (mode, value, expected)

            calls.clear()
            public("fetch-public", "origin_mismatch", url + "-other")
            assert not calls
            public("fetch-public", "up_to_date")
            assert [call[0] for call in calls] == ["GET"], calls
            git(remote, "branch", "-D", "side")
            after = commit(remote, "new")
            git(remote, "tag", "-a", "v2", "-m", "later")
            calls.clear()
            public("fetch-public", "behind")
            assert [call[0] for call in calls] == ["GET", "POST"], calls
            assert not any(auth for _, _, auth in calls)
            assert git(checkout, "rev-parse", "HEAD") == original
            assert git(checkout, "rev-parse", "origin/main") == after
            assert not git(checkout, "branch", "-r", "--list", "origin/side")
            assert git(checkout, "rev-parse", "v2^{}") == after
            assert not (checkout / "new").exists()
            public("update-public", "pulled")
            assert (checkout / "new").read_bytes() == b"new"
            public("update-public", "up_to_date")
            # Ordinary Git entry points can also select this HTTP path.
            # A mismatched explicit origin must make no new requests.
            calls.clear()
            public("fetch", "origin_mismatch", url + "-other")
            assert not calls
            public("fetch-default", "up_to_date")
            final = commit(remote, "default")
            public("fetch", "behind")
            assert not (checkout / "default").exists()
            public("update", "pulled")
            assert git(checkout, "rev-parse", "HEAD") == final
            extra = work / "plain-checkout"
            subprocess.run([app, "clone", url, extra], cwd=work, env=env,
                           check=True, timeout=45)
            assert git(extra, "rev-parse", "HEAD") == final
            assert (extra / "default").read_bytes() == b"default"
            # A detached HEAD can point outside the branch and tag
            # history. Request that commit in the same upload-pack.
            git(remote, "checkout", "--quiet", "--detach")
            detached = commit(remote, "unnamed")
            unnamed = work / "detached-http"
            calls.clear()
            subprocess.run([app, "clone-public", url, unnamed], cwd=work, env=env,
                           check=True, timeout=45)
            assert [call[0] for call in calls] == ["GET", "POST"], calls
            assert (unnamed / ".git/HEAD").read_text() == detached + "\n"
            assert (unnamed / "unnamed").read_bytes() == b"unnamed"
            assert git(unnamed, "rev-parse", "origin/main") == final
            assert not git(unnamed, "for-each-ref", "refs/heads")
            assert not git(unnamed, "status", "--porcelain")
            git(unnamed, "fsck", "--no-dangling")
            git(remote, "symbolic-ref", "HEAD", "refs/heads/not-created")
            partial = work / "http-unborn"
            calls.clear()
            subprocess.run([app, "clone-public", url, partial], cwd=work, env=env,
                           check=True, timeout=45)
            assert [call[0] for call in calls] == ["GET", "POST"], calls
            assert git(partial, "rev-parse", "origin/main") == final
            assert git(partial, "rev-parse", "v2^{}") == after
            assert not git(partial, "for-each-ref", "refs/heads")
            assert not (partial / ".git/index").exists()
            assert not (partial / ".git/refs/remotes/origin/HEAD").exists()
            git(partial, "fsck", "--no-dangling")
            # Empty advertisements finish at discovery. Never send an
            # upload request without an advertised object to fetch.
            populated = remote
            remote = work / "empty-http"
            git(work, "init", "-q", "-b", "blank", str(remote))
            blank = work / "http-blank"
            calls.clear()
            subprocess.run([app, "clone-public", url, blank], cwd=work, env=env,
                           check=True, timeout=45)
            assert [call[0] for call in calls] == ["GET"], calls
            assert not git(blank, "for-each-ref")
            assert not (blank / ".git/index").exists()
            remote = populated
            git(remote, "checkout", "--quiet", "main")
            git(checkout, "config", "remote.origin.url", "team:source")
            git(checkout, "config", f"url.{url}.insteadOf", "team:source")
            calls.clear()
            public("fetch", "origin_mismatch", url + "-other")
            assert not calls
            public("fetch-public", "up_to_date")
            assert [call[0] for call in calls] == ["GET"], calls
            assert (" of " + url + "\n").encode() in (checkout / ".git/FETCH_HEAD").read_bytes()
            git(checkout, "config", "remote.origin.url", url)
            git(checkout, "config", "--remove-section", f"url.{url}")
            git(checkout, "remote", "add", "upstream", url)
            git(checkout, "config", "branch.main.remote", "upstream")
            calls.clear()
            public("fetch-public", "origin_mismatch")
            assert not calls
            git(checkout, "update-ref", "refs/remotes/upstream/stale", original)
            git(checkout, "pack-refs", "--all")
            public("fetch-default", "up_to_date")
            assert git(checkout, "rev-parse", "upstream/main") == final
            assert not git(checkout, "branch", "-r", "--list", "upstream/stale")
            staged = commit(remote, "named")
            public("update", "pulled")
            assert git(checkout, "rev-parse", "HEAD") == staged
            assert git(checkout, "rev-parse", "upstream/main") == staged
            assert git(checkout, "rev-parse", "origin/main") == final
            assert (checkout / ".git/logs/refs/remotes/upstream/main").read_bytes().endswith(b"\tfetch upstream\n")
            assert not any(auth for _, _, auth in calls)
        finally:
            server.shutdown()
            thread.join()
    assert (checkout / "nested/data.bin").read_bytes() == image
    assert git(checkout, "rev-parse", "HEAD") == git(remote, "rev-parse", "HEAD")

    if sys.platform.startswith("linux") and shutil.which("openssl"):
        # Give only this process and its children the isolated test CA.
        sys.path.insert(0, str(ROOT / "tests/sdk"))
        from http_component import tls_peer
        context, ca = tls_peer(work)
        private = work / "private"
        expected = "Basic " + base64.b64encode(b"reader:fixture").decode("ascii")
        events = []

        class ProtectedPack(UploadPack):
            def serve_pack(self, advert):
                auth = self.headers.get("Authorization")
                events.append((self.command, auth is not None))
                if self.path.startswith("/move/"):
                    self.send_response(302)
                    self.send_header("Location", origin + "/private/info/refs")
                elif auth == expected and self.path.startswith("/private/"):
                    return super().serve_pack(advert)
                else:
                    self.send_response(401)
                    self.send_header("WWW-Authenticate", 'Basic realm="Git", charset="UTF-8"')
                self.send_header("Content-Length", "0")
                self.end_headers()

        with ThreadingHTTPServer(("127.0.0.1", 0), ProtectedPack) as server:
            server.socket = context.wrap_socket(server.socket, server_side=True)
            origin = f"https://127.0.0.1:{server.server_port}"
            protected_url = origin + "/private/repo.git"
            thread = Thread(target=server.serve_forever, kwargs={"poll_interval": 0.02})
            thread.start()
            try:
                def secure(*args, cwd=work, success=True):
                    events.clear()
                    result = subprocess.run([app, *args], cwd=cwd, text=True, timeout=45,
                                            env=dict(env, SSL_CERT_FILE=ca), capture_output=True)
                    assert (result.returncode == 0) == success, result.stderr
                    assert expected not in result.stderr and "reader:fixture" not in result.stderr
                    return result.stdout.strip()

                secure("clone-https", protected_url, private, origin)
                discovery = [("GET", False), ("GET", True)]
                assert events == discovery + [("POST", False), ("POST", True)], events
                assert git(private, "remote", "get-url", "origin") == protected_url
                assert git(private, "rev-parse", "HEAD") == staged
                latest = commit(remote, "private-tip")
                assert secure("fetch-https", protected_url, origin, cwd=private) == "behind"
                assert events == discovery + [("POST", False), ("POST", True)], events
                assert git(private, "rev-parse", "HEAD") == staged
                assert secure("update-https", protected_url, origin, cwd=private) == "pulled"
                assert events == discovery and git(private, "rev-parse", "HEAD") == latest
                refused = work / "refused"
                secure("clone-https", protected_url, refused, "https://example.test", success=False)
                assert not events
                secure("clone-public", protected_url, refused, success=False)
                assert events == [("GET", False)]
                secure("clone-https", origin + "/reject", refused, origin, success=False)
                assert events == discovery
                secure("clone-https", origin + "/move", refused, origin, success=False)
                assert events == [("GET", False)] and not refused.exists()
            finally:
                server.shutdown()
                thread.join()
    assert git(checkout, "rev-parse", "v1^{}") == old_tip
    assert git(checkout, "remote", "get-url", "origin") == url
    assert not git(checkout, "status", "--porcelain")
    git(checkout, "fsck", "--strict")

    # Let a real receive-pack validate the commands and object graph.
    # A report lost after publication must never cause a second POST.
    if sys.platform.startswith("linux"):
        sink = work / "receive.git"
        git(work, "init", "-q", "--bare", "-b", "main", str(sink))
        requests = []
        responses = []
        behavior = "ok"

        class ReceivePack(BaseHTTPRequestHandler):
            def receive(self, advert):
                requests.append((self.command, self.path, self.headers.get("Authorization")))
                command = ["git", "receive-pack", "--stateless-rpc"]
                body = b""
                if advert:
                    command.append("--advertise-refs")
                else:
                    body = self.rfile.read(int(self.headers["Content-Length"]))
                    if self.headers["Content-Type"] != "application/x-git-receive-pack-request":
                        self.send_error(400)
                        return
                answer = subprocess.check_output([*command, "."], input=body, env=env,
                                                 cwd=sink, timeout=30, stderr=subprocess.PIPE)
                if advert:
                    if behavior == "moved":
                        git(remote, "branch", "late")
                    answer = b"001f# service=git-receive-pack\n0000" + answer
                else:
                    responses.append(answer)
                    if behavior == "lost":
                        answer = answer[:-4]
                self.send_response(200)
                media = "advertisement" if advert else "result"
                self.send_header("Content-Type", "application/x-git-receive-pack-" + media)
                self.send_header("Content-Length", str(len(answer)))
                self.end_headers()
                self.wfile.write(answer)

            def do_GET(self):
                self.receive(True)

            def do_POST(self):
                self.receive(False)

            def log_message(self, *_):
                pass

        with ThreadingHTTPServer(("127.0.0.1", 0), ReceivePack) as server:
            target = f"http://127.0.0.1:{server.server_port}/copy.git"
            thread = Thread(target=server.serve_forever, kwargs={"poll_interval": 0.02})
            thread.start()
            try:
                def mirror(expected, action="ok", success=True):
                    nonlocal behavior
                    requests.clear()
                    responses.clear()
                    behavior = action
                    result = subprocess.run([app, "mirror", target], cwd=remote, env=env,
                                            text=True, capture_output=True, timeout=45)
                    assert (result.returncode == 0) == success, result.stderr
                    assert requests == [("GET", "/copy.git/info/refs?service=git-receive-pack", None)] + (
                        [("POST", "/copy.git/git-receive-pack", None)] if expected else []), requests
                    if success or action == "lost":
                        query = ("for-each-ref", "--format=%(refname) %(objectname)")
                        assert git(sink, *query) == git(remote, *query)
                        git(sink, "fsck", "--strict")

                mirror(True)
                mirror(False)
                git(sink, "branch", "obsolete")
                mirror(True)
                git(remote, "tag", "-d", "v1")
                git(remote, "branch", "feature")
                commit(remote, "next-tip")
                mirror(True)
                mirror(False, "moved", False)
                mirror(True, "lost", False)
                mirror(False)
                git(sink, "config", "receive.denyDeletes", "true")
                git(remote, "branch", "-D", "late")
                mirror(True, "ok", False)
                assert b"ng refs/heads/late" in responses[0]
                assert git(sink, "branch", "--list", "late")
            finally:
                server.shutdown()
                thread.join()

    git(work, "init", "-q", "-b", "main", str(upstream))
    base = commit(upstream, "base")
    git(work, "clone", "-q", str(upstream), str(clone))
    address = git(clone, "remote", "get-url", "origin")

    def probe(mode, expected, url=address):
        value = subprocess.check_output([app, mode, url], cwd=clone, env=env,
                                        text=True, timeout=30).strip()
        assert value == expected, (mode, value, expected)

    def paused(change, expected):
        # The driver flushes the fetched status before reading a line.
        # No sleeps or polling the filesystem to guess when to change it.
        with ThreadPoolExecutor(max_workers=1) as pool, subprocess.Popen(
                [app, "apply", address], cwd=clone, stdin=subprocess.PIPE,
                stdout=subprocess.PIPE, text=True, env=env) as process:
            try:
                status = pool.submit(process.stdout.readline).result(timeout=30)
                assert status == "behind\n", status
                change()
                output, _ = process.communicate("continue\n", timeout=30)
                assert process.returncode == 0, output
                if callable(expected):
                    assert expected(output.strip()), output
                else:
                    assert output.strip() == expected, (output, expected)
            finally:
                if process.poll() is None:
                    process.kill()

    def check_unmoved():
        assert git(clone, "rev-parse", "HEAD") == base
        assert not (clone / "next").exists()

    def report():
        expected = subprocess.check_output(
            ["git", "status", "--porcelain=v1", "-bz"], cwd=clone, env=env, timeout=30)
        rows = expected.split(b"\0")
        assert rows.pop() == b""
        header = rows.pop(0) + b"\0"
        records = [header]
        while rows:
            entry = rows.pop(0) + b"\0"
            if entry.startswith(b"R"):
                entry += rows.pop(0) + b"\0"
            records.append(records[-1] + entry)
        for limit in sorted({v for record in records for v in (len(record) - 1, len(record))}):
            wanted = max((r for r in records if len(r) <= limit), key=len, default=header)
            marker = b"short\0" if limit < len(expected) else b"all\0"
            actual = subprocess.check_output([app, "report", str(limit)], cwd=clone,
                                             env=env, timeout=30)
            assert actual == marker + wanted.replace(b"\xff", b"<invalid>"), (limit, actual, wanted)

    report()
    # Overlapping fetch rules keep the first mapping. An exclusion
    # overrides even an earlier positive match. Re-read on each report.
    normal = git(clone, "config", "remote.origin.fetch")
    # Ref mappings accumulate across levels. Do not retain a stale
    # remote object, or accept a bad later rule after the first match.
    user.write_bytes(b'[remote "origin"]\nfetch=+refs/heads/*:refs/remotes/extra/*\n')
    assert branch_line(clone) == "## main...extra/main [gone]"
    user.write_bytes(b'[remote "origin"]\nfetch=^refs/heads/main\n')
    assert branch_line(clone) == "## main"
    user.write_bytes(b'[remote "origin"]\npush=refs/heads/main:\n')
    assert branch_line(clone) == "## main"
    user.write_bytes(b'[remote "other"]\nfetch=invalid..name\n')
    assert branch_line(clone) == "## main...origin/main"
    user.write_bytes(b'[fetch]\nprune=invalid\n')
    assert branch_line(clone) == "## main"
    user.write_bytes(b'[fetch]\nprune=invalid\n[remote "origin"]\nprune=false\n')
    assert branch_line(clone) == "## main...origin/main"
    user.unlink()
    git(clone, "config", "remote.origin.fetch", "+refs/heads/m*n:refs/remotes/other/br*ch")
    git(clone, "config", "--add", "remote.origin.fetch", normal)
    assert branch_line(clone) == "## main...other/braich [gone]"
    git(clone, "config", "--add", "remote.origin.fetch", "^refs/heads/ma*")
    assert branch_line(clone) == "## main"
    git(clone, "config", "--replace-all", "remote.origin.fetch", "refs/heads/main")
    assert branch_line(clone) == "## main"
    git(clone, "config", "--replace-all", "remote.origin.fetch", normal)
    assert branch_line(clone) == "## main...origin/main"
    git(clone, "update-ref", "-d", "refs/remotes/origin/main")
    assert branch_line(clone) == "## main...origin/main [gone]"
    git(clone, "update-ref", "refs/remotes/origin/main", base)
    git(clone, "mv", "base", "renamed 雪")
    (clone / "untracked").write_bytes(b"added")
    if os.name == "posix" and sys.platform != "darwin":
        with open(os.path.join(os.fsencode(clone), b"\xff"), "wb") as stream:
            stream.write(b"bytes")
    report()
    git(clone, "config", "status.renames", "false")
    report()
    git(clone, "config", "--unset", "status.renames")
    git(clone, "config", "diff.renames", "false")
    report()
    git(clone, "config", "status.renames", "true")
    report()
    git(clone, "config", "--unset", "status.renames")
    git(clone, "config", "--unset", "diff.renames")
    git(clone, "reset", "--hard", "HEAD")
    git(clone, "clean", "-fd")

    # Exercise each unmerged stage mask and an undecodable original path.
    blob = git(clone, "rev-parse", "HEAD:base")
    entries = [(mask, f"conflict-{mask}".encode("ascii")) for mask in range(1, 8)]
    if os.name == "posix" and sys.platform != "darwin":
        entries.append((2, b"\xff"))
    payload = b"".join(f"100644 {blob} {stage}\t".encode("ascii") + name + b"\0"
                       for mask, name in entries for stage in range(1, 4)
                       if mask & (1 << (stage - 1)))
    subprocess.run(["git", "update-index", "-z", "--index-info"], cwd=clone, env=env,
                   input=payload, timeout=30, check=True)
    report()
    git(clone, "reset", "--hard", "HEAD")

    # A clean index is insufficient while a command is still running.
    for folder in ("rebase-merge", "rebase-apply"):
        marker = clone / ".git" / folder
        marker.mkdir()
        probe("status", "dirty")
        marker.rmdir()
    for name in ("MERGE_HEAD", "CHERRY_PICK_HEAD", "REVERT_HEAD", "BISECT_LOG"):
        marker = clone / ".git" / name
        marker.write_text(base + "\n", encoding="ascii")
        probe("status", "dirty")
        marker.unlink()

    probe("status", "ready")
    probe("status", "origin_mismatch", address + "/different")
    # Read-only status compares the fetch URL, including the longest
    # replacement from an include. The push destination is independent.
    original_config = (clone / ".git/config").read_bytes()
    overrides = work / "origin-settings"
    overrides.write_text('[url "short:"]\n insteadOf = local:\n'
                         '[url "chosen:"]\n insteadOf = local:group/\n'
                         '[url "push:"]\n pushInsteadOf = local:group/\n')
    try:
        git(clone, "config", "include.path", str(overrides))
        git(clone, "config", "remote.origin.url", "local:group/entry")
        git(clone, "config", "remote.origin.pushurl", "separate")
        probe("status", "ready", "chosen:entry")
        for other in ("local:group/entry", "short:group/entry", "separate", "push:entry"):
            probe("status", "origin_mismatch", other)
    finally:
        (clone / ".git/config").write_bytes(original_config)
    probe("fetch", "up_to_date")
    # A fetch with no transfers still publishes the selected branch.
    fetch_head = clone / ".git/FETCH_HEAD"
    assert fetch_head.read_bytes() == f"{base}\t\tbranch 'main' of {address}\n".encode()
    fetch_head.write_bytes(b"old result\n")
    probe("fetch", "up_to_date")
    assert git(clone, "rev-parse", "FETCH_HEAD") == base
    # Even an identical address cannot substitute for a pinned remote.
    git(clone, "remote", "add", "other", address)
    git(clone, "config", "branch.main.remote", "other")
    probe("fetch", "origin_mismatch")
    if sys.platform.startswith("linux"):
        git(clone, "update-ref", "refs/remotes/other/stale", base)
        git(clone, "update-ref", "refs/remotes/origin/keep", base)
        git(clone, "pack-refs", "--all")
        probe("fetch-default", "up_to_date")
        assert git(clone, "rev-parse", "other/main") == base
        assert git(clone, "rev-parse", "origin/keep") == base
        assert "other/stale" not in git(clone, "branch", "-r")
        assert (clone / ".git/logs/refs/remotes/other/main").read_bytes().endswith(b"\tfetch other\n")
        probe("fetch", "origin_mismatch")
        git(clone, "update-ref", "-d", "refs/remotes/origin/keep")
        git(clone, "config", "remote.other.url", "work:checkout")
        git(clone, "config", "url./unused/.insteadOf", "work:")
        git(clone, "config", f"url.{address}.insteadOf", "work:checkout")
        probe("fetch-default", "up_to_date")
        assert (" of " + address + "\n").encode() in (clone / ".git/FETCH_HEAD").read_bytes()
        git(clone, "config", "remote.other.url", address)
        git(clone, "config", "--remove-section", f"url.{address}")
        git(clone, "config", "--remove-section", "url./unused/")
    git(clone, "config", "branch.main.remote", "")
    probe("fetch", "no_upstream main")
    git(clone, "config", "branch.main.remote", "origin")
    git(clone, "remote", "remove", "other")
    # A valid loose-only repository need not have received a pack yet.
    first_pack = None
    if sys.platform.startswith("linux") and Path("/proc/self/fd").is_dir():
        first_pack = work / "first-pack"
        git(work, "clone", "-q", "--no-hardlinks", str(upstream), str(first_pack))
        (first_pack / ".git/objects/pack").rmdir()
    target = commit(upstream, "next")
    if first_pack is not None:
        status = subprocess.check_output([app, "fetch", address], cwd=first_pack, env=env,
                                         text=True, timeout=30).strip()
        assert status == "behind"
        assert git(first_pack, "rev-parse", "FETCH_HEAD") == target
        git(first_pack, "fsck", "--no-dangling")

    # Complete the object transfer, update two tracking branches, and
    # follow a new annotated tag. Keep an existing tag at its old ID.
    git(upstream, "branch", "incoming", target)
    git(upstream, "tag", "-a", "-m", "new version", "new-tag", target)
    git(upstream, "tag", "existing", target)
    git(clone, "tag", "existing", base)
    probe("fetch", "behind")
    assert git(clone, "rev-parse", "refs/remotes/origin/incoming") == target
    assert git(clone, "rev-parse", "refs/tags/existing") == base
    assert git(clone, "rev-parse", "refs/tags/new-tag") == git(upstream, "rev-parse", "refs/tags/new-tag")
    assert git(clone, "rev-parse", "FETCH_HEAD") == target
    assert "tag 'new-tag' of " in fetch_head.read_text()
    probe("fetch", "behind")
    assert "tag 'new-tag' of " not in fetch_head.read_text()
    assert git(clone, "reflog", "show", "-1", "--format=%gs", "origin/main") == "fetch origin"
    git(clone, "fsck", "--no-dangling")
    git(upstream, "branch", "-D", "incoming")
    check_unmoved()
    stale = "refs/remotes/origin/removed"
    git(clone, "update-ref", stale, base)
    # A loose update can shadow an older packed copy. Removing only
    # the loose file would expose the old value again.
    packed_copy = work / "prune-packed"
    shutil.copytree(clone, packed_copy)
    git(packed_copy, "pack-refs", "--all", "--prune")
    git(packed_copy, "update-ref", stale, target)
    status = subprocess.check_output([app, "fetch", address], cwd=packed_copy, env=env,
                                     text=True, timeout=30).strip()
    assert status == "behind"
    for stale_name in (stale, "refs/remotes/origin/incoming"):
        assert git(packed_copy, "for-each-ref", stale_name) == ""
        assert not (packed_copy / ".git/logs" / stale_name).exists()
    assert git(packed_copy, "rev-parse", "new-tag") == git(upstream, "rev-parse", "new-tag")
    assert git(packed_copy, "rev-parse", "existing") == base
    git(packed_copy, "fsck", "--no-dangling")
    probe("fetch", "behind")
    assert git(clone, "rev-parse", "FETCH_HEAD") == target
    assert git(clone, "for-each-ref", stale) == ""
    check_unmoved()

    local = clone / "untracked"
    paused(lambda: local.write_text("keep", encoding="ascii"), "dirty")
    check_unmoved()
    assert local.read_text() == "keep"
    local.unlink()

    paused(lambda: git(clone, "remote", "set-url", "origin", address + "/other"), "origin_mismatch")
    check_unmoved()
    git(clone, "remote", "set-url", "origin", address)
    paused(lambda: git(clone, "update-ref", "refs/remotes/origin/main", base),
           "error upstream changed during fetch")
    check_unmoved()
    paused(lambda: git(clone, "checkout", "-qb", "other"), "error branch changed during fetch")
    check_unmoved()
    git(clone, "checkout", "-q", "main")
    # Fail at each lock in turn. Only locks taken by this update can be
    # removed, including when the blocked reference is the last one.
    names = ("HEAD", "refs/heads/main", "refs/remotes/origin/main")
    locks = [clone / ".git" / (name + ".lock") for name in names]
    for name, lock in zip(names, locks):
        paused(lambda: lock.write_bytes(b"busy"), lambda s: s.startswith("error cannot lock " + name + ": "))
        assert lock.read_bytes() == b"busy"
        lock.unlink()
        assert not any(path.exists() for path in locks)
        check_unmoved()
    # A log path that cannot be prepared must stop before checkout. The
    # first log is already open when the second one fails.
    logs = clone / ".git/logs"
    head_log = logs / "HEAD"
    main_log = logs / "refs/heads/main"
    old_log = main_log.read_bytes()
    saved = logs / "saved-HEAD"

    def obstruct_log():
        head_log.rename(saved)
        head_log.mkdir()

    paused(obstruct_log, lambda s: s.startswith("error "))
    head_log.rmdir()
    saved.rename(head_log)
    assert old_log == main_log.read_bytes()
    assert not any(path.exists() for path in locks)
    check_unmoved()
    git(clone, "config", "user.name", "A. Author")
    git(clone, "config", "user.email", "author@example.test")
    paused(lambda: None, "pulled")
    record = main_log.read_bytes().splitlines()[-1]
    assert head_log.read_bytes().splitlines()[-1] == record
    assert record.startswith(f"{base} {target} A. Author <author@example.test> ".encode()), record
    assert record.endswith(b"\tRustV fast-forward"), record
    assert git(clone, "rev-parse", "main@{1}") == base
    assert not any(path.exists() for path in locks)

    # A linked checkout updates its own HEAD log and the common branch
    # log. A packed-only branch gets a loose override, even without logs.
    for mode in ("always", "false"):
        view = work / ("update-" + mode)
        label = "pending/" + mode
        git(clone, "worktree", "add", "-q", "-b", label, str(view), base)
        git(view, "branch", "--set-upstream-to=origin/main", label)
        git(view, "config", "core.logAllRefUpdates", mode)
        git(view, "pack-refs", "--all", "--prune")
        branch = clone / ".git/refs/heads" / label
        private = Path(git(view, "rev-parse", "--absolute-git-dir"))
        history = [private / "logs/HEAD", logs / "refs/heads" / label]
        before = [path.read_bytes() for path in history]
        assert not branch.exists()
        parent = head_log.read_bytes()
        result = subprocess.check_output([app, "apply", address], cwd=view, input="continue\n",
                                         text=True, env=env, timeout=30)
        assert result.splitlines() == ["behind", "pulled"], result
        assert branch.read_text(encoding="ascii") == target + "\n"
        assert git(view, "rev-parse", "HEAD") == target
        assert head_log.read_bytes() == parent
        for path, original in zip(history, before):
            updated = path.read_bytes()
            if mode == "false":
                assert updated == original
            else:
                assert updated.startswith(original)
                assert updated[len(original):].count(b"\n") == 1
                assert updated.endswith(b"\tRustV fast-forward\n")
        assert not (private / "HEAD.lock").exists()
        git(clone, "config", "--unset", "core.logAllRefUpdates")
        git(clone, "worktree", "remove", str(view))
        git(clone, "branch", "-D", label)
    git(clone, "config", "core.logAllRefUpdates", "true")
    assert git(clone, "rev-parse", "HEAD") == target
    assert (clone / "next").read_text() == "next"
    probe("update", "up_to_date")
    git(clone, "checkout", "-q", "--detach")
    probe("status", "detached")
    git(clone, "checkout", "-q", "other")
    probe("fetch", "no_upstream other")
    probe("update", "error other has no upstream")
    git(clone, "checkout", "-q", "main")
    commit(clone, "mine")
    probe("fetch", "ahead origin/main")
    probe("update", "ahead")
    commit(upstream, "theirs")
    probe("fetch", "diverged origin/main")
    probe("update", "diverged")
    report()
    assert not (clone / "theirs").exists()

    # Use a dedicated throwaway remote with both a stale branch and
    # an annotated tag. Git advertises the latter's peeled object too.
    backup = work / "mirror.git"
    git(work, "clone", "-q", "--bare", str(upstream), str(backup))
    git(backup, "branch", "obsolete")
    git(backup, "tag", "-a", "gone", "-m", "old")
    git(clone, "tag", "-a", "current", "-m", "current")
    for _ in range(2):
        subprocess.run([app, "mirror", backup.as_uri()], check=True, cwd=clone,
                       env=env, timeout=30)
        assert git(backup, "show-ref") == git(clone, "show-ref")

    # The mirror must retain the bare repository's own HEAD, independent
    # of the sender's checkout, and must never write fetch metadata.
    previous_head = (backup / "HEAD").read_bytes()
    git(backup, "branch", "old-tip")
    git(backup, "tag", "-a", "old-tag", "-m", "delete me")
    git(backup, "pack-refs", "--all", "--prune")
    git(clone, "update-ref", "refs/private/nested", git(clone, "rev-parse", "HEAD"))
    subprocess.run([app, "mirror", str(backup)], check=True, cwd=clone, env=env, timeout=30)
    assert (backup / "HEAD").read_bytes() == previous_head
    assert not (backup / "FETCH_HEAD").exists()
    assert git(backup, "show-ref") == git(clone, "show-ref")
    git(backup, "fsck", "--no-dangling")


for driver in sys.argv[1:] or [ROOT / "build/rustv2"]:
    with tempfile.TemporaryDirectory() as folder:
        work = Path(folder).resolve()
        binary = work / ("update.exe" if os.name == "nt" else "update")
        subprocess.run([driver, "build", ROOT / "tests/programs/storage/git_updates.rv", "-o", binary],
                       check=True, timeout=150)
        exercise(binary, work)
print("Git inspection, stale plans, fast-forward, ahead and divergent histories passed")
