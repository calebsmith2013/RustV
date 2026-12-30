# RustV library sources

This is the RustV implementation of the standard library. Start with
[the module index](../docs/api/README.md) or follow an import directly.
For example, `use std tensor;` leads to [tensor/](tensor/README.md).
Its entry points, spatial and quantized operations share the folder.

[The SDK tree](../stdlib/README.md) connects these functions to host services,
platform adapters and packages. A helper can serve several modules.
[The build recipes](../mk/library.mk) list the inputs in compilation order.

| Area | Entry points and related code |
| --- | --- |
| Games and graphics | [Lantern](lantern/lantern.rv) and [engine helpers](lantern/), [SDL](sdl/), [audio](audio/audio.rv) and [playback](audio/), [physics](physics/), [navigation](navigation/navigation.rv), [raster images](raster/), [color](color/), [QR codes](qr/) |
| Applications | [UI](ui/ui.rv) and [widget helpers](ui/), [forms](forms/forms.rv), [data grids](datagrid/datagrid.rv), [layout](layout/layout.rv), [command lines](cli/) |
| Web and networking | [Sockets](net/net.rv) and [WebSocket helpers](net/), [HTTP](http/http.rv), [streaming](http_stream/http_stream.rv), [client, protocol and storage](http/), [web applications](webapp/webapp.rv), [URLs](url/), [Packet formats](packet/) |
| Databases | [Exact decimals](decimal/), [SQL builders, PostgreSQL, MySQL and SQL Server](database/), [Exact decimal amounts](bigdecimal/) |
| Models and data | [Tensors and differentiation](tensor/), [neural networks](neural/neural.rv), [transformers](transformer/transformer.rv), [vision](vision/vision.rv), [statistics](stats/), [random numbers](random/), [Stream summaries](sketch/) |
| Operating systems | [UEFI](uefi/uefi.rv) and [image builder](uefi/), [freestanding routines](native/), [ELF](elf/elf.rv), [disk layouts](disk/disk.rv), [FAT](fat/fat.rv), [Device trees](devicetree/), [Multiboot2](multiboot/), [PSF console fonts](psf/) |
| Boards and devices | [Arduino](arduino/arduino.rv) and [board helpers](arduino/), [sensors](sensors/sensors.rv), [wire formats](wire/wire.rv), [Modbus](modbus/modbus.rv), [MQTT](mqtt/mqtt.rv) |
| Text | [Text and decimal conversion](text/), [Unicode](unicode/), [regular expressions](regex/), [syntax](syntax/), [time zones](time/), [Identifier case](case/), [Diffs and patches](diff/), [Approximate matching](fuzzy/), [Readable measurements](humanize/), [Semantic versions](semver/) |
| Files and formats | [Files and directories](fs/), [Git history](git/), [streams](io/), [bytes](bytes/), [compression and archives](compression/), [CSV](csv/), [JSON](json/), [Parquet](parquet/), [TOML](toml/), [CBOR](cbor/), [CRCs](crc/), [Tar archives](tar/) |
| Shared code | [Test helpers](test/), [environment](env/), [processes](process/process.rv), [runtime helpers](runtime/), [hashes](hash/), [identifiers](ids/), [Gregorian dates](calendar/), [Cron schedules](cron/) |

Large image codecs have their own folders under [raster/](raster/). Keep embedded tables next to the source that reads them. Source paths are independent of RustV import names.

[The RustV Runtime Exception](../RUNTIME-EXCEPTION.md) applies to original
RustV runtime code, including code generated for applications. Keep the
[GPL](../LICENSE) and applicable [component notices](../CREDITS.md).

## Find the rest of a feature

For `tensor`, see [the reference](../docs/api/tensor.md), [the shared module list](../stdlib/modules/shared_modules.rv) and [the contracts](../tests/contracts/stdlib/tensor.rv). For integration tests, use the [test index](../tests/README.md). For build rules and how to expose a new call, see [repository layout](../PROJECT-CONTEXT/structure.md) and [standard library development](../PROJECT-CONTEXT/library.md).
