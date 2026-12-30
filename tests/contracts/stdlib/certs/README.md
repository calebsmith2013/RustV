# Public certificate fixtures

The [RustV policy tests](../cert_policy.rv) and [TLS adapter tests](../../certificate_device.rv)
share a small Ed25519 chain created for these tests. The certificates are
valid from 2025 to 2035. Both lists cover the same leaf distribution point
and expire at the start of 2030. The tests supply their own clock and roots.
No private key is stored here.

| File | Purpose |
| --- | --- |
| [root.der](root.der) | Test trust anchor |
| [issuer.der](issuer.der) | Issuer limited to the example.test subtree and 192.0.2.0/24 |
| [peer.der](peer.der) | TLS server with serial 128, two DNS names, one IP address, a URI and synthetic log metadata |
| [clear.der](clear.der) | Empty signed revocation list |
| [revoked.der](revoked.der) | Signed list revoking serial 128 as superseded |
| [message.sig](message.sig) | Signature over the ASCII bytes of `certificate fixture` with no newline |

You can check the chain independently with OpenSSL from the repository root.
The second verification should report a revoked certificate.

```sh
fixtures=tests/contracts/stdlib/certs
mkdir -p build/cert-test
for name in root issuer peer
do
    openssl x509 -inform der -in "$fixtures/$name.der" -out "build/cert-test/$name.pem"
done
for list in clear revoked
do
    openssl crl -inform der -in "$fixtures/$list.der" -out "build/cert-test/$list.pem"
    openssl verify -attime 1767225600 -CAfile build/cert-test/root.pem \
        -untrusted build/cert-test/issuer.pem -CRLfile "build/cert-test/$list.pem" \
        -crl_check -purpose sslserver -verify_hostname example.test build/cert-test/peer.pem
done
```
