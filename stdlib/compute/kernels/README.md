# Tensor kernels

[compute.comp](compute.comp) supplies both the Vulkan GLSL and OpenCL C
entry points. [The SDK builder](../../../tools/build_compute_sdk.py) selects
the matching branch, compiles each target offline and embeds separate
SPIR-V modules. A program using the SDK needs no shader compiler.

Keep the three uniform vectors in sync with `grid` in [lib.rv](../lib.rv).
[Vulkan](../vulkan.rv) and [OpenCL](../opencl.rv) alternate the input and
output buffers, read from one packed parameter buffer and use a fourth
buffer to flag nonfinite intermediate values. Check partial workgroups,
independent batch planes and fused operations with the
[device tests](../../../PROJECT-CONTEXT/compute.md#reproduce).
