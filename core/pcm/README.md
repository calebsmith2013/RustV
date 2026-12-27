# pcm

Process audio samples. Import with `use std pcm;`.

[API guide](../../docs/api/pcm.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Prepare a mono clip | `pcm.frames`, `pcm.mono`, `pcm.peak` |
| Find a note | `pcm.tone`, `pcm.spectrum`, `pcm.dominant_frequency` |
| Follow a changing sound | `pcm.hann`, `pcm.spectrogram` |
| Recover the original samples | `pcm.fft`, `pcm.ifft`, `pcm.transform` |
| Measure short peaks | `pcm.levels` |

## Source files

[`pcm.rv`](pcm.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.pcm`](../../tests/contracts/stdlib/pcm.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.pcm --stage 2
```
