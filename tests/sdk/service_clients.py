# SPDX-License-Identifier: GPL-3.0-only
"""Check the opt-in host SDK with temporary test identities and only loopback connections."""
import argparse
import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[2]
SDK = ROOT / "build/clients-sdk"
PROGRAMS = ROOT / "tests/programs/service_clients"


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


def loopback_tls(folder, *, address="127.0.0.1"):
    """An ephemeral CA and a server certificate valid only for this test listener."""
    import ssl

    ca, issuer = certificate(folder, "root")
    key, request = folder / "loopback.key", folder / "loopback.csr"
    leaf, extensions = folder / "loopback.crt", folder / "loopback.ext"
    extensions.write_text(f"subjectAltName=IP:{address}\nbasicConstraints=CA:FALSE\n"
                          "extendedKeyUsage=serverAuth\n")
    subprocess.run(["openssl", "req", "-new", "-newkey", "rsa:2048", "-nodes", "-subj",
                    "/CN=loopback", "-keyout", key, "-out", request], check=True, stderr=subprocess.PIPE)
    subprocess.run(["openssl", "x509", "-req", "-in", request, "-CA", ca, "-CAkey", issuer,
                    "-CAcreateserial", "-days", "1", "-extfile", extensions, "-out", leaf],
                   check=True, stderr=subprocess.PIPE)
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(leaf, key)
    return context, ca


