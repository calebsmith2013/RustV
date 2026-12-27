# mqtt

Exchange sensor messages with MQTT. Import with `use std mqtt;`.

[API guide](../../docs/api/mqtt.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Build a publication | `mqtt.publish`, `mqtt.parse`, `mqtt.topic_matches` |
| Read a connection one chunk at a time | `mqtt.connect`, `mqtt.connack`, `mqtt.decoder` |
| Request topic changes | `mqtt.subscribe`, `mqtt.suback`, `mqtt.unsubscribe` |
| Drive a client session | `mqtt.start`, `mqtt.phase`, `mqtt.receive` |

## Source files

[`mqtt.rv`](mqtt.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.mqtt`](../../tests/contracts/stdlib/mqtt.rv) · [`stdlib.mqtt_session`](../../tests/contracts/stdlib/mqtt_session.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.mqtt stdlib.mqtt_session --stage 2
```
