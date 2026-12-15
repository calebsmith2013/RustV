# SPDX-License-Identifier: GPL-3.0-only
"""Exercise pooled HTTP/1.1, streaming and cancellation against a local peer."""
from contextlib import contextmanager
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import subprocess
import tempfile
import threading
from urllib.parse import urlsplit

from library_reference import run_reference
from module_examples import ROOT, STAGES, SUFFIX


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
        elif path == "/redirect":
            self.reply(b"", status=302, headers=[("Location", "/never")])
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


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    app = work / ("client" + SUFFIX)
    for driver in STAGES:
        subprocess.run([driver, "build", ROOT / "tests/http_client.rv", "-o", app],
                       cwd=work, timeout=180, check=True)
        with peer(check_reuse=True) as base:
            output = subprocess.check_output([app, base], encoding="utf-8", timeout=30)
            assert output == "client\n", (driver, output)
    with peer() as base:
        run_reference(STAGES[-1], work, "http", {
            "Reuse a client": "/echo?q=a+b sample\nx=a+b&x=2\n",
            "Exchange typed JSON": "milk 7\n",
            "Read a binary response": "206\nfirst\n2\n5\n",
        }, args=[base])
print("HTTP connection reuse, request bodies, streaming, limits, cancellation and examples passed")
