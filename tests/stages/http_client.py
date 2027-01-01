# SPDX-License-Identifier: GPL-3.0-only
"""Exercise pooled HTTP/1.1, streaming and cancellation against a local peer."""
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
from urllib.parse import urlsplit

from library_reference import run_reference
from module_examples import ROOT, STAGES, SUFFIX

sys.path.insert(0, str(ROOT / "tests/sdk"))
from http_component import fetch


class Service(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *args):
        pass

    def handle(self):
        self.replied = False
        try:
            super().handle()
        except ConnectionError:
            # Early close and deliberate timeouts can reset the connection.
            pass

    def reply(self, body, *, status=200, length=None, headers=()):
        # One handler serves a whole connection. A pool can choose another
        # idle socket between any two requests, even for sequential calls.
        if self.replied:
            self.server.reused.set()
        self.replied = True
        self.send_response(status)
        self.send_header("Content-Length", str(len(body) if length is None else length))
        for name, value in headers:
            self.send_header(name, value)
        self.end_headers()
        self.wfile.write(body)
        self.wfile.flush()

    def do_HEAD(self):
        self.reply(b"", length=800)

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("Content-Length", "0")))
        self.reply(body, status=201, headers=[("Content-Type", self.headers["Content-Type"])])

    def do_GET(self):
        path = urlsplit(self.path).path
        if path == "/echo":
            self.reply((self.path + " " + self.headers.get("X-Test", "")).encode())
        elif path == "/links":
            self.reply(b"", headers=[
                ("Link", '<wrong>; title="a; rel=next; b", <prev>; REL=prev'),
                ("Link", r'<target,a;b>; title="a, \"quote\""; ReL="last NEXT"'),
            ])
        elif path == "/redirect":
            self.reply(b"", status=302, headers=[("Location", "/never")])
        elif path == "/go":
            self.reply(b"skip", status=307, headers=[("Location", "echo?on=1#hidden")])
        elif path == "/loop":
            self.reply(b"", status=302, headers=[("Location", "/loop")])
        elif path == "/until-close":
            self.close_connection = True
            self.wfile.write(b"HTTP/1.0 200 OK\r\n\r\nuntil close")
        elif path == "/info":
            for wire in (b"HTTP/1.1 103 Early Hints\r\nX-Hint: yes\r\n\r\nHTTP/1.1 20",
                         b"0 OK\r\nX-Opt: \xff\r\nX-Opt: second\r\nContent-Length: 4\r\n\r",
                         b"\nbody"):
                self.wfile.write(wire)
        elif path == "/ambiguous":
            self.close_connection = True
            self.wfile.write(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n"
                             b"Transfer-Encoding: chunked\r\n\r\n0\r\n\r\n")
        elif path == "/empty":
            self.wfile.write(b"HTTP/1.1 204 No Content\r\n\r\n")
        elif path == "/closed":
            self.reply(b"done")
            self.close_connection = True
        elif path == "/retry":
            if not self.server.retried.is_set():
                self.server.retried.set()
                self.reply(b"", status=503, length=65536)
                self.close_connection = True
            else:
                self.reply(b"ok")
        elif path == "/bad-json":
            self.reply(b'{"label":"milk","quantity":"no"}')
        elif path == "/chunked":
            self.send_response(206)
            self.send_header("Transfer-Encoding", "chunked")
            self.send_header("X-Part", "first")
            self.send_header("X-Part", "second")
            self.end_headers()
            self.wfile.write(b"4\r\n\x00\xff\x23\xc3\r\n1\r\n\xa9\r\n0\r\n\r\n")
        elif path == "/truncated":
            self.reply(b"bad", length=10)
            self.close_connection = True
        elif path == "/gated":
            self.reply(b"first ", length=12)
            if self.server.release.wait(12):
                self.wfile.write(b"second")
        elif path == "/release":
            self.server.release.set()
            self.reply(b"ok")
        elif path == "/park":
            self.reply(b"", length=2)
            self.server.finish.wait(12)
            self.wfile.write(b"ok")
        elif path == "/slow":
            self.server.finish.wait(12)
            self.reply(b"ok")
        else:
            self.reply(b"unknown request", status=404)


@contextmanager
def peer(*, check_reuse=False):
    with ThreadingHTTPServer(("127.0.0.1", 0), Service) as server:
        server.reused = threading.Event()
        server.retried = threading.Event()
        server.release = threading.Event()
        server.finish = threading.Event()
        thread = threading.Thread(target=server.serve_forever, args=(0.05,), daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}"
            if check_reuse:
                assert server.reused.is_set(), "no HTTP connection handled two requests"
        finally:
            server.release.set()
            server.finish.set()
            server.shutdown()
            thread.join()


def check_component(work):
    """Check the HTTP source against the public surface of a separate SDK crate."""
    base = ROOT / "build"
    deps = base / "stdlib-deps"
    subprocess.run([
        "rustc", "--edition=2021", "--crate-type=rlib", "--crate-name=rustv_http",
        "--cfg", "rustv_http_component", "--emit=metadata", "-L", base, "-L", deps,
        "--extern", f"rustv_modules={base / 'librustv_modules.rlib'}",
        "--extern", f"rustv_std={base / 'librustv_std.rlib'}",
        "--extern", f"rustv_tls={deps / 'librustv_tls.rlib'}",
        base / "http_component.rs", "--out-dir", work,
    ], env=dict(os.environ, RUSTV_CORE_DIR=str(base)), check=True, timeout=180)


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    # Installed SDK checks pass a single driver. Their optional client was
    # already compiled by tools/build_http_component.py in the portable tree.
    if len(STAGES) == 3:
        check_component(work)
    app = work / ("client" + SUFFIX)
    for driver in STAGES:
        subprocess.run([driver, "build", ROOT / "tests/programs/network/http_client.rv", "-o", app],
                       cwd=work, timeout=180, check=True)
        with peer(check_reuse=True) as base:
            # Keep a portable default and let stack regression runs stress
            # the worker without changing compiler or SDK thread settings.
            stack_kib = int(os.environ.get("RUSTV_TEST_HTTP_STACK_KIB", "256"))
            env = dict(os.environ, RUST_MIN_STACK=str(stack_kib * 1024))
            output = subprocess.check_output([app, base], encoding="utf-8", timeout=30, env=env)
            assert output == "client\n", (driver, output)
    if len(STAGES) == 3:
        # Run the same download and process-local CA checks as the installed component.
        fetch(STAGES[-1], work)
    with peer() as base:
        run_reference(STAGES[-1], work, "http", {
            "Reuse a client": "/echo?q=a+b sample\nx=a+b&x=2\n",
            "Exchange typed JSON": "milk 7\n",
            "Read a binary response": "206\nfirst\n2\n5\n",
        }, args=[base])
print("HTTP connection reuse, request bodies, streaming, limits, cancellation and examples passed")
