# wav

Read and encode PCM audio. Import with `use std wav;`.

[API guide](../../docs/api/wav.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Round-trip a stereo recording | `wav.info`, `wav.read_pcm16`, `wav.encode_pcm16` |

## Source files

[`wav.rv`](wav.rv)

The [SDK adapter](../../stdlib/modules/wav/README.md) links the implementation to the native runtime.

## Tests

[`stdlib.wav`](../../tests/contracts/stdlib/wav.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.wav --stage 2
```
