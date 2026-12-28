# Connected devices

Compare [the sensor node](sensor_node.rv), [climate logger](climate_log.rv)
and [panel meter](panel_meter.rv). [The trace report](trace_report.rv)
turns collected input into a report. See [sensors](../../docs/api/sensors.md),
[device formats](../../docs/api/devices.md), [MQTT](../../docs/api/mqtt.md)
and [Modbus](../../docs/api/modbus.md) for the building blocks.

Run `build/rustv run examples/iot/line_queue.rv` to share a simulated RTU
line between two loopback TCP clients. Both use the same transaction ID.
The [gateway](../../docs/api/modbus.md#share-a-serial-line) drops a late
reply after the first timeout and returns the new measurement to the second
client. No serial device is required.

For board programs see [Arduino](../arduino/README.md).
