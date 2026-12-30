# SPDX-License-Identifier: GPL-3.0-only
"""Measure optional client bodies in a temporary host SDK, outside the offline SDK."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

import contract_coverage as coverage

ROOT = Path(__file__).resolve().parents[1]
CLIENTS = ("directory_auth", "jwt_hs256", "mail_smtp", "password_bcrypt", "saml_sp")
# Additional source files must still fail the main inventory until measured.
SOURCES = frozenset(f"stdlib/service_clients/{name}/lib.rv" for name in CLIENTS) | {
    "stdlib/service_clients/saml_sp/xml.rv",
    "stdlib/service_clients/saml_sp/signature.rv",
    "stdlib/service_clients/saml_sp/profile.rv",
    "stdlib/service_clients/saml_sp/verify.rv",
    "stdlib/service_clients/saml_sp/sign.rv",
}


def inputs(root):
    """Include shared provider sources, build steps and executable checks in the proof."""
    for part in ("openssl/crypto", "hash/crypto_keys", "net/net_host", "net/socket_io"):
        yield root / f"stdlib/modules/{part}.rv"
    yield root / "core/net/net_tls.rv"
    yield root / "core/net/distrusted_spki.bin"
    yield from (root / "core/net").glob("cert_*.rv")
    yield from (root / "stdlib/tls_sessions").glob("session_*.rv")
    yield from (root / "tests/programs/service_clients").glob("*.rv")
    for file in ("tests/sdk/service_clients.py", "tests/sdk/service_provider.py", "tools/build_service_clients.py",
                 "tools/contract_services.py", "tools/contract_coverage.py", "bootstrap/native_package.rs"):
        yield root / file


def catalog(root=ROOT):
    digest = hashlib.sha256()
    for path in sorted([*(root / file for file in SOURCES), *inputs(root)]):
        name = path.relative_to(root).as_posix()
        digest.update(name.encode() + b"\0" + hashlib.sha256(path.read_bytes()).digest())
    bodies = sorted(f"{file}/{name}" for file in SOURCES
                    for name in coverage.definitions(root / file))
    if len(set(bodies)) != len(bodies):
        raise ValueError("duplicate optional service body")
    return dict(source_id=digest.hexdigest(), bodies=bodies)


def validate(proof, plan):
    if not isinstance(proof, dict) or proof.get("source_id") != plan["source_id"]:
        raise ValueError("optional service report has different inputs")
    if proof.get("hits") != plan["bodies"]:
        raise ValueError("incomplete or unknown service function coverage")
    return proof


def measure():
    import build_service_clients as builder

    plan = catalog()
    if set(builder.CLIENTS) != set(CLIENTS):
        raise ValueError("optional client inventory differs from package builder")
    with tempfile.TemporaryDirectory(dir=builder.BUILD, prefix=".measured-clients-") as tmp:
        root = Path(tmp)
        sdk, hits = root / "sdk", root / "hits"
        sdk.mkdir()
        hits.mkdir()
        # Use numeric files so that parallel processes can record the same
        # body without sharing a pipe, exposing inputs or logging credentials.
        markers = {body: str(i) for i, body in enumerate(plan["bodies"])}

        def probe(body):
            return (
                ' { static FIRST: ::std::sync::Once = ::std::sync::Once::new();'
                ' FIRST.call_once(|| { let root = ::std::env::var_os("RUSTV_CLIENT_HITS").unwrap();'
                f' ::std::fs::File::create(::std::path::Path::new(&root).join("{markers[body]}"))'
                '.expect("service coverage marker"); }); }\n'
            )

        def instrument(source, code):
            file = source.relative_to(ROOT).as_posix()
            names = {name: f"{file}/{name}" for name in coverage.definitions(source)}
            if source.read_text(encoding="utf-8").startswith("use rust native;"):
                return coverage.instrument_native(code, names, probe)
            return coverage.instrument(code, names, probe)

        libraries = builder.compile_clients(output=root, transform=instrument)
        builder.stage(sdk, libraries)
        env = dict(os.environ, RUSTV_CLIENT_HITS=str(hits), RUSTV_CORE_DIR=str(sdk))
        executable = root / "client"
        smoke = ROOT / "tests/programs/service_clients/clients.rv"
        subprocess.run([sdk / "rustv1", "build", "--sdk-only", smoke, "-o", executable],
                       check=True, env=env)
        subprocess.run([executable], check=True, env=env, timeout=60)
        subprocess.run([sys.executable, ROOT / "tests/sdk/service_clients.py", "--sdk", sdk],
                       check=True, env=env)
        reached = sorted(body for body, mark in markers.items() if (hits / mark).is_file())
        if missing := sorted(set(markers) - set(reached)):
            raise ValueError("No service hit: " + ", ".join(missing))
        return validate(dict(source_id=plan["source_id"], hits=reached), catalog())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--report", type=Path, help="write a verified optional service report")
    args = parser.parse_args()
    proof = measure()
    if args.report:
        args.report.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.NamedTemporaryFile("w", dir=args.report.parent, delete=False) as output:
            json.dump(proof, output, sort_keys=True)
            output.write("\n")
        Path(output.name).replace(args.report)
    print(f"Optional services verified {len(proof['hits'])} bodies in {len(CLIENTS)} packages")
