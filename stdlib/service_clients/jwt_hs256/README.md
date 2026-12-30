# Signed JSON tokens

[The token client](lib.rv) signs JSON objects and verifies compact
HS256 tokens with an expiration time. Applications choose the expected
issuer and subject. See [signed JSON](../README.md#signed-json) for the
claim requirements.

Run `make check-service-clients` to exercise [the token cases](../../../tests/programs/service_clients/tokens.rv).
