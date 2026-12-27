# Native hosts

[Terminal adapters](terminal/README.md) read the window dimensions, hide
private input and restore screen sessions on return.

The [engine API](../docs/api/engine.md) enters through the [synchronous
bindings](synchronous/README.md). They lend the application a frame and
controller state during a host callback. The [Lantern bindings](lantern/README.md)
add RustV drawing and input helpers. [Native RustV modules](visual/README.md)
connect window, controller, audio and drawing calls to the engine.

[The system adapter](sys.rs) reads filesystem counters with statvfs on
Linux and macOS and GetDiskFreeSpaceExW on Windows. The [RustV mount
policy](../core/system/mount_table.rv) chooses units and preserves quota
counters. See [the Linux adapter](linux.rs) for
the pressure reader's descriptor operations.

For the separate game engine, see [the pinned Lantern checkout](../stdlib/lantern/).
The [web host](../web/README.md) supplies the browser implementation.
See [the integration notes](../PROJECT-CONTEXT/lantern.md) for shared
assets and the checks to run after changing a frame or event.

RustV callers continue to use `space` and `space_with_timeout`. Native
tools reading the internal adapter directly should use `rustv_std::rv_space`
for the normalized seven fields. The Unix adapter now returns the block
size, fragment size and six counters. The Windows adapter returns the
three byte counts from `disk_free_space`.

[Linux attributes](attributes.rs) reads and writes a build receipt on
an open file. The bundled driver uses the adapter without linking the SDK.

[Relative opens](open.rs) preserve native names. Linux includes the
same file from [linux.rs](linux.rs) in the 0.0.2 offline pressure extension.
