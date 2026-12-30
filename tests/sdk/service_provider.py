# SPDX-License-Identifier: GPL-3.0-only
"""Independent local SAML fixtures using the Python standard library and OpenSSL."""
import base64
import datetime
import hashlib
import json
import subprocess
import urllib.parse
import xml.etree.ElementTree as ET
import zlib
from xml.sax.saxutils import escape, quoteattr

MD = "urn:oasis:names:tc:SAML:2.0:metadata"
P = "urn:oasis:names:tc:SAML:2.0:protocol"
S = "urn:oasis:names:tc:SAML:2.0:assertion"
DS = "http://www.w3.org/2000/09/xmldsig#"
ALG = "http://www.w3.org/2001/04/xmldsig-more#"
ENC = "http://www.w3.org/2001/04/xmlenc#"
EXCLUSIVE = "http://www.w3.org/2001/10/xml-exc-c14n#"
REDIRECT = "urn:oasis:names:tc:SAML:2.0:bindings:HTTP-Redirect"
POST = "urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST"
SUCCESS = "urn:oasis:names:tc:SAML:2.0:status:Success"
NAME_FORMAT = "urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress"
SP, IDP = "https://sp.example.test", "https://idp.example.test"
ISSUER = IDP + "/metadata"
USER = "bêta&test@example.test"


def b64(data):
    return base64.b64encode(data).decode("ascii")


def token(data):
    return urllib.parse.quote(data, safe="")


