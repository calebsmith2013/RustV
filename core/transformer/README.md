# transformer

Train a causal transformer. Import with `use std transformer;`.

[API guide](../../docs/api/transformer.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Create a model | `transformer.create`, `transformer.shapes`, `transformer.weights` |
| Score selected positions | `transformer.plan`, `transformer.predict`, `transformer.objective` |
| Fine-tune a decoder | `transformer.adapt`, `transformer.train_adapter`, `transformer.encode_adapter`, `transformer.load_adapter` |
| Continue a prompt | `transformer.cache`, `transformer.push_token`, `transformer.length` |
| Save and load weights | `transformer.encode`, `transformer.inspect`, `transformer.decode` |
| Run a compressed decoder | `transformer.quantize`, `transformer.quantized_config`, `transformer.quantized_weights` |

## Source files

[`transformer.rv`](transformer.rv) · [Low-rank adapters](transformer_lora.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.lora`](../../tests/contracts/stdlib/lora.rv) · [`stdlib.transformer`](../../tests/contracts/stdlib/transformer.rv) · [`stdlib.quantized`](../../tests/contracts/stdlib/quantized.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.lora stdlib.transformer stdlib.quantized --stage 2
```
