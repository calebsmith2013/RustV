# SPDX-License-Identifier: GPL-3.0-only
"""Serve a finite number of connections from each compiler on loopback."""
import concurrent.futures
import http.client
import os
from pathlib import Path
import selectors
import socket
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]


def wire_cases(address):
    host, port = address.rsplit(":", 1)

    def exchange(message, code, body=b"", *, after_continue=None, version=b"HTTP/1.1", head=False):
        with socket.create_connection((host, int(port)), timeout=10) as peer, peer.makefile("rb") as source:
            peer.sendall(message)
            if after_continue is not None:
                assert source.readline() == b"HTTP/1.1 100 Continue\r\n"
                assert source.readline() == b"\r\n"
                peer.sendall(after_continue)
            status = source.readline().split()
            assert status[:2] == [version, str(code).encode()], (message[:100], status)
            headers = {}
            while True:
                line = source.readline()
                if line == b"\r\n":
                    break
                name, value = line.split(b":", 1)
                key = name.lower()
                assert key not in headers, line
                headers[key] = value.strip()
            assert headers[b"connection"].lower() == b"close"
            assert headers[b"date"].endswith(b" GMT")
            assert int(headers[b"content-length"]) == len(body)
            actual = source.read()
            assert actual == (b"" if head else body), (code, actual)
            return headers

    echo = b"POST /echo HTTP/1.1\r\nHost: localhost\r\nX-Name: a\r\n"
    normal = b"GET /hello HTTP/1.1\r\nHost: localhost\r\n"
    data = b"\0\xffhello!"
    headers = exchange(echo + b"Content-Length: 8\r\nExpect: 100-Continue\r\n\r\n", 201, data,
                       after_continue=data)
    assert headers[b"x-name"] == b"a"
    exchange(echo + b"Transfer-Encoding: chunked\r\n\r\n3;part=1\r\nabc\r\n2\r\nde\r\n0\r\nX-End: yes\r\n\r\n",
             201, b"abcde")
    exchange(echo + b"Content-Length: 9\r\nExpect: 100-continue\r\n\r\n", 413)
    exchange(echo + b"Expect: other\r\n\r\n", 417)
    exchange(echo + b"Content-Length: 1\r\nContent-Length: 1\r\n\r\nx", 400)
    exchange(echo + b"Content-Length: 0\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n", 400)
    exchange(echo + b"Transfer-Encoding: chunked\r\n\r\n0\r\nContent-Length: 1\r\n\r\n", 400)
    exchange(echo + b"Transfer-Encoding: chunked\r\n\r\nx\r\n", 400)
    exchange(echo + b"Content-Length: 18446744073709551616\r\n\r\n", 413)
    exchange(normal + b"Host: localhost\r\n\r\n", 400)
    exchange(normal + b"X-Test: " + b"h" * 8192 + b"\r\n\r\n", 431)
    exchange(b"GET /hello HTTP/1.1\r\n\r\n", 400)
    exchange(b"GET /hello HTTP/1.0\r\n\r\n", 200, b"hello ", version=b"HTTP/1.0")
    exchange(b"POST /echo HTTP/1.0\r\nTransfer-Encoding: chunked\r\n\r\n", 400, version=b"HTTP/1.0")
    exchange(b"HEAD /hello HTTP/1.1\r\nHost: localhost\r\n\r\n", 200, b"hello ", head=True)
    headers = exchange(b"GET /headers HTTP/1.1\r\nHost: localhost\r\n\r\n", 200, b"ok")
    assert headers[b"x-test"] == b"second" and headers[b"content-type"] == b"text/custom"


def check(binary):
    # Exercise nested client calls with a small worker stack. Keep the
    # compiler and other test processes at their usual settings.
    env = dict(os.environ, RUST_MIN_STACK=str(256 * 1024))
    server = subprocess.Popen([binary], stdout=subprocess.PIPE, text=True, env=env)
    try:
        with selectors.DefaultSelector() as poll:
            poll.register(server.stdout, selectors.EVENT_READ)
            assert poll.select(25), "server did not report its bound address"
        address = server.stdout.readline().strip()
        assert address.startswith("127.0.0.1:"), address

        def request(method, path, data=None, headers=None, chunked=False):
            client = http.client.HTTPConnection(address, timeout=20)
            try:
                client.request(method, path, body=data, headers=headers or {}, encode_chunked=chunked)
                reply = client.getresponse()
                return reply.status, dict(reply.getheaders()), reply.read()
            finally:
                client.close()

        assert request("GET", "/relay")[::2] == (200, b"n=a+b")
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
        wire_cases(address)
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
            subprocess.run([compiler, "build", ROOT/"tests/programs/network/http_server.rv", "-o", binary], check=True)
            check(binary)
            print(f"{compiler.name} HTTP server checked on 28 loopback connections", flush=True)


if __name__ == "__main__":
    main()
