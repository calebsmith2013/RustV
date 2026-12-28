# Linux service providers

[Service SDK builds](../../../docs/toolchain.md#build-a-linux-service-sdk)
link the system OpenSSL 3 ABI. The ordinary command SDK omits these
providers. The full SDK keeps its own provider selection.

- [tls.rv](tls.rv) builds TLS configurations, checks trust roots and owns
  certificate and key references. Configuration is complete before sharing.
- [identity.rv](identity.rv) connects the RustV client and server identity
  types to those configurations. Existing sessions keep their snapshot.
- [stream.rv](stream.rv) moves bounded encrypted records between memory
  BIOs and the RustV socket reactor. Each operation and its error lookup
  run on the same worker before any yield. No socket moves into OpenSSL.
- [crypto.rv](crypto.rv) uses the provider for randomness, authenticated
  encryption, comparison and signing. The public modules retain their
  existing key and message formats.

Run `make check-service-sdk` from the repository root. The
[transport tests](../../../tests/programs/network/service_tls.rv) use
temporary identities and local sockets. The SDK tests also run HTTPS
against an independent peer.
