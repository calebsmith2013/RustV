"""A checkout may change after Gitbox announces a pending fast-forward."""
from contextlib import ExitStack
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import select
import subprocess
import sys
import tempfile
import threading


class QuietHTTP(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def check(driver, sdk, lfs):
    with tempfile.TemporaryDirectory() as tmp, ExitStack() as cleanup:
        root = Path(tmp)
        src, checkout = root / "source", root / "checkout"
        env = dict(os.environ, HOME=tmp, GIT_CONFIG_NOSYSTEM="1")

        def git(path, *args):
            return subprocess.check_output(["git", "-C", path, *args], env=env, text=True).strip()

        git(root, "init", "-qb", "main", src)
        git(src, "config", "user.name", "Fixture")
        git(src, "config", "user.email", "test@example.org")
        (src / "data").write_text("one")
        git(src, "add", "data")
        git(src, "commit", "-qm", "initial")
        before = git(src, "rev-parse", "HEAD")
        remote = str(src)
        if lfs:
            # The SDK checkout sandbox fetches the test repository over HTTP.
            # Its worktree checks use the same Git LFS filters as a normal sync.
            git(src, "update-server-info")
            http = cleanup.enter_context(ThreadingHTTPServer(
                ("127.0.0.1", 0), partial(QuietHTTP, directory=src / ".git")))
            threading.Thread(target=http.serve_forever, daemon=True).start()
            cleanup.callback(http.shutdown)
            remote = f"http://127.0.0.1:{http.server_port}"
        git(root, "clone", "-q", "--no-local", remote, checkout)
        (src / "data").write_text("two")
        git(src, "commit", "-qam", "change")
        after = git(src, "rev-parse", "HEAD")

        main = root / "test.rv"
        if lfs:
            git(src, "update-server-info")
            update = '''use std lfs;
use std text;
fn update() -> result<text> {
    let expected = path_text(args()[1])?;
    let fetched = lfs.checkout_step(sdk_path(), args()[0], "fetch", expected)?;
    if !text.starts_with(fetched,"behind ") { return err(fetched); }
    let resume = io.prompt_line("fetched\\n")?;
    return lfs.checkout_step(sdk_path(), args()[0], fetched, expected);
}
'''
        else:
            update = '''use std git;
fn update() -> result<text> {
    let fetched = git.fetch_update(git.open(args()[0])?)?;
    if fetched.status != "behind" { return err(fetched.status); }
    let resume = io.prompt_line("fetched\\n")?;
    return git.apply_update(fetched);
}
'''
        main.write_text("use std io;\n" + update + '''fn main() -> int {
    match update() {
        ok(status) { print(status); return 0; }
        err(reason) { stderr(reason); return 1; }
    }
}
''')
        app = root / "update"
        subprocess.run([driver, "build", main, "-o", app], check=True, env=env)
        if lfs:
            env["RUSTV_SDK"] = str(sdk)
        for change in ("edit", "switch", "tracking", "none"):
            git(checkout, "checkout", "-q", "main")
            git(checkout, "reset", "--hard", before)
            with subprocess.Popen([app, checkout, remote], env=env, stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) as process:
                try:
                    assert select.select([process.stdout], [], [], 15)[0]
                    progress = process.stdout.readline()
                    assert progress == "fetched\n", (progress, process.stderr.read() if not progress else "")
                    if change == "edit":
                        (checkout / "data").write_text("user edit")
                    elif change == "switch":
                        # The replacement branch tracks the same upstream and has
                        # the same HEAD, so only the branch name distinguishes it.
                        git(checkout, "checkout", "-qb", "other")
                        git(checkout, "branch", "-u", "origin/main", "other")
                    elif change == "tracking":
                        git(checkout, "update-ref", "refs/remotes/origin/main", before)
                    out, err = process.communicate("\n", timeout=10)
                finally:
                    if process.poll() is None:
                        process.kill()
            if change == "none":
                assert process.returncode == 0 and out == "pulled\n" and not err
                assert git(checkout, "rev-parse", "HEAD") == after
            else:
                assert git(checkout, "rev-parse", "HEAD") == before
                if change == "edit":
                    assert process.returncode == 0 and out == "dirty\n"
                    assert (checkout / "data").read_text() == "user edit"
                elif lfs:
                    assert process.returncode and "SDK Git LFS" in err, err
                else:
                    assert process.returncode and "changed during fetch" in err, err


driver = Path(sys.argv[1]).resolve()
check(driver, None, False)
if len(sys.argv) > 2:
    check(driver, Path(sys.argv[2]).resolve(), True)
