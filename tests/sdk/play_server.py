# SPDX-License-Identifier: GPL-3.0-only
"""Check a live test preview in an installed SDK without a browser or Node."""
from base64 import b64decode
from http.client import HTTPConnection
import json
from pathlib import Path
import re
import subprocess
import tempfile
import time


def verify(driver):
    with tempfile.TemporaryDirectory(prefix="RustV live preview ") as tmp:
        work = Path(tmp)
        subprocess.run([driver, "new", "--lantern", "sky"], cwd=work, check=True, timeout=30)
        project = work / "sky"
        fixtures = project / "tests/fixtures"
        fixtures.mkdir(parents=True, exist_ok=True)
        fixture = fixtures / "title.txt"
        fixture.write_bytes(b"Sky")
        (fixtures / "pixels.bin").write_bytes(b"\x00\xff")
        (fixtures / "other.txt").write_bytes(b"unused")
        case = project / "tests/title.rv"
        case.write_text('''use std test as verify;
fn test_title() -> result<unit> {
    verify.equal(verify.fixture("title.txt")?, "Sky");
    verify.equal(verify.fixture_bytes("pixels.bin")?, hex"00ff");
    return ok(());
}
''', encoding="utf-8")
        log = work / "server.log"
        command = [driver, "play", "--tests", "--no-open", "--interval", "80", project]
        with log.open("wb") as output, subprocess.Popen(
            command, cwd=work, stdout=output, stderr=subprocess.STDOUT
        ) as server:
            try:
                deadline = time.monotonic() + 90
                while True:
                    lines = log.read_text(encoding="utf-8", errors="replace")
                    address = re.search(r"http://127\.0\.0\.1:(\d+)/", lines)
                    if address:
                        break
                    assert server.poll() is None and time.monotonic() < deadline, lines
                    time.sleep(0.05)

                def read(path):
                    client = HTTPConnection("127.0.0.1", int(address[1]), timeout=10)
                    try:
                        client.request("GET", path)
                        response = client.getresponse()
                        assert response.status == 200, (path, response.status)
                        return response.getheader("X-RustV-Tests"), response.read()
                    finally:
                        client.close()

                revision, status = read("/state")
                port = int(address[1])
                for path, method, headers, expected in (
                    ("/tests", "POST", {}, 403),
                    ("/player", "GET", {"Host": "localhost"}, 403),
                    ("/state", "GET", {"Origin": "https://example.invalid"}, 403),
                    ("/", "GET", {"Sec-Fetch-Site": "cross-site"}, 403),
                    ("/state?poll=1", "GET", {"Origin": f"http://127.0.0.1:{port}"}, 200),
                    ("/preview.html", "GET", {}, 404),
                ):
                    client = HTTPConnection("127.0.0.1", port, timeout=10)
                    try:
                        client.request(method, path, headers=headers)
                        response = client.getresponse()
                        payload = response.read()
                        assert response.status == expected, (path, response.status)
                        assert len(payload) == int(response.getheader("Content-Length"))
                        if expected == 403:
                            assert not payload
                        else:
                            assert response.getheader("Cross-Origin-Resource-Policy") == "same-origin"
                            assert response.getheader("Cache-Control") == "no-store"
                    finally:
                        client.close()
                assert revision and status == b"1\n", (revision, status)
                first, data = read("/tests")
                suite = json.loads(data)
                assert first == revision and suite["names"] == ["test_title"], suite
                files = {b64decode(k): b64decode(v) for k, v in suite["files"]}
                assert files == {
                    b"tests/title.rv": case.read_bytes(),
                    b"tests/fixtures/title.txt": b"Sky",
                    b"tests/fixtures/pixels.bin": b"\x00\xff",
                }
                player = read("/player")[1]
                assert b"function playerWorker(" in player and b"function playerProject(" in player
                fixture.write_bytes(b"Day")
                deadline = time.monotonic() + 20
                while True:
                    assert time.monotonic() < deadline, "fixture change was missed"
                    current, data = read("/tests")
                    if current != first and any(b64decode(v) == b"Day" for _, v in json.loads(data)["files"]):
                        break
                    time.sleep(0.05)
                assert read("/state")[1] == status, "fixture edit restarted the game"
            finally:
                server.terminate()
                server.wait(timeout=10)
    print(driver.name, "served isolated project tests and reloaded fixtures with the game running")


if __name__ == "__main__":
    import sys
    verify(Path(sys.argv[1]).resolve())
