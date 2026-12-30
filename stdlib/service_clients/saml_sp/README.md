# SAML service provider

[The client](lib.rv) provides metadata, login, completion and logout.
[The XML reader](xml.rv) and [profile checks](profile.rv) restrict which
messages it accepts. [Signature selection](signature.rv) and [verification](verify.rv)
use the SDK's [certificate parser](../../certificate_checks/lib.rv) and
[signing handles](../../tls_provider/provider_messages.rv). The application
supplies trusted signing certificates in its configuration.

Consult the [client guide](../README.md) for the supported bindings and
certificate requirements. Run `make check-service-clients` to test signed
messages and rejected inputs.
