# Compute SDK checks

[The tensor program](tensors.rv) compares individual operations and mixed
chains against the standard tensor operations. It checks pass counts,
broadcasting, overflow, recovery and reuse of immutable parameter ranges.
It rejects both signs of the binary32 overflow midpoint and checks for a
single invalid input or output at several positions in a 33-element buffer.
The CPU test adds negative zero to preserve both signed zeroes, then
compares conversion and readback with the standard math operations bit
for bit. It covers subnormals and rounding ties across the exponent range.
The optional `--pocl-trace` check matches the cold, warm and changed-bias
calls in `chain` against the OpenCL driver's event log.

The [mixed chain program](chains.rv) generates 160 sequences from a fixed
seed, checks every output against an independent double-precision reference
and repeats each sequence on the same session.

The [template classifier](../../../examples/ai/compute_marks.rv) checks
the winning label and vote on 64 clean marks and all 4,096 variants with
one flipped pixel. Its two passes keep the template scores on the device.

Run `make check-compute` from the repository root for CPU coverage.
[The SDK test](../../sdk/compute.py) also runs explicit backends in
a [Linux compute kit](../../../docs/toolchain.md#build-a-linux-compute-sdk).
See the [trace commands](../../../PROJECT-CONTEXT/compute.md#reproduce)
to check the installed kit with local devices.

Run the storage checks alone with
`build/rustv1 test stdlib/compute/geometry.rv tests/programs/compute/buffers.rv`.
They exercise both alternating allocations through 64 passes without
requiring a device.
