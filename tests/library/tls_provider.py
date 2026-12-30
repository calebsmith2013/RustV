# SPDX-License-Identifier: GPL-3.0-only
"""Check full and resumed TLS sessions using the built SDK in an isolated directory."""
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/sdk"))
from http_component import tls_peer


def identities(work):
    def openssl(*args):
        subprocess.run(["openssl", *args], cwd=work, capture_output=True, timeout=60, check=True)

    tls_peer(work)
    openssl("x509", "-in", "ca.pem", "-outform", "der", "-out", "ca.der")
    openssl("req", "-new", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:P-256", "-nodes",
            "-subj", "/CN=localhost", "-keyout", "ec.key", "-out", "ec.csr")
    openssl("x509", "-req", "-in", "ec.csr", "-CA", "ca.pem", "-CAkey", "ca.key", "-CAcreateserial",
            "-out", "ec.pem", "-days", "1", "-extfile", "test.ext")
    for stem, target in [("server", "rsa"), ("ec", "ec")]:
        openssl("x509", "-in", f"{stem}.pem", "-outform", "der", "-out", f"{target}.der")
        openssl("pkcs8", "-topk8", "-nocrypt", "-in", f"{stem}.key", "-outform", "der",
                "-out", f"{target}-key.der")


def check(work):
    sdk = ROOT / "build"
    deps = (sdk / "sdk-deps.list").read_text().splitlines()
    assert "stdlib-deps/libaws_lc_rs.rlib" in deps
    assert not any("libaws_lc_rs-" in path for path in deps)
    tls, = [path for path in deps if path.startswith("stdlib-deps/librustls-") and path.endswith(".rlib")]
    source = ROOT / "tests/programs/concurrency/tls_provider.rv"
    output = work / "provider.rs"
    for stage in range(3):
        code = subprocess.check_output([sdk / f"rustv{stage}", "project", "lower", source], timeout=90)
        if stage:
            assert output.read_bytes() == code
        else:
            output.write_bytes(code)
    app = work / ("provider.exe" if os.name == "nt" else "provider")
    subprocess.run(["rustc", "--edition=2021", "-Dwarnings", "-Funsafe-code", output,
                    "-L", f"dependency={sdk / 'stdlib-deps'}", "--extern", f"rustls={sdk / tls}",
                    "--extern", f"aws_lc_rs={sdk / 'stdlib-deps/libaws_lc_rs.rlib'}",
                    "-o", app], check=True, timeout=180)
    if not shutil.which("openssl"):
        print("Provider compiled. OpenSSL CLI unavailable for generating test identities.")
        return
    identities(work)
    subprocess.run([app], cwd=work, check=True, timeout=180)


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir=ROOT / "build") as directory:
        check(Path(directory))
