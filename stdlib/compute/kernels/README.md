# Tensor kernels

[compute.comp](compute.comp) supplies both the Vulkan GLSL and OpenCL C
entry points. [The SDK builder](../../../tools/build_compute_sdk.py) selects
the matching branch, compiles each target offline and embeds separate
SPIR-V modules. A program using the SDK needs no shader compiler.

Keep the three uniform vectors in sync with `grid` in [lib.rv](../lib.rv).
[Vulkan](../vulkan.rv) and [OpenCL](../opencl.rv) alternate the input and
output buffers, read from one packed parameter buffer and use a fourth
buffer to flag nonfinite intermediate values. Resident calls bind saved
buffers at the endpoints and keep the status word with the result.
For a graph sum, `post.w = 2` selects a second resident source on the
weights binding. Read its trailing status word as integer bits and merge
it with the left status. Subsequent passes bind the packed weights again.
When `kernel_size.w` is nonzero it holds the total sample count. Each
group handles 64 consecutive elements for bias, ReLU or a filter with
fewer than eight columns or eight rows across all planes. Restore the
column for vector bias and the plane boundary for filter padding.
Otherwise a group covers an 8×8 filter tile or a 32×32 matrix tile.
Check partial workgroups, independent batch planes and fused operations with the
[device tests](../../../PROJECT-CONTEXT/compute.md#reproduce).
