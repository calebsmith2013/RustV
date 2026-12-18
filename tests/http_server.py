# SPDX-License-Identifier: GPL-3.0-only
"""Serve a finite number of connections from each compiler on loopback."""
import concurrent.futures
import http.client
from pathlib import Path
import selectors
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def check(binary, example=None):
    server = subprocess.Popen([binary], stdout=subprocess.PIPE, text=True)
    try:
        with selectors.DefaultSelector() as poll:
            poll.register(server.stdout, selectors.EVENT_READ)
            assert poll.select(25), "server did not report its bound address"
        address = server.stdout.readline().strip()
        if example is not None:
            assert address.startswith("http://127.0.0.1:") and address.endswith("/"), address
            address = address[len("http://"):-1]
        assert address.startswith("127.0.0.1:"), address

        def request(method, path, data=None, headers=None, chunked=False):
            client = http.client.HTTPConnection(address, timeout=20)
            try:
                client.request(method, path, body=data, headers=headers or {}, encode_chunked=chunked)
                reply = client.getresponse()
                return reply.status, dict(reply.getheaders()), reply.read()
            finally:
                client.close()

        if example is not None:
            path, expected, message = example
            status, headers, body = request("GET", path)
            assert (status, body) == (expected, message)
            assert headers["content-type"] == "text/plain; charset=utf-8"
            assert server.wait(timeout=20) == 0
            return

        status, headers, body = request("GET", "/redirect")
        assert (status, headers.get("location"), body) == (302, "/hello", b"")
        status, headers, body = request("GET", "/hello?name=%C3%A9")
        assert (status, body) == (200, b"hello name=%C3%A9")
        assert headers["content-type"] == "text/plain; charset=utf-8"
        assert request("HEAD", "/hello")[2] == b""
        binary = b"\x00hello\xff\n"
        status, headers, body = request("POST", "/echo", binary, {"X-Name": "test"})
        assert (status, headers.get("x-name"), body) == (201, "test", binary)
        assert headers["content-type"] == "application/octet-stream"
        assert request("POST", "/echo", b"123456789")[0] == 413
        assert request("POST", "/echo", [b"123456", b"789"], chunked=True)[0] == 413
        assert request("GET", "/failure")[::2] == (500, b"")
        assert request("GET", "/missing")[::2] == (404, b"")
        with concurrent.futures.ThreadPoolExecutor(max_workers=2) as pool:
            pending = [pool.submit(request, "GET", path) for path in ["/wait", "/hello"]]
            assert [r.result()[0] for r in pending] == [404, 200]
        assert server.wait(timeout=20) == 0
    finally:
        if server.poll() is None:
            server.kill()
        server.wait()
        server.stdout.close()


def main():
    drivers = [Path(p).resolve() for p in sys.argv[1:]] or [ROOT/'build'/f'rustv{s}' for s in (0, 1)]
    with tempfile.TemporaryDirectory() as directory:
        for compiler in drivers:
            binary = Path(directory)/"http-server"
            subprocess.run([compiler, "build", ROOT/"tests/http_server.rv", "-o", binary], check=True)
            check(binary)
            subprocess.run([compiler, "build", ROOT/"examples/server.rv", "-o", binary], check=True)
            check(binary, ("/", 200, b"Hello from RustV!\n"))
            check(binary, ("/missing", 404, b"No such route\n"))
            print(f"{compiler.name} HTTP server and single-connection example checked", flush=True)


if __name__ == "__main__":
    main()
