"""Native crypto fixtures and an optional second implementation for fresh output."""
from pathlib import Path
import os
import re
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
stages = sys.argv[1:] or [ROOT / "build" / f"rustv{i}" for i in range(3)]

try:
    from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PublicKey
    from cryptography.hazmat.primitives.ciphers.aead import AESGCM
except ImportError:
    AESGCM = None  # The fixed vectors still run without third-party Python packages.

with tempfile.TemporaryDirectory() as directory:
    work = Path(directory)
    app = work / ("crypto.exe" if os.name == "nt" else "crypto")
    for driver in stages:
        subprocess.run([driver, "build", ROOT / "tests/crypto.rv", "-o", app], check=True, timeout=150)
        output = subprocess.check_output([app, "interoperability"], text=True, timeout=20).splitlines()
        assert output[-1] == "crypto"
        nonce, data, public, proof = map(bytes.fromhex, output[:-1])
        if AESGCM:
            assert AESGCM(bytes(range(32))).decrypt(nonce, data, b"scores/v1") == b"RustV\n"
            Ed25519PublicKey.from_public_bytes(public).verify(proof, b"scores/v1")
    outputs = {
        "crypto": ["Rae 42\nWrong slot\n", "Original\nEdited\n", "Author\nDifferent key\n"],
        "encoding": ["0\n"],
    }
    for module, expected in outputs.items():
        doc = (ROOT / f"docs/api/{module}.md").read_text()
        examples = re.findall(r"^\x60{3}rustv\n(.*?)^\x60{3}$", doc, re.M | re.S)
        if module == "encoding":
            examples = [case for case in examples if "encoding.open_aes256_gcm" in case]
        for example, stdout in zip(examples, expected, strict=True):
            source = work / "main.rv"
            source.write_text(example)
            subprocess.run([stages[-1], "build", source, "-o", app], check=True, timeout=150)
            assert subprocess.check_output([app], text=True, timeout=25) == stdout

if AESGCM:
    print("An independent AES-GCM reader and Ed25519 verifier accepted RustV output")
print("HMAC, HKDF, AES-GCM, Ed25519, rejected modifications, bounds and four native examples passed")
