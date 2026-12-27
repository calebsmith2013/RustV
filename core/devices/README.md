# devices

Sample switches, timers and sensors. Import with `use std devices;`.

[API guide](../../docs/api/devices.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Stay in phase across a counter wrap | `devices.elapsed`, `devices.timer`, `devices.poll` |
| Read switches and knobs | `devices.button`, `devices.sample`, `devices.encoder` |
| Filter and calibrate a reading | `devices.window`, `devices.observe`, `devices.average` |

## Source files

[`devices.rv`](devices.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.devices`](../../tests/contracts/stdlib/devices.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.devices --stage 2
```
