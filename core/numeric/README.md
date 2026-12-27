# numeric

Calculate with complex numbers and polynomials. Import with `use std numeric;`.

[API guide](../../docs/api/numeric.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Calculate with complex numbers | `numeric.polar`, `numeric.conjugate`, `numeric.magnitude` |
| Work with polynomials | `numeric.polynomial`, `numeric.degree`, `numeric.evaluate` |
| Integrate a function | `numeric.trapezoid`, `numeric.simpson`, `numeric.adaptive` |

## Source files

[`numeric.rv`](numeric.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.numeric`](../../tests/contracts/stdlib/numeric.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.numeric --stage 2
```
