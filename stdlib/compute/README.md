# Optional tensor compute

Build the [Linux compute SDK](../../docs/toolchain.md#build-a-linux-compute-sdk)
for batched matrix products and same-size image filters. Run
`make check-compute` from the repository root for the CPU checks.

- [Geometry](geometry.rv) validates shapes and keeps batch planes separate.
- [Session handling](lib.rv) checks the conversion to single precision,
  serializes calls and tracks the immutable weights resident on a device.
- [CPU](cpu.rv), [Vulkan](vulkan.rv) and [OpenCL](opencl.rv) share the same
  dimensions. The device backends use [offline kernels](kernels/README.md).

See the [backend notes](../../PROJECT-CONTEXT/compute.md) for device
requirements, resource ownership and trace commands.
