# SPDX-License-Identifier: GPL-3.0-only
"""Install the native client offline and exercise the installed SDK against loopback."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import shutil
import ssl
import subprocess
import sys
import tempfile
import threading

ROOT = Path(__file__).resolve().parents[2]


class Download(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        data = b"\x00RustV\xff"
        self.send_response(200)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)


def tls_peer(work):
    # Supply a process-local trust anchor on Linux. Do not edit a host trust store.
    ca, key = work / "ca.pem", work / "ca.key"
    cert, private = work / "server.pem", work / "server.key"

    def openssl(*args):
        subprocess.run(["openssl", *args], cwd=work, capture_output=True, timeout=60, check=True)

    openssl("req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "1",
            "-subj", "/CN=RustV Test CA", "-keyout", key, "-out", ca,
            "-addext", "basicConstraints=critical,CA:TRUE",
            "-addext", "keyUsage=critical,keyCertSign,cRLSign",
            "-addext", "subjectKeyIdentifier=hash")
    csr = work / "server.csr"
    openssl("req", "-new", "-newkey", "rsa:2048", "-nodes",
            "-subj", "/CN=localhost", "-keyout", private, "-out", csr)
    extensions = work / "test.ext"
    extensions.write_text("basicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature\n"
                          "subjectAltName=IP:127.0.0.1\nextendedKeyUsage=serverAuth\n"
                          "authorityKeyIdentifier=keyid:always\nsubjectKeyIdentifier=hash\n")
    openssl("x509", "-req", "-in", csr, "-CA", ca, "-CAkey", key, "-CAcreateserial",
            "-out", cert, "-days", "1", "-extfile", extensions)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(cert, private)
    return context, str(ca)


def check_trust(app, work, url, ca, env):
    """Give each isolated client process its own choice of HTTPS anchors."""
    env = env.copy()
    env.pop("SSL_CERT_FILE", None)
    env.pop("SSL_CERT_DIR", None)

    def request(accepted, address=url, **overrides):
        result = subprocess.run([app, address], cwd=work, timeout=30, env={**env, **overrides},
                                capture_output=True, text=True)
        if accepted:
            assert result.returncode == 0 and result.stdout == "7\n", result
        else:
            assert result.returncode != 0 and not result.stdout, result

    root = Path(ca)
    missing = str(work / "missing")
    request(False)
    if sys.platform in ("darwin", "win32"):
        # A PEM override must not replace a platform trust decision.
        # Keep all private test authorities out of the real user store.
        request(False, SSL_CERT_FILE=ca)
        return
    folder = work / os.fsdecode(b"roots-\xff")
    folder.mkdir()
    (folder / "broken").symlink_to(missing)
    (folder / "empty").touch()
    (folder / "not a certificate").write_text("invalid")
    nested = folder / "nested"
    nested.mkdir()
    (nested / "unrelated").symlink_to(root)
    request(False, SSL_CERT_FILE=missing)
    request(False, SSL_CERT_FILE="")
    request(False, SSL_CERT_DIR=str(folder))
    request(True, SSL_CERT_FILE=ca)
    request(False, url.replace("127.0.0.1", "localhost"), SSL_CERT_FILE=ca)
    (folder / "test issuer").symlink_to(root)
    request(True, SSL_CERT_DIR=os.pathsep.join(["", missing, str(folder), ""]))
    request(True, SSL_CERT_DIR=str(folder), SSL_CERT_FILE="")
    request(False, url.replace("127.0.0.1", "localhost"), SSL_CERT_DIR=str(folder))
    request(True, SSL_CERT_DIR=missing, SSL_CERT_FILE=ca)
    request(False, SSL_CERT_DIR=missing, SSL_CERT_FILE=missing)
    (folder / "12345678.0").symlink_to(root)
    (folder / "second copy").write_bytes(root.read_bytes() * 2)
    request(True, SSL_CERT_DIR=str(folder), SSL_CERT_FILE=missing)
    request(True, SSL_CERT_DIR=str(folder), SSL_CERT_FILE=ca)
    request(True, SSL_CERT_FILE=str(folder / "second copy"))


def fetch(primary, work):
    manual = (ROOT / "docs/portable-sdk.md").read_text(encoding="utf-8")
    section = manual.split("## Add the HTTP client\n")[1].split("\n## ")[0]
    code, = re.findall(r"```rustv\n(.*?)```", section, re.S)
    source = work / "fetch.rv"
    source.write_text(code, encoding="utf-8")
    app = work / ("fetch" + primary.suffix)
    subprocess.run([primary, "build", source, "-o", app], cwd=work, timeout=180, check=True)
    for use_tls in (False, True):
        if use_tls and (sys.platform not in ("linux", "darwin", "win32") or not shutil.which("openssl")):
            continue
        env = dict(os.environ, NO_PROXY="*", no_proxy="*")
        with ThreadingHTTPServer(("127.0.0.1", 0), Download) as server:
            if use_tls:
                context, ca = tls_peer(work)
                server.socket = context.wrap_socket(server.socket, server_side=True)
            thread = threading.Thread(target=server.serve_forever, args=(0.05,), daemon=True)
            thread.start()
            url = f"http{'s' if use_tls else ''}://127.0.0.1:{server.server_port}/download"
            try:
                if use_tls:
                    check_trust(app, work, url, ca, env)
                    continue
                result = subprocess.run([app, url], cwd=work, timeout=30, env=env,
                                        capture_output=True, text=True)
                assert result.returncode == 0 and result.stdout == "7\n", result
            finally:
                server.shutdown()
                thread.join()


def verify(kit, primary, dist, work):
    def call(*args, error=""):
        result = subprocess.run([primary, *args], cwd=work, text=True, encoding="utf-8",
                                capture_output=True, timeout=180)
        assert (result.returncode != 0) == bool(error) and error in result.stderr, result
        return result.stdout

    def installed(name):
        row, = json.loads(call("capabilities", name, "--json"))["entries"]
        return row["installed"]

    components = kit / "components"
    name = (components / "http.sha256").read_text().splitlines()[0].split("  ")[1]
    folder = components / "http"
    source = ROOT / "tests/programs/network/http_client.rv"
    if not folder.exists():
        assert not installed("http.client") and "http  available" in call("sdk", "list")
        call("check", "--for", "installed", source, error="sdk add http")
        invalid = work / "wrong HTTP component"
        invalid.mkdir()
        (invalid / name).write_bytes(b"unrelated file")
        call("sdk", "add", "http", "--from", invalid, error="SHA-256 mismatch")
        assert not folder.exists() and not list(components.glob(".rustv-*"))
        call("sdk", "add", "http", "--from", dist)
    for path in (kit / "stdlib-deps", folder / "deps"):
        for crate in ("rustls_platform_verifier", "rustls_platform_verifier_android", "rustls_native_certs",
                      "openssl_probe", "security_framework", "schannel", "webpki_root_certs"):
            assert not list(path.glob(f"lib{crate}-*.rlib")), (path, crate)
    assert not list((folder / "deps").glob("libtokio-*.rlib")), "HTTP must use the kit's Tokio runtime"
    assert "http  installed" in call("sdk", "list")
    call("sdk", "add", "http", "--from", work / "does not exist")
    assert "Verified installed HTTP" in call("sdk", "verify", "http")
    assert installed("http.client") and not installed("http.listen")
    assert "http" in call("--modules").splitlines()
    call("check", "--for", "installed", source)
    call("check", "--for", "portable", source, error="sdk add http")
    server = work / "server.rv"
    server.write_text('use std http; fn main() { http.listen("127.0.0.1:0", 1024); }\n')
    call("build", server, "-o", work / "server", error="full SDK")
    version = folder / "VERSION"
    original = version.read_bytes()
    try:
        version.write_bytes(original + b"damage")
        call("sdk", "verify", "http", error="damaged HTTP file")
    finally:
        version.write_bytes(original)
    assert not list(components.glob(".rustv-*"))
    fetch(primary, work)
    subprocess.run([sys.executable, ROOT / "tests/stages/http_client.py", primary],
                   cwd=work, timeout=480, check=True)
    print("Verified offline HTTP client installation, download, limits, deadlines and server exclusion")


if __name__ == "__main__":
    kit = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory(prefix="RustV HTTP ") as tmp:
        verify(kit, kit / ("rustv1.exe" if os.name == "nt" else "rustv1"),
               Path(sys.argv[2]).resolve(), Path(tmp))
