# SPDX-License-Identifier: GPL-3.0-only
"""Build and run the local server fixture with native SDK drivers."""

from http.client import HTTPConnection
from pathlib import Path
import os
import subprocess
import sys
import tempfile


def check(compiler):
    with tempfile.TemporaryDirectory(prefix="local http ") as name:
        binary = Path(name) / ("site.exe" if os.name == "nt" else "site")
        source = Path(__file__).with_suffix(".rv").resolve()
        subprocess.run([compiler, "build", source, "-o", binary], timeout=120, check=True)
        with subprocess.Popen([binary], stdout=subprocess.PIPE, text=True) as app:
            try:
                port = int(app.stdout.readline())
                for verb, url, status, payload in [
                    ("POST", "/", 405, "read-only listener"),
                    ("HEAD", "/", 200, ""),
                    ("GET", "/", 200, "<h1>Hello</h1>"),
                    ("GET", "/query?label=one%20two", 200, "label=one%20two"),
                    ("GET", "/absent", 404, "missing"),
                ]:
                    client = HTTPConnection("127.0.0.1", port, timeout=5)
                    try:
                        client.request(verb, url)
                        response = client.getresponse()
                        assert response.status == status
                        assert response.getheader("Cache-Control") == "no-store"
                        assert response.read() == payload.encode()
                    finally:
                        client.close()
                assert app.wait(timeout=8) == 0
            finally:
                if app.poll() is None:
                    app.kill()
                    app.wait()
        print(f"{compiler.name} served and drained local requests")


if __name__ == "__main__":
    if len(sys.argv) < 2:
        sys.exit("usage: python3 tests/local_http.py NATIVE_COMPILER [...]")
    for name in sys.argv[1:]:
        check(Path(name).resolve())
