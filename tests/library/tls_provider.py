# SPDX-License-Identifier: GPL-3.0-only
"""Check full and resumed TLS sessions using the built SDK in an isolated directory."""
import argparse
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


def reference_library(sdk, directory, work):
    """Build the optional comparison library against this SDK's exact local providers."""
    sys.path.insert(0, str(ROOT / "tools"))
    import vendor_sdk

    archive = directory.resolve() / "sources/crates/rustls-0.23.49.crate"
    expected = "4f50569e424c72a5b49c9f321ca3ecde65f8eb362d4e4c97d651575eb6bec11f"
    if vendor_sdk.sha256(archive) != expected:
        raise ValueError("unexpected Rustls 0.23.49 source archive")
    stage = work / archive.stem
    vendor_sdk.unpack_verified(archive, stage, expected)
    deps = sdk / "stdlib-deps"
    library = work / "librustls_reference.rlib"
    options = []
    for feature in ("aws_lc_rs", "prefer-post-quantum", "tls12", "std"):
        options.extend(["--cfg", f'feature="{feature}"'])
    for name in ("aws_lc_rs", "once_cell", "pki_types", "subtle", "webpki", "zeroize"):
        stem = "rustls_pki_types" if name == "pki_types" else name
        options.extend(["--extern", f"{name}={deps / f'lib{stem}.rlib'}"])
    subprocess.run(["rustc", "--edition=2021", "--crate-name=rustls", "--crate-type=rlib",
                    "-L", f"dependency={deps}", *options, stage / "src/lib.rs", "-o", library],
                   check=True, timeout=180)
    return library


def check(work, reference):
    sdk = ROOT / "build"
    deps = (sdk / "sdk-deps.list").read_text().splitlines()
    assert "stdlib-deps/libaws_lc_rs.rlib" in deps
    assert not any("libaws_lc_rs-" in path for path in deps)
    tls = "stdlib-deps/librustv_tls.rlib"
    assert tls in deps
    assert not any(path.startswith("stdlib-deps/librustls-") for path in deps)
    extra = []
    if reference:
        library = reference_library(sdk, reference, work)
        extra = ["--cfg", "reference_tls", "--extern", f"rustls={library}"]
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
                    "-L", f"dependency={sdk / 'stdlib-deps'}", "--extern", f"rustv_tls={sdk / tls}", *extra,
                    "--extern", f"aws_lc_rs={sdk / 'stdlib-deps/libaws_lc_rs.rlib'}",
                    "-o", app], check=True, timeout=180)
    if not shutil.which("openssl"):
        print("Provider compiled. OpenSSL CLI unavailable for generating test identities.")
        return
    identities(work)
    subprocess.run([app], cwd=work, check=True, timeout=180)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--reference-sdk", type=Path,
                        help="also compare with a previous SDK containing Rustls 0.23.49")
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(dir=ROOT / "build") as directory:
        check(Path(directory), args.reference_sdk)
