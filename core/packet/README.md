# packet

Build and read network packets. Import with `use std packet;`.

[API guide](../../docs/api/packet.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Decode frame headers in memory | `packet.ethernet`, `packet.ipv4`, `packet.ipv6` |
| Read and write capture files | `packet.pcap`, `packet.pcap_file` |

## Source files

[`packet.rv`](packet.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.packet`](../../tests/contracts/stdlib/packet.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.packet --stage 2
```
