# Native game and canvas host

The [engine API](../docs/api/engine.md) enters through the [synchronous
bindings](synchronous/README.md). They lend the application a frame and
controller state during a host callback. The [Lantern bindings](lantern/README.md)
add RustV drawing and input helpers.

[The system adapter](sys.rs) reads filesystem counters through rustix on
Unix and GetDiskFreeSpaceExW on Windows. [Cargo.toml](Cargo.toml) declares
the platform dependencies.

For the separate game engine, see [the pinned Lantern checkout](../stdlib/lantern/).
The [web host](../web/README.md) supplies the browser implementation.
See [the integration notes](../PROJECT-CONTEXT/lantern.md) for shared
assets and the checks to run after changing a frame or event.
