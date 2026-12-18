# SPDX-License-Identifier: GPL-3.0-only
"""Run the loopback fixture and the published server with each SDK driver."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
from http.client import HTTPConnection
from pathlib import Path
import os
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


@contextmanager
def serve(binary):
    # A pipe cannot be selected on Windows. Read the startup line on a thread
    # so a missing URL also fails within a bounded time there.
    with subprocess.Popen([binary], stdout=subprocess.PIPE, text=True) as app, ThreadPoolExecutor(1) as reader:
        try:
            yield reader.submit(app.stdout.readline).result(timeout=20).strip()
            assert app.wait(timeout=8) == 0
        finally:
            if app.poll() is None:
                app.kill()
                app.wait()


def request(port, verb, path, status, payload):
    client = HTTPConnection("127.0.0.1", port, timeout=5)
    try:
        client.request(verb, path)
        response = client.getresponse()
        assert response.status == status, (verb, path, response.status)
        assert response.getheader("Cache-Control") == "no-store"
        assert response.read() == payload.encode(), (verb, path)
        return response.getheader("Content-Type")
    finally:
        client.close()


def check(compiler):
    with tempfile.TemporaryDirectory(prefix="local http ") as name:
        binary = Path(name) / ("site.exe" if os.name == "nt" else "site")
        source = Path(__file__).with_suffix(".rv").resolve()
        subprocess.run([compiler, "build", source, "-o", binary], timeout=120, check=True)
        with serve(binary) as line:
            port = int(line)
            request(port, "POST", "/", 405, "read-only listener")
            request(port, "HEAD", "/", 200, "")
            request(port, "GET", "/", 200, "<h1>Hello</h1>")
            request(port, "GET", "/query?label=one%20two", 200, "label=one%20two")
            request(port, "GET", "/absent", 404, "missing")
        print(f"{compiler.name} served and drained local requests")

        # The portable release includes sdk local_http. A full development
        # build can also use std http, which would hide a broken SDK example.
        example = ROOT / "examples/server.rv"
        subprocess.run([compiler, "build", "--sdk-only", example, "-o", binary], timeout=120, check=True)
        for verb, path, status, payload in [
            ("GET", "/", 200, "Hello from RustV!\n"),
            ("HEAD", "/", 200, ""),
            ("GET", "/missing", 404, "No such route\n"),
        ]:
            with serve(binary) as url:
                prefix = "http://127.0.0.1:"
                assert url.startswith(prefix) and url.endswith("/"), url
                port = int(url[len(prefix):-1])
                assert 0 < port <= 65535
                assert request(port, verb, path, status, payload) == "text/plain; charset=utf-8"
        print(f"{compiler.name} served the example greeting, HEAD and missing route and exited after each")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: python3 tests/local_http.py NATIVE_COMPILER [...]")
    for name in sys.argv[1:]:
        check(Path(name).resolve())
