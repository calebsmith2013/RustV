# safetensors

Exchange model weights. Import with `use std safetensors;`.

[API guide](../../docs/api/safetensors.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Inspect a mixed archive | `safetensors.source`, `safetensors.build`, `safetensors.parse` |
| [Save a vector index](../../docs/api/safetensors.md#save-a-vector-index) | `safetensors.encode_index`, `safetensors.decode_index` |
| Load a batch of rows | `safetensors.encode`, `safetensors.read_slice`, `safetensors.tensors` |

## Source files

[`safetensors.rv`](safetensors.rv) [`json_literal.rv`](../json/json_literal.rv)

The shared string reader checks JSON escapes and Unicode surrogate pairs in archive headers.

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.safetensors`](../../tests/contracts/stdlib/safetensors.rv) · [`stdlib.tensor_vectors`](../../tests/contracts/stdlib/tensor_vectors.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.safetensors stdlib.tensor_vectors --stage 2
```
