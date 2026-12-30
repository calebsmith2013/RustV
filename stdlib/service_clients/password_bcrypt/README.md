# Password hashing

[The password client](lib.rv) generates a fresh salt for each bcrypt
digest and accepts a work factor from the caller. The verifier separates
a password mismatch from an invalid digest. Read the
[password guide](../README.md#password-verification) before choosing a cost.

Run `make check-service-clients` for the [password cases](../../../tests/programs/service_clients/passwords.rv).