def mail_submission(folder):
    """Serve only loopback sockets and parse the SDK's wire output independently."""
    import base64
    from email import policy
    from email.parser import Parser
    import socket
    import ssl

    client = folder / "smtp"
    implicit = folder / "implicit"
    source = ROOT / "stdlib/service_clients/mail_smtp/lib.rv"
    subprocess.run([SDK / "rustv1", "build", "--sdk-only", PROGRAMS / "smtp.rv", "-o", client],
                   check=True)
    subprocess.run([SDK / "rustv1", "build", "--sdk-only", source, PROGRAMS / "implicit.rv",
                    "-o", implicit], check=True)
    context, ca = loopback_tls(folder)
    settings = dict(host="127.0.0.1", port="465", domain="local.example.test", ca=str(ca),
                    sender='"Team, Å" <team@example.test>', username="example", password="fixture")
    submit = dict(to="Project <target@example.test>", subject="Mail 🧭 " + "λ" * 120,
                  body="Alpha\r\n.\n..Beta\ré\n" + "雪" * 150)

    def request(action, config, **fields):
        return json.dumps(dict(action=action, settings=json.dumps(config), **(submit | fields))) + "\n"

    invalid = "Invalid SMTP settings"
    failed = "SMTP connection check failed"
    delivery = "Email delivery failed"
    with socket.socket() as reserved:
        # An unused loopback port keeps invalid inputs separate from any local service.
        reserved.bind(("127.0.0.1", 0))
        inputs = settings | dict(port=str(reserved.getsockname()[1]))
        malformed = folder / "malformed.pem"
        malformed.write_text("-----BEGIN CERTIFICATE-----END CERTIFICATE-----")
        bundle = folder / "bundle.pem"
        bundle.write_bytes(ca.read_bytes() * 2)
        cases = [
            (request("verify", list(inputs.values())), invalid),
            (request("verify", inputs | dict(ca=str(malformed))), invalid),
            (request("verify", inputs | dict(ca=str(bundle))), invalid),
            (request("verify", inputs | dict(username="", password="")), "SMTP credentials required"),
            (request("verify", inputs | dict(port="65536")), invalid),
            (request("verify", inputs | dict(domain="two words")), invalid),
            (request("verify", inputs | dict(host="a/b")), invalid),
            (request("verify", inputs | dict(ca=str(folder))), invalid),
            (request("verify", inputs | dict(sender="x\r\nb@example.test")), invalid),
            (request("send", inputs | dict(password="")), delivery),
            (request("send", inputs, subject="line\nnext"), delivery),
        ]
        for address in ["none", "a..b@example.test", "<test@>", "a@-test", "a@b, c@d",
                        "a@b>\r\nRCPT TO:<c@d", '"unclosed <a@b>', "x" * 65 + "@example.test"]:
            cases.append((request("send", inputs, to=address), delivery))
        output = subprocess.check_output([client], input="".join(a for a, _ in cases), text=True, timeout=15)
        assert output.splitlines() == [b for _, b in cases]

    def line(peer):
        data = bytearray()
        while not data.endswith(b"\r\n"):
            octet = peer.recv(1)
            assert octet and len(data) < 1000, "incomplete or oversized client line"
            data.extend(octet)
        return bytes(data[:-2])

    def greeting(peer, config):
        assert line(peer) == b"EHLO " + (config["domain"] or "[127.0.0.1]").encode()

    def plain(peer, scenario, config):
        peer.sendall(b"220-local\r\n220 ready\r\n")
        greeting(peer, config)
        if scenario == "missing":
            peer.sendall(b"250-STARTTLS\r\n250 AUTH PLAIN\r\n")
        elif scenario == "mixed":
            peer.sendall(b"250-relay\r\n251 STARTTLS\r\n")
        elif scenario == "oversize":
            peer.sendall(b"250-" + b"a" * 507 + b"\r\n250 STARTTLS\r\n")
        elif scenario == "bare-lf":
            peer.sendall(b"250-relay\n250 STARTTLS\r\n")
        elif scenario == "too-many":
            peer.sendall(b"250-x\r\n" * 128 + b"250 STARTTLS\r\n")
        else:
            peer.sendall(b"250-relay\r\n250-AUTH PLAIN LOGIN\r\n250 StArTtLs\r\n")
            assert line(peer) == b"STARTTLS"
            if scenario != "refused":
                peer.sendall(b"220 Begin TLS\r\n")
                return True
            peer.sendall(b"454 unavailable\r\n")
        assert peer.recv(1) == b""
        return False

    def data(peer, scenario, fields):
        international = scenario == "utf8"
        suffix = b" SMTPUTF8" if international else b""
        assert line(peer) == b"MAIL FROM:<team@example.test>" + suffix
        peer.sendall(b"250 sender\r\n")
        recipient = "雪" if international else "target"
        assert line(peer) == f"RCPT TO:<{recipient}@example.test>".encode()
        if scenario == "recipient":
            peer.sendall(b"550 private detail\r\n")
            return
        peer.sendall(b"251 forward\r\n")
        assert line(peer) == b"DATA"
        peer.sendall(b"354 ready\r\n")
        wire = []
        while (chunk := line(peer)) != b".":
            wire.append(chunk)
        text = (b"\r\n".join(wire) + b"\r\n").decode("utf-8")
        message = Parser(policy=policy.SMTPUTF8).parsestr(text)
        assert not message.defects and message["Date"].datetime.utcoffset().total_seconds() == 0
        assert message["From"].addresses[0].display_name == "Team, Å"
        assert message["To"].addresses[0].addr_spec == f"{recipient}@example.test"
        assert str(message["Subject"]) == fields["subject"]
        assert message.get_content_type() == "text/plain" and message.get_content_charset() == "utf-8"
        assert all(len(chunk) <= 76 for chunk in wire[wire.index(b"") + 1:])
        expected = fields["body"].replace("\r\n", "\n").replace("\r", "\n").replace("\n", "\r\n")
        assert message.get_payload(decode=True) == expected.encode()
        peer.sendall(b"250 accepted\r\n")

    def encrypted(peer, scenario, config, action, fields):
        if scenario == "implicit":
            peer.sendall(b"220 relay ready\r\n")
        greeting(peer, config)
        if scenario == "changed":
            peer.sendall(b"250-relay\r\n250 SIZE 90000\r\n")
            assert peer.recv(1) == b""
            return
        methods = b"LOGIN" if scenario == "login" else b"LOGIN PLAIN"
        peer.sendall(b"250-" + b"x" * 506 + b"\r\n250-8BITMIME\r\n250-AUTH ")
        options = b"8BITMIME" if scenario == "ascii" else b"SMTPUTF8"
        peer.sendall(methods + b"\r\n250 " + options + b"\r\n")
        if config["username"]:
            user, password = config["username"].encode(), config["password"].encode()
            if scenario == "login":
                assert line(peer) == b"AUTH LOGIN"
                peer.sendall(b"334 VXNlcm5hbWU6\r\n")
                assert base64.b64decode(line(peer), validate=True) == user
                peer.sendall(b"334 UGFzc3dvcmQ6\r\n")
                assert base64.b64decode(line(peer), validate=True) == password
            else:
                if scenario == "long":
                    assert line(peer) == b"AUTH PLAIN"
                    peer.sendall(b"334 \r\n")
                    token = line(peer)
                else:
                    command = line(peer)
                    assert command.startswith(b"AUTH PLAIN ")
                    token = command[11:]
                assert base64.b64decode(token, validate=True) == b"\0" + user + b"\0" + password
            if scenario == "rejected":
                peer.sendall(b"535 private detail\r\n")
                return
            peer.sendall(b"235 authenticated\r\n")
        if scenario == "ascii":
            assert peer.recv(1) == b""
            return
        if action == "send":
            data(peer, scenario, fields)
            if scenario == "recipient":
                return
        else:
            assert line(peer) == b"NOOP"
            peer.sendall(b"250\r\n")
        assert line(peer) == b"QUIT"

    def serve(listener, scenario, config, action, fields):
        plain_socket, _ = listener.accept()
        with plain_socket:
            plain_socket.settimeout(6)
            if scenario != "implicit" and not plain(plain_socket, scenario, config):
                return
            try:
                tls = context.wrap_socket(plain_socket, server_side=True)
            except ssl.SSLError:
                assert scenario == "untrusted"
                return
            with tls:
                assert scenario != "untrusted"
                encrypted(tls, scenario, config, action, fields)

    def run(scenario, action="verify", expected="ok", **changes):
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            listener.listen(1)
            listener.settimeout(8)
            port = str(listener.getsockname()[1])
            config = settings | dict(port=port) | changes
            fields = submit.copy()
            if scenario in ("utf8", "ascii"):
                fields.update(to="雪@example.test")
            if scenario == "empty":
                fields.update(subject="", body="")
            command = client
            frame = request(action, config, **fields)
            if scenario == "implicit":
                command, frame = implicit, json.dumps(settings) + "\n" + port + "\n"
            with subprocess.Popen([command], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  text=True) as proc:
                try:
                    proc.stdin.write(frame)
                    proc.stdin.close()
                    serve(listener, scenario, config, action, fields)
                    assert proc.wait(timeout=12) == 0
                    assert proc.stdout.read().strip() == expected, scenario
                finally:
                    if proc.poll() is None:
                        proc.kill()

    for name in ["missing", "mixed", "oversize", "bare-lf", "too-many", "refused", "changed"]:
        run(name, expected=failed)
    run("untrusted", expected=failed, ca="")
    run("rejected", expected="SMTP authentication rejected (535)")
    run("implicit")
    run("login", domain="")
    run("long", password="a" * 384)
    run("delivery", "send")
    run("empty", "send", username="", password="")
    run("recipient", "send", delivery)
    run("utf8", "send")
    run("ascii", "send", delivery)
    print(f"Local SMTP passed 17 sessions and {len(cases)} input checks")


