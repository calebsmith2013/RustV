"""Exercise standard APIs through a loopback HTTP endpoint and both compiler stages."""

from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import hashlib
from pathlib import Path
import os
import re
import subprocess
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[2]


class Catalog(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path.startswith("/delayed/"):
            time.sleep(0.12)
        target = None
        if self.path.startswith("/hops/"):
            remaining = int(self.path.rsplit("/", 1)[1])
            target = f"/hops/{remaining - 1}" if remaining > 1 else "/binary"
        elif self.path == "/credential":
            target = f"http://user:password@127.0.0.1:{self.server.server_port}/binary"
        elif self.path in {"/redirect", "/delayed/0", "/delayed/1"}:
            target = "/delayed/1" if self.path == "/delayed/0" else "/binary"
        if target is not None:
            self.send_response(302)
            self.send_header("Location", target)
            self.end_headers()
            return
        self.send_response(200)
        self.end_headers()
        self.wfile.write(b"\xff\x00a" if self.path == "/binary" else b'{"name":"sample","counts":[2,3]}')

    def log_message(self, *args):
        pass


with tempfile.TemporaryDirectory() as directory, ThreadingHTTPServer(
    ("127.0.0.1", 0), Catalog
) as server:
    work = Path(directory)
    (work / "rows.csv").write_bytes(b'"a,b",c\r\n')
    (work / "sample.xml").write_text("<sample><title/></sample>")
    alsa = work / "alsa.conf"
    alsa.write_text("pcm.!default { type null }\n")
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        for stage in ("rustv0", "rustv1"):
            binary = work / stage
            subprocess.run(
                [
                    ROOT / "build" / stage,
                    "build",
                    ROOT / "tests/programs/runtime/standard.rv",
                    "-o",
                    binary,
                ],
                check=True,
            )
            run = subprocess.run(
                [binary, f"http://127.0.0.1:{server.server_port}/"],
                cwd=work,
                capture_output=True,
                text=True,
                timeout=20,
                env={**os.environ, "ALSA_CONFIG_PATH": "./alsa.conf"},
            )
            assert run.returncode == 0 and run.stdout == "ok\n", run
            assert re.search(r"^DEBUG \[task=\d+\] worker ready$", run.stderr, re.M), run
            for level, message in (("WARN", "fallback"), ("ERROR", "sample"), ("INFO", "checked")):
                assert f"{level} [task=main] {message}" in run.stderr.splitlines(), run
            subprocess.run(
                [ROOT / "build" / stage, "build", ROOT / "tests/programs/text/regex_time.rv", "-o", binary],
                check=True,
            )
            assert subprocess.check_output([binary], text=True) == "ok\n"
            for case in ("programs/text/byte_runs.rv", "programs/text/byte_search.rv", "programs/math/integer_fields.rv", "programs/collections/map_views.rv", "programs/lantern/sparks.rv"):
                subprocess.run(
                    [ROOT / "build" / stage, "build", ROOT / "tests" / case, "-o", binary],
                    check=True,
                )
                subprocess.run([binary], check=True, timeout=10)
            subprocess.run(
                [ROOT / "build" / stage, "build", ROOT / "tests/programs/collections/ordered_search.rv", "-o", binary],
                check=True,
            )
            assert subprocess.check_output([binary], timeout=10) == b"a\nb\nc\nd\n8\n4\n6\n5\n"
            pattern = b"\xff\x00tag"
            data = b"a" * 65534 + pattern + pattern + b"b" * 70000 + b"\x80"
            sample = work / "binary"
            sample.write_bytes(data)
            subprocess.run(
                [ROOT / "build" / stage, "build", ROOT / "tests/programs/storage/stamped_read.rv", "-o", binary],
                check=True,
            )
            subprocess.run([binary, sample, hashlib.sha256(data).hexdigest()], check=True, timeout=10)
            if os.name == "posix":
                root = work / f"stamps-{stage}"
                root.mkdir()
                (root / "alias").symlink_to("sample")
                subprocess.run(
                    [ROOT / "build" / stage, "build", ROOT / "tests/programs/storage/file_stamp.rv", "-o", binary],
                    check=True,
                )
                subprocess.run([binary, root], check=True, timeout=10)
    finally:
        server.shutdown()
        thread.join()
