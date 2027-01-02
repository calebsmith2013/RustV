# Compute SDK checks

[The tensor program](tensors.rv) compares individual operations and mixed
chains against the standard tensor operations. It checks pass counts,
broadcasting, overflow, recovery and reuse of immutable parameter ranges.
A 4,194,243-element row crosses the 65,535-group boundary during a filter.
The [grid checks](buffers.rv) test that split and the largest legal shapes
without allocating the tensors.
It rejects both signs of the binary32 overflow midpoint and checks for a
single invalid input or output at several positions in a 33-element buffer.
The CPU test adds negative zero to preserve both signed zeroes, then
compares conversion and readback with the standard math operations bit
for bit. It covers subnormals and rounding ties across the exponent range.
The optional `--pocl-trace` check matches the cold, warm and changed-bias
calls in `chain` against the OpenCL driver's event log.

The [mixed chain program](chains.rv) generates 160 sequences from a fixed
seed, checks every output against an independent double-precision reference
and repeats each sequence on the same session. It runs the steps again
with a resident input and a varying split point between calls, including
splits inside a fused layer. Each sequence also runs as a graph with
one node per step and a varying intermediate output.

[Graph checks](graphs.rv) exercise recording errors, shared and reshaped
outputs, changed weights, residual additions, arithmetic errors on
either input to a sum, slot growth and cancelled tasks. The same plan
runs across two sessions. One fixture keeps a result from 64 destinations
through several replays. Another compares 12 networks of overlapping
joins with exact integer references.

With `--pocl-trace` the SDK test runs the [signal graph](../../../examples/ai/compute_graph.rv)
and checks for one cold weight write, two replays with four dispatches
each and reuse of the same five input and branch buffers.

The [resident checks](resident.rv) keep a checkpoint while iterating,
branch with different weights, change shapes and mix in unrelated
one-shot calls. A vector bias and a vertical filter check row and plane
boundaries within a workgroup. The tests also cover cancellation,
concurrent readers, out-of-range inputs and propagation of arithmetic
failures across calls.
On PoCL, `--pocl-trace` checks the device buffer IDs for the first 128
applications. Two tensors alternate for 64 steps. Saving the first
checkpoint requires one more buffer. The [signal example](../../../examples/ai/compute_resident.rv)
adds an independent check of all writes, reads and device copies for
two branches that share an input and reuse a filter.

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
[single executable](clients.rv) with bcrypt, HS256, a CPU tensor product and graph replay.
It compares every inherited dependency with the unmodified input kit.

Run the storage checks alone with
`build/rustv1 test stdlib/compute/geometry.rv stdlib/compute/graph.rv tests/programs/compute/buffers.rv`.
They exercise both alternating allocations through 64 passes and simulate
128 branch layouts using node IDs to detect overwritten results.

Run the optional [resident size checks](resident_limits.rv) on a host
and device with enough memory for several 64 MiB tensors and a 128 MiB
parameter buffer. They include a one-row pointwise pass and a one-column
filter at the tensor limit, reject an oversized product and verify that
a rejected parameter list leaves the maximum-size cache usable across
resident calls and graph replays.

```sh
build/compute-sdk/rustv build --sdk-only -O tests/programs/compute/resident_limits.rv -o build/compute-resident-limits
build/compute-resident-limits cpu
SDL_VIDEO_DRIVER=offscreen build/compute-resident-limits vulkan
```

Run the [Loupe and atlas checks](loupe_sheets.rv) from the repository
root with an installed compute kit. One test splits the trained output
matrix into two heads that predict the top and bottom rows of a tile.
They share twelve resident features per pixel. The test checks transfers
and compares all 32,768 subpixels against the double-precision graph.
It checks that the two heads also match across two graph replays.
Another compares every sample and border flag with direct sampling for
25 shapes, each with three planes. It checks rejection of pixels outside
the unit range. The atlas test compares both packed sprite sheets byte
for byte with Loupe's tiled, double-precision exports. This stronger
check is specific to the Petal Post and Reef Roll fixtures. Other images
or drivers can round differently. Set `RUSTV_TEST_COMPUTE` to `vulkan`,
`opencl` or `opencl-cpu` to test a particular backend.

```sh
build/compute-sdk/rustv test examples/ai/compute_loupe.rv examples/ai/loupe.rv examples/ai/loupe_samples.rv tests/programs/compute/loupe_sheets.rv
```

To inspect just the two heads on a PoCL CPU with text tracing, run

```sh
RUSTV_TEST_COMPUTE=opencl-cpu POCL_TRACING=text POCL_TRACING_OPT=build/compute-heads.log \
  build/compute-sdk/rustv test --filter test_compute_heads examples/ai/compute_loupe.rv \
    examples/ai/loupe.rv examples/ai/loupe_samples.rv tests/programs/compute/loupe_sheets.rv
```

Look for the queued events in `build/compute-heads.log`. Separate calls
write 18,192 bytes of shared weights and 96 bytes per head. The first
replay writes all 18,384 bytes at once. The second has no writes.
Each replay dispatches four kernels before two 65,540-byte reads.
Those reads include one status word per output.
