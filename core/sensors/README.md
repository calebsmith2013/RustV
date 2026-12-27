# sensors

Read environmental sensors and two-channel ADC recordings. Import with `use std sensors;`.

[API guide](../../docs/api/sensors.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Check both words of a humidity sample | `sensors.sht3x_request`, `sensors.sht4x_request`, `sensors.sensirion_crc` |
| Read a 1-Wire thermometer | `sensors.one_wire_crc`, `sensors.ds18b20_serial`, `sensors.ds18b20_wait` |
| Start a forced measurement | `sensors.bmp280_request`, `sensors.bme280_request` |
| Apply factory calibration | `sensors.bmp280_calibration`, `sensors.bme280_calibration`, `sensors.compensate` |
| Read two ADC channels | `sensors.trace_frame`, `sensors.trace_payload`, `sensors.trace_decode` |
| Process a serial stream | `sensors.trace_reader`, `sensors.trace_read`, `sensors.trace_finish` |

## Source files

[`sensors.rv`](sensors.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.sensors`](../../tests/contracts/stdlib/sensors.rv) · [`stdlib.sensor_trace`](../../tests/contracts/stdlib/sensor_trace.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.sensors stdlib.sensor_trace --stage 2
```
