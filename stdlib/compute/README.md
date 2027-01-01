# Optional tensor compute

Build the [Linux compute SDK](../../docs/toolchain.md#build-a-linux-compute-sdk)
for batched matrix products and same-size image filters. Run
`make check-compute` from the repository root for the CPU checks.

- [Geometry](geometry.rv) validates shapes and keeps batch planes separate.
- [Session handling](lib.rv) checks the conversion to single precision,
  serializes calls and tracks the immutable weights resident on a device.
- [CPU loops](cpu_rows.rv) run on [scoped workers](cpu.rv). Inputs use
  global offsets and each worker writes only its own output slice.
- [Vulkan](vulkan.rv) and [OpenCL](opencl.rv) use the same
  dimensions. The device backends use [offline kernels](kernels/README.md).

See the [backend notes](../../PROJECT-CONTEXT/compute.md) for device
requirements, resource ownership and trace commands.
