# Optional service clients

These five host packages provide blocking calls for applications that use directory services, password hashes, JSON Web Tokens, SAML or SMTP. They return RustV results with short errors. Leave credentials, trust files and endpoint selection under the control of the host application. Treat configuration, signed messages, tokens and the returned profile data as sensitive.

## Build the host SDK

Use the [source build prerequisites](../../docs/toolchain.md) and the OpenSSL 3 development files. Run these commands on the host that will compile the application. On macOS with Homebrew OpenSSL, add the output of `pkg-config --variable=libdir openssl` to `LIBRARY_PATH` before linking.

```sh
make sdk-service-clients
make check-service-clients
build/clients-sdk/rustv1 build --sdk-only path/to/application -o application
```

All five packages build from the regular host SDK with no additional Cargo downloads. Only SAML signatures require the additional OpenSSL 3 provider. The protocol checks also use the OpenSSL command line and Python's standard library. The separate host SDK lives in `build/clients-sdk`. Use the same Rust toolchain for SDK and application builds. Applications only need the imports they use. Build with `--sdk-only` to reject application Cargo imports. The prebuilt release kits do not include these clients.

The packages are synchronous. Run network and expensive password operations on a worker where blocking would delay other tasks. The [client tests](../../tests/programs/service_clients/clients.rv) exercise every call. The [protocol tests](../../tests/sdk/service_clients.py) use temporary certificates, local processes and loopback sockets.

`make check-service-clients` also measures function entry in a temporary
SDK. It leaves the installed packages unchanged and writes the verified
list of functions to `build/service-clients/coverage.json`. Supply that
file to `tools/contracts.py --service-report` when checking both SDKs.

## Password verification

Import `use sdk password_bcrypt;`. Both functions take text, except the integer cost.

- `hash(password, cost)` returns a bcrypt digest with a fresh salt.
- `verify(password, digest)` returns a boolean. A malformed digest returns an error.