def instant(stamp):
    return datetime.datetime.fromtimestamp(stamp, datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def deflate(xml):
    codec = zlib.compressobj(wbits=-15)
    return codec.compress(xml.encode()) + codec.flush()


def canonical(xml):
    # The fixture has no QName values, namespace lists, comments, DTDs or
    # inherited xml attributes. Only visibly used namespaces are emitted.
    return ET.canonicalize(xml_data=xml).encode()


def xml_components(proof, width):
    """Repack the two integers from a provider-created ECDSA sequence."""
    if not width:
        return proof
    assert proof[0] == 48
    index = 3 if proof[1] == 129 else 2
    assert proof[index - 1] + index == len(proof)
    parts = []
    for _ in range(2):
        assert proof[index] == 2
        start = index + 2
        index = start + proof[index + 1]
        parts.append(int.from_bytes(proof[start:index], "big").to_bytes(width, "big"))
    assert index == len(proof)
    return b"".join(parts)


def provider_proof(raw, width):
    """Restore the provider's pair of positive DER integers for verification."""
    if not width:
        return raw
    assert len(raw) == width * 2
    body = b""
    for field in (raw[:width], raw[width:]):
        value = field.lstrip(b"\0")
        if value[0] >= 128:
            value = b"\0" + value
        body += bytes([2, len(value)]) + value
    return (b"\x30\x81" if len(body) > 127 else b"\x30") + bytes([len(body)]) + body


class Key:
    def __init__(self, folder, certificate, name, width=0):
        self.width = width
        self.bits = {48: 384, 66: 512}.get(width, 256)
        self.proof = folder / (name + ".sig")
        self.public = folder / (name + ".pub")
        if width:
            curve = {32: "prime256v1", 48: "secp384r1", 66: "secp521r1"}[width]
            self.cert, self.key = folder / (name + ".crt"), folder / (name + ".key")
            subprocess.run(["openssl", "req", "-x509", "-nodes", "-newkey", "ec", "-days", "1",
                            "-pkeyopt", "ec_paramgen_curve:" + curve, "-subj", f"/CN={name}.example.test",
                            "-out", self.cert, "-keyout", self.key], check=True, stderr=subprocess.PIPE)
        else:
            self.cert, self.key = certificate(folder, name)
        subprocess.run(["openssl", "x509", "-in", self.cert, "-pubkey", "-noout", "-out", self.public],
                       check=True)
        self.data = "".join(self.cert.read_text().splitlines()[1:-1])

    def algorithm(self, bits):
        return ALG + ("ecdsa" if self.width else "rsa") + "-sha" + str(bits)

    def sign(self, data, bits):
        proof = subprocess.check_output(["openssl", "dgst", f"-sha{bits}", "-sign", self.key], input=data)
        return b64(xml_components(proof, self.width))

    def verify(self, data, signature):
        self.proof.write_bytes(provider_proof(base64.b64decode(signature, validate=True), self.width))
        subprocess.run(["openssl", "dgst", f"-sha{self.bits}", "-verify", self.public, "-signature",
                        self.proof], input=data, stdout=subprocess.PIPE, check=True)


def descriptor(signer, request_signatures=False, previous=None):
    keys = [signer] if previous is None else [previous, signer]
    advertised = "".join(f'''<KeyDescriptor use="signing"><KeyInfo xmlns="{DS}">
        <X509Data><X509Certificate>{key.data}</X509Certificate></X509Data></KeyInfo></KeyDescriptor>'''
                         for key in keys)
    flag = str(request_signatures).lower()
    return f'''<?xml version="1.0" encoding="UTF-8"?>
    <EntityDescriptor xmlns="{MD}" entityID="{ISSUER}">
      <IDPSSODescriptor protocolSupportEnumeration="{P}" WantAuthnRequestsSigned="{flag}">
        {advertised}
        <SingleLogoutService Binding="{REDIRECT}" Location="{IDP}/logout" ResponseLocation="{IDP}/end"/>
        <SingleSignOnService Binding="{REDIRECT}" Location="{IDP}/login?tenant=local"/>
      </IDPSSODescriptor>
    </EntityDescriptor>'''


def redirect(url, field, key, relay):
    url = urllib.parse.urlsplit(url)
    assert url.scheme == "https" and url.hostname == "idp.example.test"
    assert url.path == ("/login" if field == "SAMLRequest" else "/end")
    pairs = url.query.split("&")
    if field == "SAMLRequest":
        assert pairs.pop(0) == "tenant=local"
    values = dict(urllib.parse.parse_qsl("&".join(pairs), keep_blank_values=True, strict_parsing=True))
    assert values.get("RelayState") == relay
    assert pairs[0].startswith(field + "=") and len(pairs) == len(values)
    if key:
        assert values["SigAlg"] == key.algorithm(key.bits)
        assert pairs[-1].startswith("Signature=")
        key.verify("&".join(pairs[:-1]).encode(), values["Signature"])
    else:
        assert "Signature" not in values and "SigAlg" not in values
    stream = zlib.decompressobj(-15)
    xml = stream.decompress(base64.b64decode(values[field], validate=True))
    assert stream.eof and not stream.unused_data
    return ET.fromstring(xml)


def signed(key, xml, identifier, bits):
    digest_alg = (ALG if bits == 384 else ENC) + "sha" + str(bits)
    digest = b64(hashlib.new("sha" + str(bits), canonical(xml)).digest())
    info = f'''<d:SignedInfo xmlns:d="{DS}"><d:CanonicalizationMethod Algorithm="{EXCLUSIVE}"/>
    <d:SignatureMethod Algorithm="{key.algorithm(bits)}"/>
    <d:Reference URI="#{identifier}"><d:Transforms>
    <d:Transform Algorithm="{DS}enveloped-signature"/><d:Transform Algorithm="{EXCLUSIVE}"/>
    </d:Transforms><d:DigestMethod Algorithm="{digest_alg}"/><d:DigestValue>{digest}</d:DigestValue>
    </d:Reference></d:SignedInfo>'''
    proof = key.sign(canonical(info), bits)
    signature = f'<d:Signature xmlns:d="{DS}">{info}<d:SignatureValue>{proof}</d:SignatureValue></d:Signature>'
    marker = "</a:Issuer>"
    return xml.replace(marker, marker + signature, 1)


def response(key, pending, now, *, outer=True, assertion=True, audience=SP, recipient=SP + "/receive",
             reference=None, expiry=None, issuer=ISSUER, session=True, oneshot=False, bits=None,
             valid_from=None, session_until=None):
    bits = bits or key.bits
    issue, end = instant(now), instant(now + 300 if expiry is None else expiry)
    after = instant(now if valid_from is None else valid_from)
    deadline = instant(now + 5400 if session_until is None else session_until)
    request = pending["request_id"]
    binding = reference or request
    restriction = (f'<a:AudienceRestriction><a:Audience>{audience}</a:Audience></a:AudienceRestriction>'
                   if audience else "")
    tag = f' SessionNotOnOrAfter="{deadline}"' if session else ""
    subject = f'''<a:Assertion xmlns:a="{S}" Version="2.0" IssueInstant="{issue}" ID="_assertion">
    <a:Issuer>{issuer}</a:Issuer>
    <a:Subject><a:NameID Format="{NAME_FORMAT}">{escape(USER)}</a:NameID>
    <a:SubjectConfirmation Method="urn:oasis:names:tc:SAML:2.0:cm:bearer">
    <a:SubjectConfirmationData Recipient="{recipient}" InResponseTo="{binding}" NotOnOrAfter="{end}"/>
    </a:SubjectConfirmation></a:Subject>
    <a:Conditions NotBefore="{after}" NotOnOrAfter="{end}">{restriction}
    {"<a:OneTimeUse/>" if oneshot else ""}</a:Conditions>
    <a:AuthnStatement AuthnInstant="{issue}" SessionIndex="local-1"{tag}>
    <a:AuthnContext><a:AuthnContextClassRef>urn:oasis:names:tc:SAML:2.0:ac:classes:Password</a:AuthnContextClassRef>
    </a:AuthnContext></a:AuthnStatement></a:Assertion>'''
    if assertion:
        subject = signed(key, subject, "_assertion", bits)
    envelope = f'''<p:Response xmlns:a="{S}" xmlns:p="{P}" ID="_response" Version="2.0"
    IssueInstant="{issue}" Destination="{SP}/receive" InResponseTo="{request}">
    <a:Issuer>{ISSUER}</a:Issuer><p:Status><p:StatusCode Value="{SUCCESS}"/></p:Status>
    {subject}</p:Response>'''
    if outer:
        envelope = signed(key, envelope, "_response", bits)
    return [["RelayState", pending["relay_state"]], ["SAMLResponse", b64(envelope.encode())]]


def logout_request(key, now, relay, *, destination=SP + "/logout", expires=True):
    deadline = f' NotOnOrAfter="{instant(now + 300)}"' if expires else ""
    xml = f'''<p:LogoutRequest xmlns:p="{P}" xmlns:a="{S}" ID="_end" IssueInstant="{instant(now)}"
    Version="2.0" Destination={quoteattr(destination)}{deadline}><a:Issuer>{ISSUER}</a:Issuer>
    <a:NameID Format="{NAME_FORMAT}">{escape(USER)}</a:NameID>
    <p:SessionIndex>local-1</p:SessionIndex></p:LogoutRequest>'''
    fields = "SAMLRequest=" + token(b64(deflate(xml)))
    if relay is not None:
        fields += "&RelayState=" + token(relay)
    fields += "&SigAlg=" + token(key.algorithm(key.bits))
    return fields + "&Signature=" + token(key.sign(fields.encode(), key.bits))


def check_provider(folder, sdk, programs, certificate):
    client = folder / "exchange"
    subprocess.run([sdk / "rustv1", "build", "--sdk-only", programs / "exchange.rv", "-o", client], check=True)
    calls = rejects = 0
    now = int(datetime.datetime.now(datetime.timezone.utc).timestamp())

    def call(action, *args, invalid=False, **override):
        nonlocal calls, rejects
        data = json.dumps({**config, **override}, ensure_ascii=False)
        lines = "\n".join([action, data, *args]) + "\n"
        result = subprocess.run([client], text=True, input=lines, capture_output=True, timeout=20)
        calls += 1
        if invalid:
            rejects += 1
            error = {"metadata": "Invalid SAML configuration", "login": "SAML login failed",
                     "relay": "SAML login failed",
                     "finish": "SAML response rejected", "logout": "SAML logout rejected"}[action]
            assert result.returncode and not result.stdout and error in result.stderr, (action, calls)
            assert "PRIVATE KEY" not in result.stderr and USER not in result.stderr
            return
        assert result.returncode == 0, (action, calls, result.stderr[:160])
        return result.stdout.strip()

    def login(key):
        nonlocal pending, saved
        meta = ET.fromstring(call("metadata"))
        assert meta.tag == f"{{{MD}}}EntityDescriptor" and meta.attrib["entityID"] == SP
        endpoint = meta.find(f".//{{{MD}}}AssertionConsumerService")
        assert endpoint.attrib["Location"] == config["acs"] and endpoint.attrib["Binding"] == POST
        signing = meta.find(f".//{{{DS}}}X509Certificate")
        if key:
            assert signing.text == key.data
        else:
            assert signing is None and meta.find(f".//{{{MD}}}SingleLogoutService") is None
        start = json.loads(call("login"))
        saved = start["snapshot"]
        pending = json.loads(saved)
        request = redirect(start["location"], "SAMLRequest", key, "example")
        assert request.tag == f"{{{P}}}AuthnRequest"
        assert request.attrib["Destination"] == IDP + "/login?tenant=local"
        assert request.attrib["AssertionConsumerServiceURL"] == config["acs"]
        assert request.attrib["ProtocolBinding"] == POST and request.attrib["IssueInstant"].endswith("Z")
        assert request.find(f"{{{S}}}Issuer").text == SP
        assert pending == dict(request_id=request.attrib["ID"], relay_state="example", idp_entity_id=ISSUER,
                               acs_binding="post", acs_url=config["acs"], acs_index=None, acs_is_default=False,
                               required_subject=None, required_authn_context_class_refs=[],
                               required_authn_context_decl_refs=[])

    def finish(fields, *, invalid=False, snapshot=None, **override):
        raw = call("finish", saved if snapshot is None else snapshot, json.dumps(fields),
                   invalid=invalid, **override)
        if invalid:
            return
        proof = json.loads(raw)
        assert proof["name"] == USER and proof["indexes"] == ["local-1"] and not proof["location"]
        assert proof["replay_keys"] == ["assertion_id:_assertion", "response_id:_response"]
        assert proof["replay_until"] > now + 600
        return proof["session_until"]

    def logout(signer, key, relay):
        query = logout_request(signer, now, relay, expires=relay is not None)
        ended = json.loads(call("logout", query))
        assert ended["name"] == USER and ended["indexes"] == ["local-1"]
        assert ended["session_until"] == 0 and ended["replay_keys"] == ["logout_request_id:_end"]
        assert ended["replay_until"] > now + 600
        reply = redirect(ended["location"], "SAMLResponse", key, relay)
        assert reply.tag == f"{{{P}}}LogoutResponse" and reply.attrib["InResponseTo"] == "_end"
        assert reply.attrib["Destination"] == IDP + "/end"
        assert reply.find(f".//{{{P}}}StatusCode").attrib["Value"] == SUCCESS
        return query

    def settings(sp, idp):
        return dict(entity=SP, acs=SP + "/receive", logout=SP + "/logout", idp_entity=ISSUER,
                    idp_xml=descriptor(idp), cert=sp.cert.read_text(), key=sp.key.read_text(), format=NAME_FORMAT)

    pending, saved = None, None
    idp, sp = Key(folder, certificate, "idp"), Key(folder, certificate, "sp")
    def traditional(key):
        # Exercise PKCS#1 and SEC1 as well as the default PKCS#8 format.
        raw = subprocess.check_output(["openssl", "pkey", "-in", key.key, "-traditional"], text=True)
        assert raw.startswith("-----BEGIN EC PRIVATE KEY" if key.width else "-----BEGIN RSA PRIVATE KEY")
        config["key"] = raw
        login(key)
        config["key"] = key.key.read_text()

    def trailing(pem):
        parts = pem.strip().splitlines()
        body = base64.b64decode("".join(parts[1:-1]), validate=True)
        return "\n".join([parts[0], b64(body + b"\x00"), parts[-1]])

    config = settings(sp, idp)
    traditional(sp)
    login(sp)
    state = "π" * 40
    bound = json.loads(call("relay", state))
    unique = json.loads(bound["snapshot"])
    assert unique["request_id"] != pending["request_id"] and unique["relay_state"] == state
    redirect(bound["location"], "SAMLRequest", sp, state)
    call("relay", state + "x", invalid=True)
    fields = response(idp, pending, now)
    assert finish(fields) == now + 5400
    assert finish(response(idp, pending, now, outer=False, session=False, bits=384)) == 0
    assert finish(response(idp, pending, now, bits=512), idp_xml=descriptor(idp, True, previous=sp)) == now + 5400
    query = logout(idp, sp, "back + home / π")
    logout(idp, sp, None)

    # Independently signed messages with an incompatible destination,
    # subject, time window, issuer or session policy must be rejected.
    for values in (dict(audience=IDP), dict(audience=""), dict(issuer=SP), dict(recipient=SP + "/other"),
                   dict(reference="_other"), dict(expiry=now), dict(valid_from=now + 3600),
                   dict(session_until=now), dict(oneshot=True), dict(assertion=False)):
        finish(response(idp, pending, now, **values), invalid=True)
    finish(fields, invalid=True, idp_xml=descriptor(sp))
    for altered in (fields + fields[:1], fields + fields[1:], fields[:1], fields[1:],
                    [["RelayState", "another"], fields[1]], [["SAMLResponse", ""], fields[0]]):
        finish(altered, invalid=True)
    for values in (dict(acs_binding="redirect"), dict(acs_url=SP + "/elsewhere"), dict(request_id="_other"),
                   dict(required_authn_context_class_refs=["unavailable"]), dict(idp_entity_id=SP)):
        finish(fields, invalid=True, snapshot=json.dumps({**pending, **values}))
    for doc in ("<broken>", "<root/>", "<a/><b/>", "<x a='1' a='2'/>", "<a ID='one'><b ID='one'/></a>",
                "<x xmlns:q='urn:test' xmlns:t='urn:test' q:a='1' t:a='1'/>", "<a>&unknown;</a>",
                "<x>&#0;</x>", "<x:root/>", "<!DOCTYPE a><a/>"):
        finish([fields[0], ["SAMLResponse", b64(doc.encode())]], invalid=True)
    for wrong in (query.split("&Signature=")[0], query + "&RelayState=other",
                  logout_request(sp, now, None), logout_request(idp, now - 600, None, expires=False),
                  logout_request(idp, now - 600, None), logout_request(idp, now, None, destination=IDP)):
        call("logout", wrong, invalid=True)
    call("login", invalid=True, idp_entity=SP)
    call("login", invalid=True, idp_xml=descriptor(idp).replace(IDP + "/login", "http://idp.example.test/"))
    call("metadata", invalid=True, acs="http://sp.example.test/receive")
    call("metadata", invalid=True, key="")
    call("metadata", invalid=True, key=idp.key.read_text())
    call("metadata", invalid=True, key=trailing(sp.key.read_text()))
    call("metadata", invalid=True, cert=trailing(sp.cert.read_text()))
    for name, options in [("small", ["-newkey", "rsa:1024"]),
                          ("other-curve", ["-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:secp256k1"])]:
        cert, secret = folder / (name + ".crt"), folder / (name + ".key")
        subprocess.run(["openssl", "req", "-x509", "-nodes", "-days", "1", "-subj", "/CN=test",
                        *options, "-out", cert, "-keyout", secret], check=True, stderr=subprocess.PIPE)
        call("metadata", invalid=True, cert=cert.read_text(), key=secret.read_text())

    # SP signing is optional for SSO. The assertion must still be signed.
    config.update(cert="", key="")
    login(None)
    assert finish(response(idp, pending, now, outer=False)) == now + 5400
    call("login", invalid=True, idp_xml=descriptor(idp, True))
    call("logout", query, invalid=True)

    for width in (32, 48, 66):
        provider = Key(folder, certificate, "issuer" + str(width), width)
        client_key = Key(folder, certificate, "service" + str(width), width)
        config = settings(client_key, provider)
        call("metadata", invalid=True, key=provider.key.read_text())
        traditional(client_key)
        login(client_key)
        for bits in (256, 384, 512):
            assert finish(response(provider, pending, now, bits=bits)) == now + 5400
        logout(provider, client_key, "end")
    print(f"Local SAML passed {calls - rejects} calls and {rejects} rejection checks")
