# dsp

Filter audio and sensor readings. Import with `use std dsp;`.

[API guide](../../docs/api/dsp.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Smooth a sensor stream | `dsp.biquad`, `dsp.coefficients`, `dsp.cascade` |
| Shape a stereo mix | `dsp.process_pcm`, `dsp.response`, `dsp.peaking` |
| Compare filter shapes | `dsp.low_pass`, `dsp.high_pass`, `dsp.band_pass` |
| Filter a saved capture | `dsp.butterworth_low_pass`, `dsp.butterworth_high_pass`, `dsp.zero_phase` |

## Source files

[`dsp.rv`](dsp.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.dsp`](../../tests/contracts/stdlib/dsp.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.dsp --stage 2
```
