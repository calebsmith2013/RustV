# SAML service provider

[The client](lib.rv) provides metadata, login, completion and logout.
[The XML reader](xml.rv) and [profile checks](profile.rv) restrict which
messages it accepts. [Signature selection](signature.rv), [verification](verify.rv)
and [signing](sign.rv) keep the protocol checks separate from OpenSSL calls.

Consult the [client guide](../README.md) for the supported bindings and
certificate requirements. Run `make check-service-clients` to test signed
messages and rejected inputs.
