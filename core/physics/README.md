# physics

Simulate rigid bodies in two dimensions. Import with `use std physics;`.

[API guide](../../docs/api/physics.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Move a body on a fixed clock | `physics.world`, `physics.disc`, `physics.insert` |
| Turn a box with an impulse | `physics.block`, `physics.corners`, `physics.to_world` |
| Detect a crossing between frames | `physics.events`, `physics.contacts` |
| Aim through a scene | `physics.cast`, `physics.contact`, `physics.query` |
| Connect two bodies | `physics.connect`, `physics.joints`, `physics.disconnect` |

## Source files

[`physics.rv`](physics.rv) [`physics_contacts.rv`](physics_contacts.rv) [`physics_solver.rv`](physics_solver.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.physics`](../../tests/contracts/stdlib/physics.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.physics --stage 2
```
