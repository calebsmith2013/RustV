# tween

Animate a value or sample a curve. Import with `use std tween;`.

[API guide](../../docs/api/tween.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Change the range of a measurement | `tween.progress`, `tween.lerp`, `tween.remap` |
| Loop, reverse and ease a motion | `tween.repeat`, `tween.ping_pong`, `tween.smooth` |
| Choreograph a jump | `tween.keyframes`, `tween.cubic`, `tween.back_out` |
| Follow a moving target | `tween.approach`, `tween.follow`, `tween.angle` |
| Choose the shape of a transition | `tween.sine_in_out`, `tween.bounce_in`, `tween.elastic_out` |

## Source files

[`tween.rv`](tween.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.tween`](../../tests/contracts/stdlib/tween.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.tween --stage 2
```
