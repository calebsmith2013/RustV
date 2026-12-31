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

from websocket_peer import check_protocol

ROOT = Path(__file__).resolve().parents[2]
stages = sys.argv[1:] or [ROOT / "build" / f"rustv{i}" for i in range(3)]


def check_tls_server(work, app):
    if not shutil.which("openssl"):
        print("OpenSSL CLI unavailable, compiled the TLS server example without running it")
        return
    import runpy

    folder = work / "identity"
    folder.mkdir(mode=0o700)
    create_identity = runpy.run_path(str(ROOT / "tests/sdk/http_component.py"))["tls_peer"]
    _, ca = create_identity(folder)
    cert, key = folder / "server.der", folder / "key.der"
    cert.write_bytes(ssl.PEM_cert_to_DER_cert((folder / "server.pem").read_text(encoding="ascii")))
    subprocess.run(["openssl", "pkcs8", "-topk8", "-nocrypt", "-in", "server.key",
                    "-outform", "DER", "-out", key], cwd=folder, check=True,
                   capture_output=True, timeout=60)
    client = ssl.create_default_context(cafile=ca)
    with ThreadPoolExecutor(1) as pool, subprocess.Popen(
        [app, cert, key], stdout=subprocess.PIPE, text=True
    ) as server:
        try:
            address = pool.submit(server.stdout.readline).result(timeout=15).strip()
            host, port = address.rsplit(":", 1)
            assert host == "127.0.0.1", address
            for connection in range(2):
                with socket.create_connection((host, int(port)), timeout=10) as peer:
                    with client.wrap_socket(peer, server_hostname=host) as stream:
                        with stream.makefile("rb") as messages:
                            assert messages.readline() == b"Ready\n", connection
                            assert messages.read(1) == b"", connection
            assert server.wait(timeout=15) == 0
        finally:
            if server.poll() is None:
                server.kill()
    print("Two clients verified the TLS server before and after the identity reload")


def check_tls_client(work, app):
    # With no arguments the example must print the guide's usage hint.
    hint = "Supply server-ca.der client.der client-key.der\n"
    assert subprocess.check_output([app], text=True, timeout=25) == hint
    folder = work / "client"
    folder.mkdir(mode=0o700)
    # The example reads all three files before configuring the client.
    # Exact-length inputs must allow the next read to run.
    exact, large = folder / "exact", folder / "large"
    exact.write_bytes(bytes(65536))
    large.write_bytes(bytes(65537))
    result = subprocess.run([app, exact, exact, exact], capture_output=True, text=True, timeout=25)
    assert result.returncode and "file exceeds size limit" not in result.stderr, result
    for index in range(3):
        args = [exact] * 3
        args[index] = large
        result = subprocess.run([app, *args], capture_output=True, text=True, timeout=25)
        assert result.returncode and "file exceeds size limit" in result.stderr, (index, result)
        assert not result.stdout, result.stdout
    if not shutil.which("openssl"):
        print("OpenSSL CLI unavailable, checked client usage and bounded reads")
        return
    import runpy

    # Use a temporary server CA and a separate one-day client identity.
    # This example checks the configured destination without connecting.
    create_identity = runpy.run_path(str(ROOT / "tests/sdk/http_component.py"))["tls_peer"]
    _, ca = create_identity(folder)
    trust = folder / "server-ca.der"
    trust.write_bytes(ssl.PEM_cert_to_DER_cert(Path(ca).read_text(encoding="ascii")))
    cert, key = folder / "client.der", folder / "client-key.der"
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
                    "-subj", "/CN=RustV Test Client", "-addext", "basicConstraints=critical,CA:FALSE",
                    "-addext", "extendedKeyUsage=clientAuth", "-keyout", "client.key",
                    "-outform", "DER", "-out", cert], cwd=folder, check=True,
                   capture_output=True, timeout=60)
    subprocess.run(["openssl", "pkcs8", "-topk8", "-nocrypt", "-in", "client.key",
                    "-outform", "DER", "-out", key], cwd=folder, check=True,
                   capture_output=True, timeout=60)
    message = subprocess.check_output([app, trust, cert, key], text=True, timeout=25)
    assert message == "Configured for sql.example.org\n", message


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
        subprocess.run([driver, "build", ROOT / "tests/programs/network/net.rv", "-o", app], check=True, timeout=150)
        for _ in range(3):
            assert subprocess.check_output([app], text=True, timeout=30) == "network\n"
    untrusted_certificate(work, app)
    check_protocol(app)

    expected = {
        "Send a byte over TCP": "Ready\n",
        "Pin one server certificate": "pin rejected\n",
        "Upgrade TCP to verified TLS": "closed\n",
        "Start a SQL Server connection": "invalid timeout\n",
        "Accept TLS connections": check_tls_server,
        "Require client certificates": check_tls_client,
        "Exchange datagrams": "Hello\n",
        "Exchange WebSocket messages": "Hello, Ari\n",
        "Exchange complete messages": "Ready\nOK\n",
        "Recognize a socket failure": "peer closed\n",
    }
    guide = (ROOT / "docs/api/net.md").read_text(encoding="utf-8")
    for section in re.split(r"^## ", guide, flags=re.M):
        title, _, body = section.partition("\n")
        for example in re.findall(r"^\x60{3}rustv\n(.*?)^\x60{3}$", body, re.M | re.S):
            assert title in expected, f"unexpected or duplicate example in {title}"
            check = expected.pop(title)
            source = work / "main.rv"
            source.write_text(example, encoding="utf-8")
            subprocess.run([stages[-1], "build", source, "-o", app], check=True, timeout=150)
            if callable(check):
                check(work, app)
            else:
                actual = subprocess.check_output([app], text=True, timeout=25)
                assert actual == check, (title, actual, check)
    assert not expected, f"missing examples in {list(expected)}"
print("DNS, TCP, UDP, WebSocket text and binary messages, concurrent close, framed messages and network guide examples passed")
