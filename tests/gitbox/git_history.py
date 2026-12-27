# SPDX-License-Identifier: GPL-3.0-only
"""Exercise the read-only Git engine against local committed and edited files."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def check(driver, sdk):
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp).resolve()
        repo = work / "sample repository"
        env = dict(os.environ, HOME=tmp, GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull)

        def git(*args):
            subprocess.run(["git", "-C", repo, *args], env=env, check=True, timeout=15)

        repo.mkdir()
        git("init", "-q", "-b", "main")
        git("config", "user.name", "Test Author")
        git("config", "user.email", "author@example.test")
        (repo / "sub").mkdir()
        file = repo / "sub/a*[b].txt"
        file.write_text("first\n")
        (repo / "sub/axb.txt").write_text("other\n")
        (repo / "two\nlines").write_text("ordinary\nFirst word!\n")
        git("add", ".")
        git("commit", "-qm", "Initial tree")
        file.write_text("second\n")
        git("add", ".")
        git("commit", "-qm", "Change one file")
        git("tag", "v2")
        file.write_text("third\n")
        # An undefined required filter must be disabled for the read-only
        # engine to compare worktree bytes with the committed version.
        (repo / ".git/info/attributes").write_text("sub/* filter=fixture\n")
        git("config", "filter.fixture.required", "true")
        binary = work / "history"
        source = Path(__file__).resolve().parents[1] / "programs/gitbox/git_history.rv"
        subprocess.run([driver, "build", source, "-o", binary], check=True, timeout=120)
        subprocess.run([binary, sdk.resolve(), repo], cwd=work, env=env, check=True, timeout=120)
        print("Git history, literal paths, status, diffs and multiline grep names passed")


if __name__ == "__main__":
    check(Path(sys.argv[1]).resolve(), Path(sys.argv[2]))
