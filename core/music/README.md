# music

Write and transpose a melody. Import with `use std music;`.

[API guide](../../docs/api/music.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Answer a phrase | `music.transpose` |
| Find a pitch | `music.key`, `music.name`, `music.frequency` |
| Follow a score | `music.parse`, `music.beats`, `music.keys_at` |
| Build a score from steps | `music.chord`, `music.format` |

## Source files

[`music.rv`](music.rv) [`notes.rv`](notes.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.music`](../../tests/contracts/stdlib/music.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.music --stage 2
```
