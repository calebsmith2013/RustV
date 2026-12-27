# modbus

Read sensors and simulate devices with Modbus. Import with `use std modbus;`.

[API guide](../../docs/api/modbus.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Sample a register bank | `modbus.read`, `modbus.request`, `modbus.apply` |
| Change several values together | `modbus.write_one`, `modbus.write_many`, `modbus.mask` |
| Answer a request | `modbus.parse_request`, `modbus.exception`, `modbus.reply` |
| Read a TCP stream | `modbus.tcp`, `modbus.parse_tcp`, `modbus.decoder` |
| Send a serial frame | `modbus.rtu`, `modbus.update_crc`, `modbus.crc16` |
| Separate frames using silence | `modbus.serial`, `modbus.receive` |

## Source files

[`modbus.rv`](modbus.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.modbus`](../../tests/contracts/stdlib/modbus.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.modbus --stage 2
```
