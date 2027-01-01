# Compute SDK checks

[The tensor program](tensors.rv) compares matrix products and filters
against the standard tensor operations. It also checks invalid inputs
and repeated calls with the same session.

Run `make check-compute` from the repository root for CPU coverage.
[The SDK test](../../sdk/compute.py) also runs explicit backends in
a [Linux compute kit](../../../docs/toolchain.md#build-a-linux-compute-sdk).
See the [trace commands](../../../PROJECT-CONTEXT/compute.md#reproduce)
to check the installed kit with local devices.
