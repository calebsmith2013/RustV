# neural

Train a dense network. Import with `use std neural;`.

[API guide](../../docs/api/neural.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Inspect a prediction | `neural.from_parameters`, `neural.parameter_count`, `neural.widths` |
| Train one batch | `neural.initialize`, `neural.one_hot`, `neural.loss` |
| Rank groups of alternatives | `neural.grouped_probabilities`, `neural.grouped_loss`, `neural.grouped_step` |
| Resume a shuffled epoch | `neural.epoch`, `neural.encode`, `neural.decode` |
| Scale features and assess predictions | `neural.fit_scaler`, `neural.standardize`, `neural.unscale` |

## Source files

[`neural.rv`](neural.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.neural`](../../tests/contracts/stdlib/neural.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.neural --stage 2
```
