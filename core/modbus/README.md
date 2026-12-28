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
| [Share one RTU line](../../docs/api/modbus.md#share-a-serial-line) | `modbus.gateway`, `modbus.gateway_queue`, `modbus.gateway_step` |

## Source files

[`modbus.rv`](modbus.rv) checks requests, frames and timing.
[`modbus_gateway.rv`](modbus_gateway.rv) tracks queued TCP clients,
serial dispatch, replies, deadlines and recovery. The application owns
the transport and clock. [Line Queue](../../examples/iot/line_queue.rv)
shows how to drive a simulation on loopback.

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.modbus`](../../tests/contracts/stdlib/modbus.rv) and
[`stdlib.modbus_gateway`](../../tests/contracts/stdlib/modbus_gateway.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.modbus stdlib.modbus_gateway --stage 2
```
