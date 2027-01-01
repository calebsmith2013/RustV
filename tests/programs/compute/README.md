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

The [trained Loupe example](../../../examples/ai/compute_loupe.rv) checks
all twelve feature channels through a three-pass chain. It compares thin
inputs and a batch of 128 masks with the original graph, including the
mean squared error after reducing the prediction to the source size.
The SDK test checks the warm byte counts and the offline application build.
With `--pocl-trace` it also checks all four predictions in the driver log.
The three matrices and two biases require one 18,384-byte write in total.
Each prediction has one input write, three dispatches and one final read.

Run `make check-compute` from the repository root for CPU coverage.
[The SDK test](../../sdk/compute.py) also runs explicit backends in
a [Linux compute kit](../../../docs/toolchain.md#build-a-linux-compute-sdk).
See the [trace commands](../../../PROJECT-CONTEXT/compute.md#reproduce)
to check the installed kit with local devices. The `--trace` option needs
`strace` and a host `rustc` on `PATH`. It checks for one Rust compiler
invocation per successful application build and none during fast checks
or when the base SDK rejects the missing compute package.

With `--base build/clients-sdk` the SDK test checks the
[host dependency index](client_index.rv) and links a
[single executable](clients.rv) with bcrypt, HS256 and a CPU tensor product.
It compares every inherited dependency with the unmodified input kit.

Run the storage checks alone with
`build/rustv1 test stdlib/compute/geometry.rv tests/programs/compute/buffers.rv`.
They exercise both alternating allocations through 64 passes without
requiring a device.

Run the [strict atlas comparison](loupe_sheets.rv) from the repository
root with an installed compute kit. The first test compares every sample
and border flag with direct sampling for 25 shapes, each with three
planes. It also checks rejection of pixels outside the unit range.
The second compares both packed sprite sheets byte for byte with Loupe's
tiled, double-precision exports. This stronger
check is specific to the Petal Post and Reef Roll fixtures. Other images
or drivers can round differently. Set `RUSTV_TEST_COMPUTE` to `vulkan`,
`opencl` or `opencl-cpu` to test a particular backend.

```sh
build/compute-sdk/rustv test examples/ai/compute_loupe.rv examples/ai/loupe.rv examples/ai/loupe_samples.rv tests/programs/compute/loupe_sheets.rv
```
