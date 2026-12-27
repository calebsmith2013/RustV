# matrix

Calculate with vectors and matrices. Import with `use std matrix;`.

[API guide](../../docs/api/matrix.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Build and inspect a matrix | `matrix.from_rows`, `matrix.valid`, `matrix.get` |
| Combine matrices | `matrix.transpose`, `matrix.multiply`, `matrix.rows` |
| Measure vectors | `matrix.norm`, `matrix.normalize`, `matrix.dot` |
| Solve for unknowns | `matrix.solve`, `matrix.lu`, `matrix.solve_lu` |
| Fit an overdetermined system | `matrix.least_squares` |

## Source files

[`matrix.rv`](matrix.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.matrix`](../../tests/contracts/stdlib/matrix.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.matrix --stage 2
```
