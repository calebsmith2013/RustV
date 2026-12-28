# SPDX-License-Identifier: GPL-3.0-only
"""Test the native HTTPS and WSS socket adapter with a local TLS peer."""
from concurrent.futures import ThreadPoolExecutor
import os
from pathlib import Path
import shutil
import socket
import ssl
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/sdk"))
from http_component import tls_peer


def build(app):
    directory = ROOT / "build"
    deps = (directory / "sdk-deps.list").read_text().splitlines()
    for name in ("poll_pair", "tls_client"):
        probe = ROOT / "tests/programs/concurrency" / (name + ".rv")
        source = app.parent / (name + ".rs")
        source.write_bytes(subprocess.check_output([directory / "rustv1", "project", "lower", probe], timeout=90))
    command = ["rustc", "--edition=2021", app.parent / "tls_client.rs",
               "-L", f"dependency={directory}", "-L", f"dependency={directory / 'stdlib-deps'}",
               "--extern", f"rustv_std={directory / 'librustv_std.rlib'}",
               "--extern", f"rustv_modules={directory / 'librustv_modules.rlib'}", "-o", app]
    tls, = [line for line in deps if line.startswith("stdlib-deps/librustls-")
            and line.endswith(".rlib")]
    command.extend(["--extern", f"rustls={directory / tls}"])
    subprocess.run(command, env=dict(os.environ, RUSTV_CORE_DIR=str(directory)),
                   check=True, timeout=150)


def peer(listener, context, mode):
    raw, _ = listener.accept()
    with raw:
        raw.settimeout(15)
        if mode == "zero":
            assert not raw.recv(1)
            return
        if mode == "handshake":
            assert raw.recv(4096)
            raw.shutdown(socket.SHUT_WR)
            while raw.recv(4096):
                pass
            return
        if mode == "wrong":
            try:
                context.wrap_socket(raw, server_side=True).close()
            except (ssl.SSLError, ConnectionResetError):
                return
            raise AssertionError("client accepted the wrong certificate name")
        with context.wrap_socket(raw, server_side=True) as stream:
            assert stream.selected_alpn_protocol() == "http/1.1"
            stream.sendall(bytes(i % 239 for i in range(98_347)))
            received = bytearray()
            while len(received) < 131_091:
                block = stream.recv(8192)
                assert block
                received.extend(block)
            assert received == bytes(i % 251 for i in range(131_091))
            if mode != "unclean":
                stream.unwrap().close()


def check(work):
    app = work / ("client.exe" if os.name == "nt" else "client")
    build(app)
    if not shutil.which("openssl"):
        print("Client compiled. OpenSSL CLI unavailable for the local TLS peer.")
        return
    context, root = tls_peer(work)
    context.set_alpn_protocols(["http/1.1"])
    ca = work / "ca.der"
    ca.write_bytes(ssl.PEM_cert_to_DER_cert(Path(root).read_text()))
    with ThreadPoolExecutor(max_workers=1) as pool:
        for mode in ("wrong", "zero", "handshake", "unclean", "clean", "tls12"):
            if mode == "tls12":
                context.maximum_version = ssl.TLSVersion.TLSv1_2
            with socket.create_server(("127.0.0.1", 0)) as listener:
                listener.settimeout(15)
                result = pool.submit(peer, listener, context, mode)
                address = f"127.0.0.1:{listener.getsockname()[1]}"
                subprocess.run([app, mode, ca, address], check=True, timeout=25)
                result.result(timeout=20)
    print("TLS identity, EOF, short writes, split reads, flush and shutdown passed")


with tempfile.TemporaryDirectory(dir=ROOT / "build") as directory:
    check(Path(directory))
