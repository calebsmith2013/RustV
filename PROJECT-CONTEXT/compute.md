# Optional tensor compute

Read [the Linux kit guide](../docs/toolchain.md#build-a-linux-compute-sdk)
for commands and precision. `make compute-sdk` copies a standalone command
kit into `build/compute-sdk`. `tools/build_compute_sdk.py` lowers one RustV
package, compiles any requested kernels offline, embeds them and records
archive and SPIR-V digests in `compute.json`. Keep device discovery out of
the builder and the compiler. `tools/docs_api.py` feeds the signatures to
the editor and checker alongside other optional SDK exports.
`tools/target_matrix.py` advertises this as a host package only.

## Boundaries

The [package guide](../stdlib/compute/README.md) links the adapters and
the shared kernel. Keep [the tensor fixtures](../tests/programs/compute/README.md)
in sync with their geometry and precision limits.

- `stdlib/compute/geometry.rv` validates tensor ranks, output sizes, filter
  limits and leading dimensions once. Tensor storage stays immutable and
  finite `f64`. Only the two named `f32` calls narrow values. Both input and
  output ranges are checked. Each session owns one worker-serialized set of
  buffers. A retained Arc pins the last successful weight snapshot. An
  equal shape or a recycled address cannot establish a hit. Always submit
  fresh dimensions, including after a reshape.
- `execution.rv` lists providers and selects a device before loading a
  driver. The same RustV code checks binary32 conversion and readback on
  CPU, Vulkan and OpenCL. An invalid input leaves the old weights usable.
  Failed weight packing, dispatch or readback invalidates the snapshot.
  `tests/programs/compute/tensors.rv` checks all three paths and rounding
  at adjacent ties. Run `make check-compute-coverage` after adding a file
  to the builder and the `SYNC` inventory in `tools/contract_compute.py`.
- `cpu_rows.rv` computes the row partition and accumulates products in
  single precision. It clips both axes before reading a filter tap.
  `cpu.rv` lends input slices and disjoint, zeroed output slices to at
  most eight scoped workers. The builder emits the shared RustV sources into
  one module so they share the validated geometry. `make check-compute`
  covers a short final chunk and a filter larger than each batch plane.
  `geometry.rv` also computes the flattened device grid. Distinguish
  `Slot.reserve_transfer` from `Slot.reserve` so the coverage inventory
  can identify each Vulkan allocation independently.
  `vulkan.rv` uses the [SDL compute pipeline](https://wiki.libsdl.org/SDL3/SDL_CreateGPUComputePipeline)
  through the locked RustV-SDL engine profile. Open video on the main
  thread. A dispatch acquires, submits and waits for its own command
  buffer on one worker. An 8×8 group writes a 32×32 matrix tile or an
  8×8 filter tile. Check ragged edges and the two-dimensional group
  count when changing `kernels/compute.comp`.
- `opencl.rv` loads the ICD only on request. It checks device type,
  endianness, address width and advertised intermediate formats before
  [loading the OpenCL module](https://registry.khronos.org/OpenCL/specs/unified/refpages/man/html/clCreateProgramWithIL.html).
  Keep the two SPIR-V targets separate. Use independent work items for
  OpenCL products. A barrier-based version failed on partial tiles with
  PoCL. Reject a failed submission until the session is reopened.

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
SDL_VIDEO_DRIVER=offscreen python3 tests/sdk/compute.py --trace vulkan opencl-cpu
```

The last command needs strace, a Vulkan device and a compatible OpenCL
CPU implementation. Substitute `opencl` for an OpenCL GPU. To select one
Vulkan ICD, set `VK_DRIVER_FILES` to its JSON file. The test checks a
compiler in isolation, a missing package, strict device choice, ordinary
executable identity, and host-only builds. `tests/programs/compute/tensors.rv`
compares against the existing tensor operators, exercises cache invalidation
and checks dispatches beyond 65,535 groups.

`examples/ai/compute_bench.rv` times complete calls, including copies and
readback. It checks first and last results for square matrices and one
output channel of the first Loupe layer on batches of 8×8 masks. This is a
filter benchmark. Full inference, gradients, native CUDA and Metal remain
separate work. Keep automatic selection on CPU pending consistent device
wins on representative inputs. Test NVIDIA Vulkan and OpenCL GPUs on
physical hardware before claiming those configurations.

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
