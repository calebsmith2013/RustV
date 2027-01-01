# tensor

Compute with tensors. Import with `use std tensor;`.

[API guide](../../docs/api/tensor.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Arrange a batch | `tensor.from_rows`, `tensor.shape`, `tensor.rank` |
| Crop a batch without copying pixels | `tensor.view`, `tensor.view_slice`, `tensor.materialize`, `tensor.view_backward` |
| Aggregate sparse features | `tensor.sparse`, `tensor.sparse_matmul`, `tensor.sparse_backward` |
| Keep trainable sparse weights | `tensor.sparse_weights`, `tensor.sparse_linear`, `tensor.sparse_linear_backward` |
| Look up embeddings | `tensor.create`, `tensor.gather`, `tensor.slice` |
| Apply a calibration | `tensor.filled`, `tensor.broadcast`, `tensor.add` |
| Classify a batch | `tensor.matmul`, `tensor.layer_norm`, `tensor.softmax` |
| Use class IDs | `tensor.indices`, `tensor.embedding`, `tensor.sparse_cross_entropy` |
| [Find related documents](../../docs/api/tensor.md#search-local-embeddings) | `tensor.vector_index`, `tensor.index_vectors`, `tensor.nearest` |
| Rank and sample classes | `tensor.top_k`, `tensor.sample` |
| Attend to previous tokens | `tensor.attention`, [`tensor.paged_attention`](../../docs/api/tensor.md#attend-across-cache-pages) |
| Warp a batch of images | `tensor.affine_grid2d`, `tensor.grid_sample2d`, `tensor.grid_sample2d_backward`, `tensor.affine_grid2d_backward` |
| Filter one channel at a time | `tensor.depthwise2d` |
| Filter an image | `tensor.conv2d`, `tensor.max_pool2d` |
| [Convert F32 filters to matrix products](../../docs/api/tensor.md#convert-f32-filters-to-matrix-products) | `tensor.kernel3x3_matrix_f32`, `tensor.unfold3x3_rows_f32`, `tensor.add_bias_f32` |
| [Transform F32 channels](../../docs/api/tensor.md#transform-f32-channels) | `tensor.channel_mean_f32`, `tensor.channel_spline_f32`, `tensor.channel_spline_backward_f32`, `tensor.leaky_relu_f32` |
| [Filter single-precision rows](../../docs/api/tensor.md#apply-f32-filters-to-image-rows) | `tensor.image3x3_f32`, `tensor.valid_image3x3_f32`, `tensor.kernel3x3_f32`, `tensor.conv3x3_rows_f32`, `tensor.conv3x3_backward_f32` |
| Reconstruct an image | `tensor.conv2d_with`, `tensor.conv_transpose2d` |
| Move channels into pixels | `tensor.avg_pool2d`, `tensor.pixel_shuffle`, `tensor.pixel_unshuffle` |
| [Store F32 weights as signed bytes](../../docs/api/tensor.md#store-f32-weights-as-signed-bytes) | `tensor.AffineI8`, `tensor.quantize_i8_f32`, `tensor.dequantize_i8_f32`, `tensor.matvec_i8_f32`, `tensor.mul_add_i8_f32` |
| Store weights in four or eight bits | `tensor.quantize`, `tensor.quantized_shape`, `tensor.quantized_bits` |

## Source files

[`tensor.rv`](tensor.rv) [`tensor_views.rv`](tensor_views.rv) [`tensor_sparse.rv`](tensor_sparse.rv) [`tensor_vectors.rv`](tensor_vectors.rv) [`autodiff_ops.rv`](autodiff_ops.rv) [`autodiff_recurrent.rv`](autodiff_recurrent.rv) [`tensor_quantized.rv`](tensor_quantized.rv) [`tensor_spatial.rv`](tensor_spatial.rv) [`tensor_attention.rv`](tensor_attention.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.tensor`](../../tests/contracts/stdlib/tensor.rv) · [`stdlib.tensor_vectors`](../../tests/contracts/stdlib/tensor_vectors.rv) · [`stdlib.paged_decoder`](../../tests/contracts/stdlib/paged_decoder.rv) · [`stdlib.tensor_views`](../../tests/contracts/stdlib/tensor_views.rv) · [`stdlib.tensor_sparse`](../../tests/contracts/stdlib/tensor_sparse.rv) · [`stdlib.image_models`](../../tests/contracts/stdlib/image_models.rv) · [`stdlib.autodiff_sparse`](../../tests/contracts/stdlib/autodiff_sparse.rv) · [`stdlib.tensor_quantized`](../../tests/contracts/stdlib/tensor_quantized.rv) · [`stdlib.quantized`](../../tests/contracts/stdlib/quantized.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.tensor stdlib.tensor_views stdlib.tensor_vectors stdlib.tensor_sparse stdlib.image_models stdlib.autodiff_sparse stdlib.tensor_quantized stdlib.quantized --stage 2
```
