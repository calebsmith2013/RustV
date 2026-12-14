"""Exercise both ends of every transport without contacting an external server."""
from pathlib import Path
import os
import re
import shutil
import socket
import ssl
import subprocess
import sys
import tempfile
from concurrent.futures import ThreadPoolExecutor

ROOT = Path(__file__).resolve().parents[1]
stages = sys.argv[1:] or [ROOT / "build" / f"rustv{i}" for i in range(3)]


def untrusted_certificate(work, app):
    if not shutil.which("openssl"):
        print("OpenSSL CLI unavailable, skipped the self-signed certificate fixture")
        return
    cert, key = work / "localhost.pem", work / "key.pem"
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                    "-subj", "/CN=localhost", "-addext", "subjectAltName=IP:127.0.0.1",
                    "-keyout", key, "-out", cert], check=True, capture_output=True, timeout=30)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, key)

    def accept(listener):
        with listener.accept()[0] as conn:
            conn.settimeout(10)
            try:
                with context.wrap_socket(conn, server_side=True):
                    raise AssertionError("unexpectedly completed the untrusted handshake")
            except (ssl.SSLError, ConnectionResetError):
                pass

    with socket.create_server(("127.0.0.1", 0)) as server, ThreadPoolExecutor(1) as pool:
        server.settimeout(10)
        peer = pool.submit(accept, server)
        message = subprocess.check_output([app, str(server.getsockname()[1])], text=True, timeout=15)
        peer.result(timeout=10)
    assert "certificate" in message.lower(), message
    print("The WSS client rejected a local, untrusted certificate")


with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    app = work / ("net.exe" if os.name == "nt" else "net")
    for driver in stages:
        subprocess.run([driver, "build", ROOT / "tests/net.rv", "-o", app], check=True, timeout=150)
        for _ in range(3):
            assert subprocess.check_output([app], text=True, timeout=30) == "network\n"
    untrusted_certificate(work, app)

    examples = re.findall(r"^\x60{3}rustv\n(.*?)^\x60{3}$", (ROOT / "docs/api/net.md").read_text(), re.M | re.S)
    for example, expected in zip(examples, ["Ready\n", "Hello\n", "Hello, Ari\n", "Ready\nOK\n"], strict=True):
        source = work / "main.rv"
        source.write_text(example)
        subprocess.run([stages[-1], "build", source, "-o", app], check=True, timeout=150)
        assert subprocess.check_output([app], text=True, timeout=25) == expected
print("DNS, TCP, UDP, WebSocket text and binary messages, concurrent close, framed messages and four examples passed")
