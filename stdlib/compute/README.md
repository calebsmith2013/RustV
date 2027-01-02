# Optional tensor compute

Build the [Linux compute SDK](../../docs/toolchain.md#build-a-linux-compute-sdk)
for batched matrix products, same-size image filters, bias and ReLU.
The [two-layer example](../../examples/ai/compute.rv) shows how to run
a sequence with one final readback. The [signal example](../../examples/ai/compute_resident.rv)
uses [resident tensors](../../docs/toolchain.md#keep-a-tensor-across-calls)
to share an intermediate across separate calls. [Record a graph](../../docs/toolchain.md#record-and-replay-a-compute-graph)
to submit all branches together and replay them on new inputs. Run
`make check-compute` from the repository root for the CPU checks.

- [Geometry](geometry.rv) checks every shape before submission and combines
  adjacent operations into passes without changing their order.
- [Graph planning](graph.rv) checks earlier inputs, resolves views, joins
  linear paths, schedules elementwise sums and recycles storage after the last read.
  [Recording and replay](replay.rv) share packed parameters and assign
  the planned slots to a session for the duration of a submission.
- [Provider selection and validation](execution.rv) check that the requested
  backend is installed and that rounded inputs and outputs are finite.
- [Session handling](lib.rv) converts precision at the host buffer boundary,
  serializes calls, caches weights and owns the storage shared by
  immutable tensors, views and pending jobs.
- [CPU loops](cpu_rows.rv) run on [scoped workers](cpu.rv). Inputs use
  global offsets and each worker writes only its own output slice.
- [Vulkan](vulkan.rv) and [OpenCL](opencl.rv) use the same
  dimensions. The device backends use [offline kernels](kernels/README.md).

See the [backend notes](../../PROJECT-CONTEXT/compute.md) for device
requirements, resource ownership and trace commands.
