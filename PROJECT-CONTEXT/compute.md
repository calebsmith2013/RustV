# Optional tensor compute

Read [the Linux kit guide](../docs/toolchain.md#build-a-linux-compute-sdk)
for commands and precision. `make compute-sdk` copies a standalone command
kit into `build/compute-sdk`. `tools/build_compute_sdk.py` lowers one RustV
package, compiles any requested kernels offline, embeds them and records
archive and SPIR-V digests in `compute.json`. Keep device discovery out of
the builder and the compiler. `tools/docs_api.py` feeds the signatures to
the editor and checker alongside other optional SDK exports.
`tools/target_matrix.py` advertises this as a host package only.

Pass `--base build/clients-sdk` after `make sdk-service-clients` to use
the full host profile. `tools/compute_clients.rv` copies the client driver,
known host tools and indexed dependencies into the private stage.
The host compiler reads `packages/host-libraries.txt` at link time, so
reject an index that omits it. Reserve compute and SDL archive names
in both library directories before selecting a provider. Keep
`standalone.modules` out of this kit because its restriction to command
modules would disable host capabilities. The builder records only selected
provider archives in the new `sdk-deps.list`. Run
`python3 tests/sdk/compute.py --base build/clients-sdk` to check the
inventory, offline linking and graph replay in a combined executable.

## Boundaries

The [package guide](../stdlib/compute/README.md) links the adapters and
the shared kernel. Keep [the tensor fixtures](../tests/programs/compute/README.md)
in sync with their geometry and precision limits.

- `stdlib/compute/geometry.rv` validates the entire list of 1 to 64 steps
  before a worker touches session state. Each pass can contain a product
  or filter followed by a bias and ReLU. Any of the three can stand alone.
  Respect list order and never combine two additions. A bias broadcasts a
  scalar, a one-element vector or one value per column. Only the explicit
  `_f32` calls narrow the immutable, finite `f64` tensors.
- `lib.rv` serializes submissions per session. It packs at most 33,554,432
  distinct parameter elements into one 128 MiB buffer. Steps that use the
  same backing allocation share a slot even across reshapes. Retained Arcs
  pin the last successful parameter set. Reuse requires the same allocation
  and offset. Upload adjacent changes together and refresh all weights on
  growth. A standalone activation leaves the previous weights available.
  Always submit fresh dimensions, including after a reshape.
- `plan` records the validated element count and whether to clear rows
  on each stage. `buffer_sizes` in `geometry.rv` computes the maximum
  byte count per alternating device buffer, including the final status
  word on the correct side. `tests/programs/compute/buffers.rv` checks
  every position of the largest tensor in runs of one to 64 passes.
  Only the input, changed parameters and final output cross the host
  boundary. Multi-pass runs also send and retrieve one four-byte error
  flag. Intermediate kernels atomically flag nonfinite values. Check the
  flag and final tensor before publishing the new weight snapshot. The
  counters include the flag and exclude uniforms and device-local copies.
- `execution.rv` lists providers and selects a backend before loading a
  driver. Use the host casts in the slice callbacks in `lib.rv` to avoid
  reconstructing the exponent and significand on every transfer. Give
  `transfer_f32` fixed-size views and check the binary32 values in a single
  loop. Collect failures across the loop so the compiler can vectorize it.
  Never upload a failed input or publish a failed readback. An invalid
  input leaves the old weights usable.
  On the one-shot path, failed weight packing, dispatch or readback
  invalidates the snapshot.
  `tests/programs/compute/tensors.rv` checks all three paths, adjacent ties
  and the overflow midpoint on every provider. On CPU it also compares
  signed zeroes, subnormals and normal values bit for bit with `math.narrow`
  and `math.widen`. Run `make check-compute-coverage` after adding a file
  to the builder and the `SYNC` inventory in `tools/contract_compute.py`.
- `cpu_rows.rv` computes the row partition, accumulates products and
  applies bias and ReLU in single precision. It clips both axes before
  reading a filter tap. `cpu.rv` lends input and disjoint output slices to at
  most eight scoped workers. The builder emits the shared RustV sources into
  one module so they share the validated geometry. `make check-compute`
  covers a short final chunk and a filter larger than each batch plane.
  `geometry.rv` also computes the flattened device grid. Distinguish
  `Slot.reserve_transfer` from `Slot.reserve` so the coverage inventory
  can identify each Vulkan allocation independently.
- `vulkan.rv` uses the [SDL compute pipeline](https://wiki.libsdl.org/SDL3/SDL_CreateGPUComputePipeline)
  through the locked RustV-SDL engine profile. Open video on the main
  thread. Use [separate compute passes](https://wiki.libsdl.org/SDL3/SDL_BeginGPUComputePass)
  for dependent dispatches in one command buffer and wait for one fence.
  An 8×8 group writes a 32×32 matrix tile, an 8×8 filter tile or 64
  consecutive samples. Use the last option for pointwise passes and
  filters with fewer than eight columns or eight rows across all planes.
  Pass the sample count in `kernel_size.w` for linear indexing and zero
  for tiles. Check vector bias, plane padding and both dispatch axes
  when changing `kernels/compute.comp`.
- `opencl.rv` loads the ICD only on request. It checks device type,
  endianness, address width and advertised intermediate formats before
  [loading the OpenCL module](https://registry.khronos.org/OpenCL/specs/unified/refpages/man/html/clCreateProgramWithIL.html).
  An [in-order queue](https://registry.khronos.org/OpenCL/specs/unified/refpages/man/html/clCreateCommandQueue.html)
  sequences each chain and its final read or wait. Blocking uploads keep
  host slices valid through each write. Keep the two SPIR-V targets
  separate. A barrier-based product failed on partial tiles with PoCL.
  Reopen a session after a driver submission failure.

## Resident storage

Use `upload_f32`, `apply_f32` and `download_f32` when a result crosses
a call boundary. A `Resident` retains its session and an immutable slot
through an `Arc<Allocation>`. Keep driver pointers in the session.
`shape` returns the view's dimensions and `reshape` divides out positive
extents from the known allocation length to avoid overflow. Trust the
allocation for transfer lengths. All views keep the same allocation.

- Hold the source through submission. Drop it after releasing the session
  mutex because the last reference returns the slot under that same lock.
  Construct the new handle on the worker so cancellation releases a
  completed result through the normal path. Keep one spare buffer per
  session until graph use. Allow the input plus the largest graph slot
  count seen, up to eight spares and 67,108,868 bytes total. Evict the
  oldest spares first and count actual capacities including status words.
- Bind the source on the first pass and an independent destination on the
  last, even with an even number of passes. Only intermediate results
  use the two scratch buffers. The CPU writes directly to the claimed
  destination on the final pass.
- Store one four-byte status word after the logical samples. Copy it to
  the shared error buffer before a resident run and back to the output
  afterward, using [SDL buffer copies](https://wiki.libsdl.org/SDL3/SDL_CopyGPUBufferToBuffer)
  or the in-order OpenCL queue. Enable the kernel's intermediate checks
  on every pass. Wait for one fence or [clFinish](https://registry.khronos.org/OpenCL/specs/unified/html/OpenCL_API.html#clFinish).
  An application that reuses all parameters transfers no host data.
  A later download checks the word before widening any samples.
- Arithmetic failure follows each dependent result, including a view.
  A sibling can read the original safely. Cached weights describe a
  successful submission and remain valid across a failed arithmetic
  check on download. Invalid inputs and parameters still fail before
  dispatch. The one-shot path checks arithmetic before caching weights.

For a one-row tensor with 16,777,216 samples, assigning an 8×8 tile to
each group left seven rows idle. A two-pass resident update hit an i915
preemption timeout on Intel UHD 630. A linear pointwise pass needs 262,144
groups before padding, down from 2,097,152. Balance the grid across both
axes to leave fewer than a row of padding. Run the optional
[size checks](../tests/programs/compute/resident_limits.rv) after changing
the mapping. They cover a full-length row and column, a 128 MiB
parameter buffer shared across ordinary and recorded calls and rejection
of one extra parameter on both paths.

## Recorded graphs

[`graph_f32` and `replay_f32`](../docs/toolchain.md#record-and-replay-a-compute-graph)
use the ordinary step types. The graph has one external input, unary
chains, reshapes and equal-shape additions. An addition consumes one step
and joins two earlier values, including views. The graph stores a
portable schedule. Device commands are encoded at replay time. No new
shader compiler or device query runs when building an application.

- [`graph.rv`](../stdlib/compute/graph.rv) checks the shape and the
  64-node and 64-step limits. Input ID 0 and earlier parents make cycles
  impossible. Track logical use separately from physical reads. Collapse
  views to the original producer, keep selected outputs live and end a
  path at each branch, retained node or input to an addition. Concatenate
  single-consumer paths in order, keeping fusion local to each step list.
  Only the first pass in a path can read a second resident input.
- Claim the destination before releasing the source at its last read.
  Prefer the smallest free slot that fits. Count each slot's maximum size
  against the 67,108,864-sample budget. Reserve it before encoding, but
  always address the status word using that pass's logical length.
  [The storage tests](../tests/programs/compute/buffers.rv) simulate this
  with distinct node IDs over 128 generated layouts.
- [`replay.rv`](../stdlib/compute/replay.rv) packs shared weights once
  on a worker. A session can borrow that immutable image across graph
  replays. A conventional submission uses copy-on-write if it edits
  shared weights. Trust an image identity match only with a successful
  weight snapshot. Validate incompatible inputs before claiming slots.
- One worker takes the session lock once. The CPU runs each path, Vulkan
  records separate [compute passes](https://wiki.libsdl.org/SDL3/SDL_BeginGPUComputePass)
  in one command buffer and OpenCL uses its in-order queue with one
  [`clFinish`](https://registry.khronos.org/OpenCL/specs/unified/html/OpenCL_API.html#clFinish)
  after the final path. OpenCL still uses blocking writes for changed
  parameters to protect the borrowed host slices on an enqueue error.
  Restore the parent's fault word before each path and save the new
  status after it. A sum also checks the other parent's status on the
  device, using the same binding as the packed weights. Restore the
  weights binding for subsequent passes.
- Retire unreturned buffers under the lock, then release it before
  constructing one shared owner per visible slot. Account for transfers
  once on the batch. Each tap holds a regular resident value.
  [The graph example](../examples/ai/compute_graph.rv) uses a task group
  to overlap preparation of the next signal with the current replay.
  One session still serializes submissions, including across tasks.

## Coverage

`tools/contract_compute.py` instruments a temporary kit. The ordinary SDK
contains no entry probes. Use `make check-compute-coverage` to measure CPU
work, or pass `COMPUTE_DEVICES="vulkan opencl-cpu"` to exercise both
device adapters. Include the result with `--compute-report
build/compute-coverage.json`. Only explicitly inventoried files are
separate from the offline suite. `tests/contract_runner.py` checks that a
new, unregistered compute file remains visible as unassigned.

## Reproduce

```sh
make check-compute
make compute-sdk COMPUTE_BACKENDS="vulkan opencl"
SDL_VIDEO_DRIVER=offscreen python3 tests/sdk/compute.py --trace --pocl-trace vulkan opencl-cpu
```

The last command needs strace, a Vulkan device and a PoCL CPU device
with text event tracing. Omit `--pocl-trace` for another OpenCL provider
and use `opencl` for a GPU. To select one Vulkan ICD, set `VK_DRIVER_FILES`
to its JSON file. The test covers compiler-only checks, a missing package,
strict device choice, ordinary executable identity and offline builds.
With `--trace`, a temporary `rustc` wrapper counts launches on `PATH`.
Require one per successful application build and none for a fast check
or a missing package. Counting raw `execve` lines can include failed
lookups and rustup forwarding the same invocation to the toolchain.
`tests/programs/compute/tensors.rv` covers reuse, concurrent submissions,
overflow recovery and dispatches beyond 65,535 groups. The PoCL trace
checks host transfers and dispatches for a mixed chain, two branches of
the signal example and all four Loupe predictions. Its first 128 applies
in `tests/programs/compute/resident.rv` must use only three tensor buffers
with a checkpoint held at step 64. Keep that loop first in the fixture.
`tests/programs/compute/chains.rv` checks 160 reproducible sequences
against standard `f64` tensor operations and repeats each submission. It
also checks resident values at varying split points and replays every
sequence with one node per step and a varying checkpoint.
[Graph tests](../tests/programs/compute/graphs.rv) exercise shared outputs,
two sessions, cancellation, slot growth and branch-local failure. The
PoCL trace follows the two-signal graph through one cold parameter write,
eight dispatches, four final reads and reuse of all five resident buffers.
The [template classifier](../examples/ai/compute_marks.rv) uses the binary
templates from `ink.mark` and checks all one-pixel changes in a second,
larger batch. It implements a two-layer voting rule with exact integer
scores in single precision. Ink's trained convolutional model is separate.

The [Loupe inference example](../examples/ai/compute_loupe.rv) reads the
unchanged `loupe-x2-v1` checkpoint. Its three products have widths
29 → 108 → 12 → 4. A row holds 25 samples and flags for missing top,
bottom, left and right neighbors. The flags suppress absent first-layer
features before ReLU so the depthwise filter sees zero padding even with a
nonzero bias. The suppression bound requires pixel magnitudes at most one.
The center tap incorporates the residual. Keep the area correction in
`f64` with the original input. A fully single-precision correction can
miss the recovery threshold in `examples/ai/loupe_test.rv`.
Packing still duplicates samples in overlapping windows. For images at
least 5×5, `patches` precomputes 29 indices per column and reuses them
across all rows and planes. Each plane gets two zero rows at either end.
This avoids repeating horizontal boundary checks for every patch.
Use direct sampling when either dimension is below five, since there is
no complete window and a wide index table can cost more than it saves.
For 128 masks of 8×8 pixels, three warm products in separate GPU calls
transfer 8,945,664 bytes. A single chain transfers 1,081,352 including
the status word. Compare end-to-end time, including packing. Check the
chain with `python3 tests/sdk/compute.py vulkan` or use the PoCL trace
above to inspect each transfer.

The separate [Loupe and atlas checks](../tests/programs/compute/README.md)
split the 12×4 output matrix into two 12×2 heads. They share the first
two passes through a resident handle and reconstruct the complete
prediction. Run the two-head PoCL trace in the test guide to compare
three separate calls with one replay. The first replay uploads all 18,384
bytes of packed parameters in one write. A warm replay keeps both heads
in the same weight cache and writes nothing. The same fixture checks
quantized RGBA and packing against the original Petal Post and Reef Roll
exports. This test runs separately from coverage because exact bytes
can depend on the driver.

`examples/ai/compute_bench.rv` times complete calls, including copies and
readback. It checks first and last results for square matrices and one
output channel of the first Loupe layer on batches of 8×8 masks.
`examples/ai/compute_chain_bench.rv` compares two fused layers submitted
separately with the same layers submitted together. It measures only
one Loupe channel through the second filter. Use `compute_loupe.rv`
for the complete model. `examples/ai/compute_resident_bench.rv` compares
independent calls with and without readbacks and a known eight-pass chain.
Gradients, native CUDA and Metal remain separate work. Keep automatic
selection on CPU pending consistent device wins on representative
inputs. NVIDIA hardware still needs testing.

## OpenCL GPU checks

On 2027-01-01 the same OpenCL SPIR-V module ran on Radeon NAVI14 and
Intel UHD 630 with Mesa Rusticl 25.0.7. Both passed the tensor checks,
the 160 mixed chains and all 4,160 marks. Both also accepted 33,554,432
distinct parameters and rejected one extra element. The Intel driver
reported incomplete OpenCL support. These checks cover the two tested
drivers and workloads. They do not establish OpenCL conformance.

On a host with [Rusticl](https://docs.mesa3d.org/rusticl.html#enabling)
installed, enable one driver for the test process and inspect the device
name. Other OpenCL platforms may advertise a compatible GPU first.

```sh
RUSTICL_ENABLE=radeonsi python3 tests/sdk/compute.py opencl
RUSTICL_ENABLE=iris python3 tests/sdk/compute.py opencl
```

## First Linux measurements

On 2027-01-01 the optimized example ran 31 warm calls per size in
all six orders of CPU, AMD and Intel. The table gives the medians of
the six per-process p50 and p95 times in milliseconds. Other builds were
active, so use these as local observations. The two Vulkan devices ran
through separate Mesa ICDs with the offscreen video driver.

| Input | i9-9880H CPU | Radeon NAVI14 | Intel UHD 630 |
| --- | ---: | ---: | ---: |
| 32×32 product | 0.11 / 0.35 | 0.89 / 3.74 | 0.84 / 3.26 |
| 256×256 product | 14.26 / 26.09 | 2.74 / 23.19 | 2.79 / 7.30 |
| 512×512 product | 49.30 / 118.01 | 11.83 / 28.37 | 24.43 / 33.97 |
| One mask | 0.09 / 0.13 | 0.44 / 2.52 | 0.52 / 2.01 |
| 256 masks | 0.62 / 3.64 | 0.63 / 2.97 | 1.11 / 3.30 |

Median session setup alone cost 68.7 ms on AMD and 45.5 ms on Intel.
For the 512×512 product, reuse reduced upload from 2 MiB to 1 MiB.
Every call still returned 1 MiB. Recheck on idle devices before setting
thresholds. The irregular matrix and filter tests also passed on
lavapipe and PoCL CPU. Valgrind reported no memory errors on the PoCL run.

## Chained Linux measurements

On 2027-01-01 the [chain benchmark](../examples/ai/compute_chain_bench.rv)
ran 31 warm pairs per size in all six CPU and Vulkan device orders.
It alternates which mode runs first. Each separately submitted layer has a
dedicated session so both modes reuse all parameters. The table shows the
medians of the six per-process p50 and p95 times in milliseconds for a
batch of 256. Setup, a warmup pair and reference checks are excluded.
The host was shared and clock speeds varied.

| Workload | Device | Separate p50 / p95 | Chain p50 / p95 |
| --- | --- | ---: | ---: |
| Dense | i9-9880H | 19.86 / 34.73 | 12.99 / 21.34 |
| Dense | Radeon NAVI14 | 7.04 / 26.72 | 2.50 / 19.79 |
| Dense | Intel UHD 630 | 20.32 / 30.82 | 6.03 / 12.29 |
| Loupe channel | i9-9880H | 1.12 / 4.16 | 0.85 / 3.32 |
| Loupe channel | Radeon NAVI14 | 4.46 / 21.15 | 2.15 / 19.17 |
| Loupe channel | Intel UHD 630 | 6.20 / 16.11 | 3.70 / 5.47 |

The dense network maps 64 inputs to 512 hidden values with bias and ReLU,
then to 32 outputs. Warm Vulkan transfers fell from 1,146,880 to 98,312
bytes per batch. The Loupe test stops after the second filter and bias of
one channel on 8×8 masks. Transfers fell from 262,144 to 131,080 bytes.
The chain removes an upload and a download of the hidden tensor, adding
eight bytes for error reporting. Both Vulkan devices had lower median
latency with the chain in all six 256-row dense trials. The CPU was quicker
on a single dense row and had the lowest median for the Loupe channel at
every tested batch size. Keep `auto` on CPU.

## Resident Linux measurements

On 2027-01-01 the [blur benchmark](../examples/ai/compute_resident_bench.rv)
ran eight 3×3 filters on a 512×512 image. Host calls read back every
image. Resident calls share one upload and one final download. A chain
submits the same eight passes together. Run the [benchmark commands](../docs/toolchain.md#keep-a-tensor-across-calls)
six times with 30 warm trials per mode. Each process uses all six mode
orders equally often. The table gives medians of per-process percentiles
in milliseconds, including conversion, transfers and waits. Device order
rotated across processes. Concurrent builds affected the timings.

| Backend | Host p50 / p95 | Resident p50 / p95 | Chain p50 / p95 |
| --- | ---: | ---: | ---: |
| Core i9-9880H | 119.02 / 165.59 | 64.09 / 88.62 | 67.31 / 93.73 |
| Vulkan · Radeon NAVI14 | 88.17 / 138.28 | 27.42 / 47.45 | 10.42 / 23.65 |
| Vulkan · Intel UHD 630 | 77.55 / 198.21 | 28.64 / 95.28 | 17.86 / 67.17 |
| OpenCL · Radeon NAVI14 | 101.42 / 171.24 | 34.30 / 54.47 | 12.56 / 29.41 |
| OpenCL · Intel UHD 630 | 127.77 / 206.36 | 57.26 / 110.62 | 46.05 / 84.91 |
| PoCL · Core i9-9880H | 241.49 / 749.86 | 307.32 / 652.31 | 306.65 / 641.64 |

On all four GPU configurations, resident calls beat host calls in all
24 paired comparisons of medians. A single chain was faster in all 24
when the whole computation was known. The PoCL trace confirmed that
both paths reduced total transfers from 16,777,216 to 2,097,160 bytes,
including two four-byte status transfers. At 32×32 the resident path
beat host calls in only 5 of 24 GPU comparisons. PoCL ran on three CPU
workers and showed high variance. The Intel OpenCL driver reported
incomplete support.

## Recorded graph measurements on Linux

On 2027-01-02 UTC the [branch benchmark](../examples/ai/compute_graph_bench.rv)
ran eight 3×3 filters on a resident image. Four passes feed both branches.
Each branch takes two more passes, with a fused ReLU on one path. All three
methods retain both outputs and transfer zero bytes while timed. Run the
[benchmark command](../docs/toolchain.md#record-and-replay-a-compute-graph)
six times per device with 30 warm trials. Rotate device order and use the
six method orders equally. The table shows the median of the six p50 and
p95 call times in milliseconds at 512×512. Each trial sums all calls for
one method. Concurrent builds affected these measurements.

| Backend | Eight calls | Three chains | One replay |
| --- | ---: | ---: | ---: |
| Core i9-9880H | 63.02 / 100.21 | 63.79 / 121.92 | 64.85 / 109.28 |
| Vulkan · Radeon NAVI14 | 11.32 / 25.25 | 5.22 / 16.25 | 2.04 / 4.80 |
| Vulkan · Intel UHD 630 | 33.74 / 70.92 | 29.61 / 58.81 | 26.61 / 54.68 |
| OpenCL · Radeon NAVI14 | 16.07 / 35.39 | 7.55 / 23.50 | 3.91 / 20.41 |
| OpenCL · Intel UHD 630 | 23.56 / 89.22 | 14.80 / 68.39 | 10.66 / 68.79 |
| PoCL · Core i9-9880H | 194.77 / 831.48 | 203.52 / 858.08 | 208.64 / 837.52 |

Across 32×32, 128×128 and 512×512, replay had a lower p50 than three
chains in all 72 paired GPU runs. Tail latency could still rise, as on
Intel OpenCL above. The CPU was fastest at 32×32 (0.28 ms for replay)
and separate calls edged out replay on the CPU at 512×512. PoCL used
three workers. Intel's Mesa OpenCL driver warned of incomplete support.
Keep explicit provider selection available and `auto` on CPU.
