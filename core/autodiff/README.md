# autodiff

Differentiate a tensor computation. Import with `use std autodiff;`.

[API guide](../../docs/api/autodiff.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Differentiate a shared input | `autodiff.graph`, `autodiff.multiply`, `autodiff.detach` |
| Transform features | `autodiff.square_root`, `autodiff.log`, `autodiff.exp` |
| Train sparse connections | `autodiff.view_slice`, `autodiff.view_reverse`, `autodiff.view_broadcast`, `autodiff.sparse_matmul`, `autodiff.sparse_linear` |
| Select and normalize channels | `autodiff.reshape`, `autodiff.permute`, `autodiff.gather` |
| Learn an image transform | `autodiff.depthwise2d`, `autodiff.affine_grid2d`, `autodiff.grid_sample2d` |
| Classify a tiny image | `autodiff.conv2d`, `autodiff.max_pool2d`, `autodiff.matmul` |
| Train on token IDs | `autodiff.embedding`, `autodiff.sparse_cross_entropy` |
| Attend to earlier tokens | `autodiff.attention`, `autodiff.dropout`, `autodiff.train` |
| Adapt a frozen projection | `autodiff.lora_factors`, `autodiff.lora`, `autodiff.minimize`, `autodiff.merge_lora` |
| Fit one weight and resume | `autodiff.mean_squared_error`, `autodiff.adam`, `autodiff.parameters` |
| Carry state across a stream | `autodiff.gru`, `autodiff.lstm`, `autodiff.carry` |
| Train a tied encoder and decoder | `autodiff.conv2d_with`, `autodiff.conv_transpose2d`, `autodiff.avg_pool2d` |

## Source files

[`autodiff.rv`](autodiff.rv) · [Low-rank adapters](autodiff_lora.rv) · [Reverse rules and sparse operations](../tensor/autodiff_ops.rv) · [Recurrent networks](../tensor/autodiff_recurrent.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.lora`](../../tests/contracts/stdlib/lora.rv) · [`stdlib.autodiff`](../../tests/contracts/stdlib/autodiff.rv) · [`stdlib.image_models`](../../tests/contracts/stdlib/image_models.rv) · [`stdlib.autodiff_sparse`](../../tests/contracts/stdlib/autodiff_sparse.rv) · [`stdlib.recurrent`](../../tests/contracts/stdlib/recurrent.rv) · [`stdlib.spatial`](../../tests/contracts/stdlib/spatial.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.lora stdlib.autodiff stdlib.image_models stdlib.autodiff_sparse stdlib.recurrent stdlib.spatial --stage 2
```