The RustV implementation writes [bcrypt](https://man.openbsd.org/crypt.3)
digests with a `2b` prefix, a cost from 4 to 31 and a fresh 16-byte salt.
Select a cost for your host. Only verify digests from trusted storage
because the cost in each digest controls the work done on your host.

The compatibility rule matches the previous client. Append a zero byte
to the UTF-8 password and use at most the first 72 bytes. Enforce the
72-byte limit for new passwords in the application and preserve the
policy of existing digests when migrating them.

## Signed JSON

Import `use sdk jwt_hs256;`. Use a dedicated, high-entropy key with at least 32 bytes. All arguments and successful results are text.

- `sign(claims, secret)` signs a JSON object containing an integer `exp` in Unix seconds.
- `verify(token, secret)` returns the verified JSON claims. It fixes the algorithm to HS256, requires a future expiry, checks `nbf` when present and uses zero leeway. This interface is for tokens without a target audience. The library rejects audience claims when no audience is configured.

The JWT package is written in RustV. It uses the SDK's JSON reader,
base64 codec, clock and [HMAC comparison](../../docs/api/crypto.md#cryptoverify_hmac_sha256).
Pass a compact [JWS](https://www.rfc-editor.org/rfc/rfc7515#section-7.1)
with unpadded base64url segments. Verification rejects critical extensions,
the `b64` header, repeated `alg`, `exp` or `nbf` fields and
any `aud` field. Supply `exp` and optional `nbf` as nonnegative integer Unix seconds. The allowed interval
starts at `nbf` and ends immediately before `exp`.

Decode verified claims into the application's own record and enforce issuer, subject, replay and revocation policies before authorizing a request.

## Directory authentication

Import `use sdk directory_auth;`. Supply a server endpoint with a port. Use `ldaps://` for implicit TLS or `ldap://` for required StartTLS. Supply empty strings for both trust paths to use the [SDK TLS trust roots](../../docs/api/net.md).
When migrating a `ca` setting, supply one PEM certificate for the directory.
It replaces the SDK roots. Use `peer` only with LDAPS and leave `ca`
empty in that case. Supply the exact server certificate in PEM format
through a trusted channel. Use the server's DNS name or IP address from
its subject alternative names. The [SDK checks the pin](../../docs/api/net.md#pin-one-server-certificate)
and the certificate's validity and purpose on every connection. Replace
the file when the server certificate changes, even if its key stays the same.

- `verify(url, ca, peer)` completes the TLS handshake and returns true. It sends no credentials.
- `bind(url, principal, password, login, attribute, base, ca, peer)` returns empty text for rejected credentials or an ambiguous profile. Connection and protocol failures return errors. A successful bind returns a JSON object with `fullname` and `email`. With an empty base both fields are empty and there is no search. Otherwise the client performs an escaped, single-attribute lookup of the login under the base DN and reads `cn` and `mail` from one matching entry. Select the attribute and base in trusted configuration.

## Mail submission

Import `use sdk mail_smtp;`. The settings argument is a JSON object with text fields `host`, `port`, `domain` (greeting), `sender`, `username`, `password` and `ca` (optional PEM root path). Use an empty string for an unused field. Port 465 uses implicit TLS. All other ports require StartTLS.

- `verify(settings)` verifies an authenticated connection without submitting mail. It requires a username and password.
- `send(settings, to, subject, body)` submits one plain-text message. A relay with no authentication requires both credential fields to be empty.

Both return true on success. The caller decides whether and when to retry a delivery.

The RustV client uses the [SDK TLS trust roots](../../docs/api/net.md)
when `ca` is empty. To migrate an explicit `ca` setting, supply one
PEM certificate for this relay. It replaces the default roots. Use the
bare DNS name or IP address covered by the relay certificate as `host`.
Authentication requires PLAIN or LOGIN after TLS verification.

Use one mailbox per address, with an optional display name, such as
`Project Team <team@example.test>`. International addresses require
SMTPUTF8. Subjects and display names support Unicode. The body is a
UTF-8 plain-text MIME part with CRLF line endings.

## SAML service provider

Import `use sdk saml_sp;`. Use a trusted JSON configuration object with text fields `entity`, `acs`, `logout`, `idp_entity`, `idp_xml`, `cert`, `key` and `format`. Supply a trusted, pinned identity provider metadata descriptor in `idp_xml` and a NameID format URI in `format`. The client does no metadata discovery or metadata signature verification. Never source that descriptor from the requester. The certificate and private key must both be present for signed requests and logout. Empty strings for both allow unsigned login requests. Assertions must be signed and include an audience restriction.

- `metadata(config)` returns service provider metadata XML.
- `login(config, relay)` returns JSON with a redirect `location` and a serialized pending request `snapshot`. Store the snapshot on the server, bound to the initiating browser, with a short lifetime and a one-use relay value.
- `finish(config, snapshot, fields)` consumes the saved request and the POST fields encoded as JSON pairs. Preserve duplicate fields for protocol validation.
- `logout(config, query)` receives an identity provider logout request using its original redirect query string.

The last two calls return JSON with `name`, `indexes`, `session_until`, `replay_keys`, `replay_until` and `location`. Times are Unix seconds. A zero session deadline indicates no provider deadline. Persist every replay key together atomically through the replay deadline and reject any duplicate before accepting a result. Apply your own session lifetime, respect any earlier provider deadline, and restrict logout to matching sessions. Send the returned logout redirect only after those checks.

### Supported SAML profile

Use one trusted `EntityDescriptor` for the configured identity provider.
Supply its HTTPS Redirect login endpoint and at least one signing
certificate in `KeyDescriptor`. For rollover, publish separate signing
descriptors. The first certificate of each `X509Data` is a signer.
The client honors metadata expiration. A signed request is required when
the descriptor specifies `WantAuthnRequestsSigned`.

The service emits HTTP-Redirect login requests and accepts HTTP-POST
responses. Use one signed bearer assertion with matching issuer, audience,
request ID and recipient, and a valid authentication statement. The client
also validates a response signature when present. It rejects expired data,
address-bound confirmations, encrypted assertions and one-time sessions.
For provider-initiated logout supply the original signed Redirect query
without the leading `?`. Replies use the configured `ResponseLocation` or
logout endpoint. Keep the host clock synchronized.

Use RSA keys of 2048 through 16384 bits or EC keys on P-256, P-384 or P-521.
Provide a single PEM certificate and the matching unencrypted PEM key
for signing. The service accepts SHA-256, SHA-384 and SHA-512 signatures
and reference digests. Each XML signature must reference its parent ID
and use the enveloped-signature transform followed by exclusive XML
canonicalization without comments or an inclusive prefix list.
Only configured metadata supplies verification keys.

Use UTF-8 and ASCII markup names. The profile accepts XML 1.0 text and
numeric references. Omit comments, DTDs, processing instructions and
CDATA sections. Metadata and decoded messages are each limited to 1 MiB,
32 levels and 8192 XML events. Redirect relay state is limited to 80 bytes.
A provider using a different profile must be reconfigured before migrating.
Keep the server-side pending request short-lived and consume it once.
Atomically reserve all returned replay keys before accepting a session
or acting on a logout. Never use a signed message as a source of
provider configuration.