def directory_bind(folder):
    """Verify LDAPv3 BER against an independent loopback-only directory fixture."""
    import socket
    import ssl

    client = folder / "directory"
    subprocess.run([SDK / "rustv1", "build", "--sdk-only", PROGRAMS / "directory.rv", "-o", client],
                   check=True)
    home = folder / "ldap"
    home.mkdir()
    context, ca = loopback_tls(home)
    # A verify-only client closes as soon as the handshake succeeds.
    # Suppress post-handshake ticket writes while checking for application bytes.
    context.num_tickets = 0
    wrong = home / "wrong"
    wrong.mkdir()
    different_name, _ = loopback_tls(wrong, address="127.0.0.2")
    legacy = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    legacy.maximum_version = ssl.TLSVersion.TLSv1_2
    legacy.load_cert_chain(home / "loopback.crt", home / "loopback.key")
    # Issue different certificates for the same key and IP. A key match
    # cannot authorize a rotated leaf, an expired leaf or the wrong purpose.
    rejected = {"wrong-name": different_name, "wrong-leaf": context}
    state = home / "issuer"
    state.mkdir()
    (state / "index").touch()
    (state / "serial").write_text("20\n")
    (state / "index.attr").write_text("unique_subject = no\n")
    for scenario, purpose, usage, extra in (
            ("rotated", "serverAuth", "digitalSignature", []),
            ("client-purpose", "clientAuth", "digitalSignature", []),
            ("wrong-usage", "serverAuth", "keyEncipherment", []),
            ("expired", "serverAuth", "digitalSignature",
             ["-startdate", "20090101000000Z", "-enddate", "20100101000000Z"])):
        (state / "ca.cnf").write_text(
            "[ca]\ndefault_ca=test\n[test]\ndatabase=issuer/index\nserial=issuer/serial\n"
            "certificate=root.crt\nprivate_key=root.key\nnew_certs_dir=issuer\ndefault_days=1\n"
            "default_md=sha256\npolicy=subject\nunique_subject=no\nx509_extensions=leaf\n"
            "[subject]\ncommonName=supplied\n[leaf]\nbasicConstraints=CA:FALSE\n"
            f"subjectAltName=IP:127.0.0.1\nextendedKeyUsage={purpose}\nkeyUsage={usage}\n")
        subprocess.run(["openssl", "ca", "-config", "issuer/ca.cnf", "-batch", "-notext", *extra,
                        "-in", "loopback.csr", "-out", scenario + ".crt"], check=True, cwd=home,
                       stderr=subprocess.PIPE)
        provider = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        provider.load_cert_chain(home / (scenario + ".crt"), home / "loopback.key")
        rejected[scenario] = provider
    leaf = home / "loopback.crt"
    account = dict(action="bind", principal="cn=Demo,dc=example", password="example" * 30,
                   login="Name(*)\\\0☃", attribute="uid", base="dc=example", ca=str(ca), peer="")
    identity = dict(email="team@example.test", fullname="Test 雪")
    accepted = "=" + json.dumps(identity, ensure_ascii=False, separators=(",", ":"))
    offline = "Directory unavailable"
    failed = "Directory search failed"
    pinned = "Directory identity verification failed"
    invalid = "Invalid directory endpoint"

    def field(tag, value, *, padded=False):
        size = len(value)
        if padded:
            length = b"\x84" + size.to_bytes(4, "big")
        elif size < 128:
            length = bytes([size])
        else:
            width = (size.bit_length() + 7) // 8
            length = bytes([128 + width]) + size.to_bytes(width, "big")
        return bytes([tag]) + length + value

    def string(value):
        return field(4, value.encode())

    def envelope(number, tag, data, *, padded=False):
        return field(48, field(2, bytes([number])) + field(tag, data), padded=padded)

    def result(number, tag, code=0, extra=b""):
        return envelope(number, tag, field(10, bytes([code])) + string("") +
                        string("fixture detail") + extra)

    def entry():
        def attribute(name, *values):
            choices = field(49, b"".join(string(value) for value in values))
            return field(48, string(name) + choices)

        values = (attribute("CN", identity["fullname"], "Alternate") +
                  attribute("mail", identity["email"]) + attribute("unused", "padding" * 2500))
        return envelope(3, 100, string(account["principal"]) + field(48, values), padded=True)

    def exact(peer, count):
        data = bytearray()
        while len(data) < count:
            part = peer.recv(count - len(data))
            assert part, "unexpected LDAP EOF"
            data.extend(part)
        return bytes(data)

    def expect(peer, packet):
        assert exact(peer, len(packet)) == packet, "LDAP request differs from expected wire format"

    def no_request(peer):
        try:
            assert peer.recv(1) == b""
        except (ConnectionResetError, ssl.SSLEOFError):
            pass

    def session(peer, scenario, config):
        if config["action"] == "verify" or scenario in rejected:
            no_request(peer)
            return
        credentials = field(2, b"\x03") + string(config["principal"]) + field(128, config["password"].encode())
        expect(peer, envelope(2, 96, credentials))
        if scenario == "other-id":
            peer.sendall(result(1, 97))
            return
        if scenario == "no-length":
            peer.sendall(b"\x30\x80")
            return
        if scenario == "overflow":
            peer.sendall(b"\x30\x84\x01\x00\x00\x00")
            return
        if scenario == "not-bind":
            peer.sendall(result(2, 101))
            return
        if scenario == "protocol":
            peer.sendall(result(2, 97, 2))
            return
        refused = scenario == "rejected"
        bound = result(2, 97, 49 if refused else 0)
        peer.sendall(bound[:1])
        peer.sendall(bound[1:])
        if not refused and config["base"]:
            limits = b"\x0a\x01\x02\x0a\x01\x00\x02\x01\x02\x02\x01\x06\x01\x01\x00"
            equality = field(163, string(config["attribute"]) + string(config["login"]))
            names = field(48, string("cn") + string("mail"))
            expect(peer, envelope(3, 99, string(config["base"]) + limits + equality + names))
            if scenario == "search-error":
                peer.sendall(result(3, 101, 50))
                return
            if scenario == "malformed":
                peer.sendall(envelope(3, 100, string("name") + b"\x30\x02\x30"))
                return
            if scenario == "empty":
                data = b""
            elif scenario == "multiple":
                data = entry() * 2
            else:
                data = entry()
            peer.sendall(data + result(3, 101))
        expect(peer, envelope(4, 66, b""))

    def serve(listener, config, scenario):
        sock, _ = listener.accept()
        with sock:
            sock.settimeout(7)
            if config["url"].startswith("ldap://"):
                oid = b"1.3.6.1.4.1.1466.20037"
                expect(sock, envelope(1, 119, field(128, oid)))
                if scenario == "refused":
                    sock.sendall(result(1, 120, 52))
                    no_request(sock)
                    return
                if scenario == "other-response":
                    sock.sendall(result(1, 120, extra=field(138, b"1.2.3")))
                    no_request(sock)
                    return
                sock.sendall(result(1, 120, extra=field(138, oid)))
            try:
                server = legacy if scenario == "tls12" else rejected.get(scenario, context)
                tls = server.wrap_socket(sock, server_side=True)
            except (ssl.SSLError, ConnectionResetError):
                # The client can withhold its last handshake flight after it has
                # checked the server certificate but before sending any bind.
                assert scenario == "untrusted" or scenario in rejected
                return
            with tls:
                assert scenario != "untrusted"
                session(tls, scenario, config)

    def run(scenario, expected, *, scheme="ldaps", **changes):
        with socket.socket() as listener:
            listener.bind(("127.0.0.1", 0))
            listener.listen(1)
            listener.settimeout(7)
            url = f"{scheme}://127.0.0.1:{listener.getsockname()[1]}"
            config = account | dict(url=url) | changes
            with subprocess.Popen([client], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  text=True) as proc:
                try:
                    proc.stdin.write(json.dumps(config) + "\n")
                    proc.stdin.close()
                    serve(listener, config, scenario)
                    assert proc.wait(timeout=10) == 0
                    assert proc.stdout.read().strip() == expected, scenario
                finally:
                    if proc.poll() is None:
                        proc.kill()

    bad = [(dict(url=url), invalid) for url in [
        "", "ldapi:///", "https://example.test", "ldap://a@b", "ldap://a/dc=example",
        "ldap://x#fragment", "ldap://host?query", "ldap://a:70000", "ldap://a:0",
        "ldaps://a:b", "ldaps://a:", "ldaps://[127.0.0.1]", "ldaps://a b"]]
    bad += [(dict(attribute=value), "Invalid directory login attribute")
            for value in ["0uid", "u.id", "uid;", "-name", ""]]
    bad += [(dict(principal=""), "="), (dict(password=""), "="), (dict(login=""), "="),
            (dict(peer=str(leaf)), "Invalid directory trust settings"),
            (dict(ca="", peer=str(leaf), url="ldap://127.0.0.1:1"), "Invalid directory trust settings"),
            (dict(ca=str(home / "absent")), "Cannot read directory CA")]
    requests = [json.dumps(account | dict(url="ldaps://127.0.0.1:1") | changes) for changes, _ in bad]
    replies = subprocess.check_output([client], input="\n".join(requests) + "\n", text=True, timeout=10)
    assert replies.splitlines() == [answer for _, answer in bad]
    run("verify", "ok", action="verify")
    run("starttls", "ok", scheme="ldap", action="verify")
    run("refused", offline, scheme="ldap")
    run("other-response", offline, scheme="ldap")
    run("untrusted", offline, ca="")
    run("profile", accepted, scheme="ldap")
    run("no-search", '={"email":"","fullname":""}', base="")
    run("rejected", "=")
    run("empty", "=")
    run("multiple", "=")
    run("search-error", failed)
    run("malformed", failed)
    for name in ["protocol", "other-id", "no-length", "overflow", "not-bind"]:
        run(name, offline)
    run("pinned", accepted, ca="", peer=str(leaf))
    run("wrong-leaf", pinned, ca="", peer=str(ca))
    run("wrong-name", pinned, ca="", peer=str(wrong / "loopback.crt"))
    run("rotated", pinned, ca="", peer=str(leaf))
    for scenario in ("expired", "client-purpose", "wrong-usage"):
        run(scenario, pinned, ca="", peer=str(home / (scenario + ".crt")))
    run("tls12", accepted, ca="", peer=str(leaf))
    run("pinned-verify", "ok", action="verify", ca="", peer=str(leaf))
    print(f"Local LDAP passed 26 sessions and {len(bad)} input checks")


def check(folder):
    # The installed developer SDK has these packages. They are not part
    # of the portable target even when that check runs in a full SDK.
    for target in ("full", "installed", "portable"):
        checked = subprocess.run([SDK / "rustv1", "check", "--for", target, PROGRAMS / "clients.rv"],
                                 capture_output=True, text=True)
        if target == "portable":
            assert checked.returncode and "directory_auth" in checked.stderr, checked
        else:
            assert not checked.returncode, checked
    signed_json(folder)
    mail_submission(folder)
    directory_bind(folder)
    passwords = folder / "passwords"
    subprocess.run([SDK / "rustv1", "build", "--sdk-only", PROGRAMS / "passwords.rv", "-o", passwords],
                   check=True)
    subprocess.run([passwords], check=True, timeout=60)
    from service_provider import check_provider
    check_provider(folder, SDK, PROGRAMS, certificate)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sdk", type=Path, default=SDK, help="use a separately measured host SDK")
    args = parser.parse_args()
    SDK = args.sdk.resolve()
    with tempfile.TemporaryDirectory() as tmp:
        check(Path(tmp))
