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


def check(folder):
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
