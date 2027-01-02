# SPDX-License-Identifier: GPL-3.0-only
"""Drive the bundled Git transport directly, even on hosts using RustV smart HTTP."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading

BUILD = Path(__file__).resolve().parents[2] / "build"

def exercise(folder):
    # Share the exact same client ABI checks with the measured SDK.
    fixture = Path(__file__).resolve().parents[1] / "contracts/git_calls.rv"
    code = subprocess.check_output([BUILD / "rustv1", "project", "lower", fixture])
    deps = BUILD / "stdlib-deps"
    exe = folder / "driver"
    subprocess.run(["rustc", "--edition=2021", "-Dunsafe-op-in-unsafe-fn", "--extern", f"rustv_git={deps}/librustv_git.rlib",
                    "-L", deps, "-L", BUILD, "-", "-o", exe], input=code, check=True)
    env = {k: v for k, v in os.environ.items() if not k.lower().endswith("_proxy") and not k.startswith("GIT_")}
    env.update(HOME=str(folder), XDG_CONFIG_HOME=str(folder), GIT_CONFIG_NOSYSTEM="1",
               GIT_CONFIG_GLOBAL=os.devnull, GIT_TERMINAL_PROMPT="0")
    repo = folder / "source"
    repo.mkdir()

    def git(*args, body=b""):
        return subprocess.check_output(["git", *args], input=body, cwd=repo, env=env, timeout=20)

    git("init", "-q", "-b", "main")
    payload = bytes(range(256)) * 543
    (repo / "payload").write_bytes(payload)
    (repo / ".mailmap").write_bytes(b"Blob <new> Old <old>\nBlob fallback <old>\n")
    git("add", "payload", ".mailmap")
    git("-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "-qm", "fixture")
    calls = []

    class Upload(BaseHTTPRequestHandler):
        protocol_version = "HTTP/1.1"

        def log_message(self, *_):
            pass

        def reply(self, kind, data):
            calls.append((self.command, self.path))
            self.send_response(200)
            self.send_header("Content-Type", "application/x-git-upload-pack-" + kind)
            self.send_header("X-Empty", "")
            if mode == "chunks":
                self.send_header("Transfer-Encoding", "Chunked")
                self.end_headers()
                for offset in range(0, len(data), 37):
                    part = data[offset:offset + 37]
                    self.wfile.write(b'%x;extra="a;b"\r\n' % len(part) + part + b"\r\n")
                self.wfile.write(b"0\r\nTrace: complete\r\n\r\n")
            else:
                self.send_header("Content-Length", str(len(data)))
                if mode == "conflict":
                    self.send_header("Transfer-Encoding", "chunked")
                self.end_headers()
                self.wfile.write(data)

        def do_GET(self):
            refs = git("upload-pack", "--stateless-rpc", "--advertise-refs", ".")
            self.reply("advertisement", b"001e# service=git-upload-pack\n0000" + refs)

        def do_POST(self):
            raw = self.rfile.read(int(self.headers["Content-Length"]))
            self.reply("result", git("upload-pack", "--stateless-rpc", ".", body=raw))

    with ThreadingHTTPServer(("127.0.0.1", 0), Upload) as server:
        thread = threading.Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            address = f"http://127.0.0.1:{server.server_port}/example.git"
            discovery = ("GET", "/example.git/info/refs?service=git-upload-pack")
            for mode in ("fixed", "chunks", "conflict"):
                calls.clear()
                dest = folder / mode
                run = subprocess.run([exe, address, dest], env=env, capture_output=True, timeout=30)
                if mode == "conflict":
                    assert run.returncode == 1 and b"invalid Git HTTP response" in run.stderr, run
                    assert calls == [discovery], calls
                else:
                    assert run.returncode == 0, run.stderr
                    assert calls == [discovery, ("POST", "/example.git/git-upload-pack")], calls
                    assert (dest / "payload").read_bytes() == payload
        finally:
            server.shutdown()
            thread.join()


if __name__ == "__main__":
    if sys.platform == "win32":
        print("The Windows Git provider uses WinHTTP")
    else:
        with tempfile.TemporaryDirectory(dir=BUILD) as work:
            exercise(Path(work))
        print("Bundled Git allocators, pools, mailmaps, refspecs, configuration, signatures, dates, trailers, strings, path escapes, codecs, buffers, string lists, object names, newline and identity filters, lines, messages, vectors, similarity scores, pack deltas, compression windows, priority queues, stable sorting, index fields, path text, wildcards, pathspecs, regex captures, fixed and chunked clones, trailers and rejected framing passed")
