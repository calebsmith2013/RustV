# SPDX-License-Identifier: GPL-3.0-only
"""Check the opt-in host SDK with temporary test identities and no network."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[2]
SDK = ROOT / "build/clients-sdk"
PROGRAMS = ROOT / "tests/programs/service_clients"


def provider(output):
    deps = SDK / "stdlib-deps"
    code = subprocess.check_output([SDK / "rustv-native", PROGRAMS / "provider.rv"])
    command = ["rustc", "--edition=2021", "--crate-name", "example_provider", "-L", deps]
    for name in ["saml_rs", "serde_json"]:
        [library] = deps.glob(f"lib{name}-*.rlib")
        command.extend(["--extern", f"{name}={library}"])
    subprocess.run([*command, "-", "-o", output], input=code, check=True)


def certificate(folder, name):
    cert, key = folder / (name + ".crt"), folder / (name + ".key")
    subprocess.run(["openssl", "req", "-x509", "-nodes", "-newkey", "rsa:2048", "-days", "1",
                    "-subj", f"/CN={name}.example.test", "-sha256", "-out", cert, "-keyout", key],
                   check=True, stderr=subprocess.PIPE)
    return cert, key


def signed_json(folder):
    """Compare the SDK to a separate compact JWS writer using synthetic claims."""
    import base64
    import hashlib
    import hmac
    import secrets
    import time

    client = folder / "tokens"
    subprocess.run([SDK / "rustv1", "build", "--sdk-only", PROGRAMS / "tokens.rv", "-o", client],
                   check=True)

    def encoded(data):
        return base64.urlsafe_b64encode(data).rstrip(b"=").decode("ascii")

    def compact(payload, key, header='{"typ":"JWT","alg":"HS256"}'):
        message = encoded(header.encode()) + "." + encoded(payload.encode())
        return message + "." + encoded(hmac.digest(key.encode(), message.encode(), hashlib.sha256))

    def compare(key, cases):
        lines = [key]
        for cmd, value, _ in cases:
            lines.extend([cmd, value])
        result = subprocess.run([client], input="\n".join(lines) + "\n", text=True,
                                stdout=subprocess.PIPE, check=True, timeout=60)
        answers = result.stdout.splitlines()
        assert len(answers) == len(cases)
        for i, (answer, (_, _, expected)) in enumerate(zip(answers, cases, strict=True)):
            assert answer == ("-" if expected is None else "=" + expected), i

    now = int(time.time())
    expires = now + 3600
    valid = '{"exp":' + str(expires) + ',"sub":"example"}'
    # The byte count is the key length, including for non-ASCII text.
    for size in (31, 32, 64, 65, 128):
        key = secrets.token_hex((size + 1) // 2)[:size - 2] + "é"
        token = compact(valid, key)
        compare(key, [("sign", valid, token if size >= 32 else None),
                      ("verify", token, valid if size >= 32 else None)])
    key = secrets.token_hex(32)
    cases = []
    for n in range(96):
        value = dict(sub="雪" * (n % 5) + " 🧭" + "a" * n, jti=n, nbf=now - n, exp=expires,
                     custom={"roles": [True, False, None], "n": 2**64 - 1})
        payload = json.dumps(value, separators=(",", ":"), sort_keys=True, ensure_ascii=False)
        # Verify an independently signed spelling, including whitespace and escapes.
        external = compact(json.dumps(value), key, '{"kid":"fixture","alg":"HS256"}')
        cases.extend([("sign", json.dumps(value), compact(payload, key)),
                      ("verify", external, payload)])
    for claims in ("[]", "{}", "null", "{", '{"exp":1}', '{"exp":-1}', '{"exp":1.2}',
                   '{"exp":true}', '{"exp":"9999999999"}'):
        cases.append(("sign", claims, None))
        cases.append(("verify", compact(claims, key), None))
    for field in ('"aud":"app"', '"aud":["app"]', '"aud":null', '"nbf":' + str(expires),
                  '"nbf":"123"', '"nbf":null', '"nbf":-1', '"exp":0', '"nbf":1,"nbf":2'):
        cases.append(("verify", compact(valid[:-1] + "," + field + "}", key), None))
    for header in ("{}", "null", '["HS256",null,null]', '{"alg":"HS384"}', '{"alg":"HS256","crit":["extra"]}',
                   '{"alg":"HS256","b64":false}', '{"alg":"HS256","alg":"HS256"}'):
        cases.append(("verify", compact(valid, key, header), None))
    cases.append(("verify", compact(f"[{expires},null]", key), None))
    token = compact(valid, key)
    for value in ("", "one", "..", token + "=", token[:-1], compact(valid, secrets.token_hex(32))):
        cases.append(("verify", value, None))
    compare(key, cases)
    print(f"Verified {len(cases) + 10} signed JSON cases with the SDK")


def check(folder):
    signed_json(folder)
    passwords = folder / "passwords"
    subprocess.run([SDK / "rustv1", "build", "--sdk-only", PROGRAMS / "passwords.rv", "-o", passwords],
                   check=True)
    subprocess.run([passwords], check=True, timeout=60)
    idp = folder / "provider"
    provider(idp)
    client = folder / "exchange"
    subprocess.run([SDK / "rustv1", "build", "--sdk-only", PROGRAMS / "exchange.rv", "-o", client],
                   check=True)
    signer, signing_key = certificate(folder, "idp")
    cert, key = certificate(folder, "sp")
    issuer = "https://idp.example.test/metadata"
    binding = "urn:oasis:names:tc:SAML:2.0:bindings:HTTP-Redirect"
    data = "".join(signer.read_text().strip().splitlines()[1:-1])
    xml = f"""<EntityDescriptor xmlns="urn:oasis:names:tc:SAML:2.0:metadata" entityID="{issuer}">
      <IDPSSODescriptor protocolSupportEnumeration="urn:oasis:names:tc:SAML:2.0:protocol">
        <KeyDescriptor use="signing"><KeyInfo xmlns="http://www.w3.org/2000/09/xmldsig#">
          <X509Data><X509Certificate>{data}</X509Certificate></X509Data>
        </KeyInfo></KeyDescriptor>
        <SingleLogoutService Binding="{binding}" Location="https://idp.example.test/logout"/>
        <SingleSignOnService Binding="{binding}" Location="https://idp.example.test/login"/>
      </IDPSSODescriptor>
    </EntityDescriptor>"""
    config = json.dumps(dict(
        entity="https://sp.example.test", acs="https://sp.example.test/receive",
        logout="https://sp.example.test/logout", idp_entity=issuer, idp_xml=xml,
        cert=cert.read_text(), key=key.read_text(),
        format="urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress"))

    def exchange(action, *lines):
        request = "\n".join([action, config, *lines]) + "\n"
        return subprocess.check_output([client], text=True, input=request).strip()

    metadata = folder / "metadata.xml"
    metadata.write_text(exchange("metadata"))
    start = json.loads(exchange("login"))
    location = urlsplit(start["location"])
    assert location.hostname == "idp.example.test"
    name = "person@example.test"
    response = json.loads(subprocess.check_output([idp, signer, signing_key, metadata, name],
                                                  input=location.query, text=True))
    proof = json.loads(exchange("finish", start["snapshot"], json.dumps(list(response["form"].items()))))
    assert proof["name"] == name and proof["replay_keys"] and proof["replay_until"] > 0
    ended = json.loads(exchange("logout", urlsplit(response["logout"]).query))
    assert ended["name"] == name and ended["indexes"] == proof["indexes"]
    assert ended["replay_keys"] and urlsplit(ended["location"]).hostname == "idp.example.test"
    print("Local SAML login and logout passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--provider", type=Path, help="build only the example.test fixture")
    args = parser.parse_args()
    if args.provider:
        provider(args.provider)
    else:
        with tempfile.TemporaryDirectory() as tmp:
            check(Path(tmp))
