# SPDX-License-Identifier: GPL-3.0-only
"""Compare an incremental frontend process with independent cold checks."""
import json
import os
from pathlib import Path
import subprocess
from queue import Queue
from threading import Thread
from tempfile import TemporaryDirectory

from module_examples import STAGES


def frame(data):
    return f"Content-Length: {len(data)}\r\n\r\n".encode() + data


def exercise(driver, root):
    env = dict(os.environ, PATH="")
    app = root / "main.rv"
    lib = root / "lib.rv"
    other = root / "other.rv"
    asset = root / "message.txt"
    source = """use local prices as p;
fn first() -> int { p.Price(3).total() }
fn second() -> int { p.rate() }
fn main() { print(f"🦊 {first() + second()}"); }
"""
    library = """module prices;
pub struct Price(int amount);
pub trait Priced {
    fn base(self) -> int;
    fn total(self) -> int { if self.base() > 0 { self.base() } else { 0 } }
}
impl Priced for Price { fn base(self) -> int { self.amount } }
pub fn rate(int n = if true { 1 } else { 4 }) -> int { n }
"""
    proc = subprocess.Popen([driver, "lsp", "--check-stream"], cwd=root, env=env,
                            stdin=subprocess.PIPE, stdout=subprocess.PIPE)

    def check(main=source, module=library, *, extra=None, reuse=None, error=None):
        files = {lib: module, app: main}
        if extra:
            files[other] = extra
        for path, text in files.items():
            path.write_text(text, encoding="utf-8")
        cold = subprocess.run([driver, "check", "--fast", "--lib", *files], cwd=root, env=env,
                              capture_output=True, text=True, timeout=15)
        data = json.dumps([[str(path), text] for path, text in files.items()], ensure_ascii=False).encode()
        proc.stdin.write(frame(data))
        proc.stdin.flush()
        line = proc.stdout.readline()
        assert line.startswith(b"Content-Length: "), (line, proc.poll())
        assert proc.stdout.readline() == b"\r\n"
        reply = json.loads(proc.stdout.read(int(line.split(b":")[1])))
        assert cold.stderr.removeprefix("rustv: ").rstrip() == reply["errors"].rstrip(), (cold, reply)
        structured = subprocess.run([driver, "check", "--fast", "--json", "--lib", *files],
                                    cwd=root, env=env, capture_output=True, text=True, timeout=15)
        assert structured.returncode == cold.returncode and not structured.stderr, structured
        assert json.loads(structured.stdout)["diagnostics"] == reply["diagnostics"], (structured, reply)
        if error:
            assert cold.returncode and error in reply["errors"], reply
        else:
            assert cold.returncode == 0 and not reply["errors"], reply
        if reuse is not None:
            assert reply["reused"] == reuse, (reuse, reply)

    try:
        check(reuse=0)
        check(reuse=6)
        check(source.replace("p.Price(3).total()", ""), reuse=5, error="finish without a value")
        check(reuse=6)
        check(source.replace("3", "99"), reuse=5)
        check(source.replace("3", '"wrong"'), reuse=5, error="expected `int`")
        check(source.replace("3", "99"), reuse=6)
        check(source.replace("3", "99").replace("p.rate()", 'p.rate("🦊")'), reuse=5, error="expected `int`")
        check(source.replace("3", "99").replace("p.rate()", "p.rate(33)"), reuse=5)
        check(source, library.replace("self.amount", "self.amount + 3"), reuse=3)
        check(module=library.replace("-> int { n }", '-> text { "rate" }'), reuse=2, error="expected `int`")
        check(module=library.replace("1 } else", "9 } else"), reuse=2)
        check(module=library.replace("pub fn rate", "fn rate"), reuse=3, error="private")
        check(module=library.replace("pub struct Price(int", "pub struct Price(text"), reuse=0, error="expected")
        check(module=library.replace("pub fn rate", "pub fn price"), reuse=3, error="rate")
        check(source[:-2], error="end")
        check(source + '"open', error="unterminated")
        check(reuse=3)
        check(extra="fn third() -> int { first() }", reuse=0)
        check(extra="fn third() -> int { 17 }", reuse=6)
        check(reuse=0)
        # An unchanged source can have a changed external input.
        embedded = source + 'fn read() -> text { embed_text("message.txt") }'
        asset.write_text("OK")
        check(embedded, reuse=6)
        asset.write_bytes(b"\xff")
        check(embedded, reuse=6, error="UTF-8")
        asset.unlink()
        check(embedded, reuse=6, error="cannot embed")
        asset.write_text("repaired")
        check(embedded, reuse=6)
        # A changed signature invalidates transitive callers, including
        # recursive groups, references stored as values and interpolation.
        branches = """fn leaf(int n) -> int { n }
fn left(int n) -> int { if n == 0 { leaf(n) } else { right(n - 1) } }
fn right(int n) -> int { left(n) }
fn display() -> text { f"{right(0)}" }
fn saved() -> int { let f: fn(int) -> int = leaf; f(1) }
fn stable() -> int { 14 }
fn main() { print(display()); }
"""
        check(branches, reuse=0)
        check(branches.replace("leaf(int n)", "leaf(int n = 0)"), reuse=4)
        check(branches.replace("leaf(int n) -> int { n }", 'leaf(int n) -> text { "a" }'),
              reuse=4, error="int")
        check(branches, reuse=4)
        # A declaration inserted before another body shifts both its
        # token and byte offsets. The old body is still reusable by name.
        check("fn extra() {}\n" + branches, reuse=10)
        check(branches.replace("14", "false"), reuse=9, error="int")
        check(branches, reuse=10)
        # No ordinary name lookup in an interpolated token can be dropped.
        template = 'fn line() -> text { f"{leaf(2)}" }\n'
        check(template + branches, reuse=10)
        check(template + branches.replace('leaf(int n)', 'leaf(int n = 4)'), reuse=4)
        check(template + branches.replace('leaf(int n) -> int { n }', 'leaf(text n) -> int { 1 }'),
              reuse=4, error="text")
        proc.stdin.close()
        assert proc.wait(timeout=10) == 0
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
    for packet in (frame(b'[]'), frame(b'[["relative.rv",""]]'), b"Content-Length: 67108865\r\n\r\n"):
        run = subprocess.run([driver, "lsp", "--check-stream"], cwd=root, env=env,
                             input=packet, capture_output=True, timeout=10)
        assert run.returncode and b"rustv: " in run.stderr and b"panic" not in run.stderr, run
    lib.write_text(library, encoding="utf-8")
    app.write_text(source, encoding="utf-8")
    for args, ok in [(["check", "--fast", app, lib], True), (["--lib", "--fast", lib], True),
                     (["--fast", lib], False), (["--fast", "--incremental-dir", "cache", app], False),
                     (["build", "--fast", app], False), (["--fast", "--fast", app], False)]:
        run = subprocess.run([driver, "watch", *args, "--once"], env=env, cwd=root,
                             text=True, capture_output=True, timeout=15)
        assert (run.returncode == 0) == ok, run

    watch = subprocess.Popen([driver, "watch", "--fast", "--interval", "50", app, lib],
                             cwd=root, env=env, text=True, stdout=subprocess.PIPE, stderr=subprocess.STDOUT)
    lines = Queue()

    def read():
        for line in watch.stdout:
            lines.put(line)
        lines.put(None)

    def wait(marker):
        while True:
            line = lines.get(timeout=20)
            assert line, watch.poll()
            if marker in line:
                return

    Thread(target=read, daemon=True).start()
    try:
        wait("Passed")
        for edited, outcome in [(source.replace("3", "true"), "Failed"), (source, "Passed")]:
            tmp = app.with_suffix(".tmp")
            tmp.write_text(edited, encoding="utf-8")
            tmp.replace(app)
            if outcome == "Failed":
                wait("expected `int`, found `bool`")
            wait(outcome)
    finally:
        watch.terminate()
        watch.wait(timeout=10)


with TemporaryDirectory(prefix="RustV edit session ") as folder:
    for driver in STAGES:
        exercise(driver, Path(folder).resolve())
print("Incremental checks match cold diagnostics through edits, recovery, API and asset changes")
