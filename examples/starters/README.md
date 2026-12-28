# Offline project starters

Each project gets a manifest, local environment exclusions, editable
RustV source and its own guide. Run `rustv new --web harbor` for example,
then follow `harbor/README.md`. Choose a fresh directory for each project.

| Command | Source | Installed README |
| --- | --- | --- |
| `rustv new --web DIRECTORY` | [Harbor dashboard](../web/harbor.rv) | [Guide](web.md) |
| `rustv new --ui DIRECTORY` | [Night Pass](../lantern/night_pass.rv) | [Guide](ui.md) |
| `rustv new --ai DIRECTORY` | [Train a shape classifier](../shape_classifier.rv) | [Guide](ai.md) |
| `rustv new --sqlite DIRECTORY` | [Lending cupboard](../database/lending.rv) | [Guide](sqlite.md) |
| `rustv new --iot DIRECTORY` | [Read a Modbus meter](../iot/panel_meter.rv) | [Guide](iot.md) |
| `rustv new --os DIRECTORY` | [UEFI boot report](../os/boot_card.rv) | [Guide](os.md) |
| `rustv new --arduino DIRECTORY` | [Blink on an Arduino Uno](../arduino/blink.rv) | [Guide](arduino.md) |

The compiler embeds these files. Update the original program if its
behavior needs to change. Run `make check-app-starters` to compare
project output across all three compiler stages.
