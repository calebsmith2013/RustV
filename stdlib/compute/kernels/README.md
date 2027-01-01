# Tensor kernels

[compute.comp](compute.comp) supplies both the Vulkan GLSL and OpenCL C
entry points. [The SDK builder](../../../tools/build_compute_sdk.py) selects
the matching branch, compiles each target offline and embeds separate
SPIR-V modules. A program using the SDK needs no shader compiler.

Keep the shape and buffer bindings in sync with [Vulkan](../vulkan.rv)
and [OpenCL](../opencl.rv). Check partial workgroups and independent batch
planes with the [device tests](../../../PROJECT-CONTEXT/compute.md#reproduce).
