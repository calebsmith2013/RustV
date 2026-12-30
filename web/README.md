# Browser runtime

The [RustV runtime](runtime/README.md) hosts compiled games and console
programs. It supplies the WebAssembly entry points, game loop, standard
streams and downloadable files.
[The worker driver](sdk_build.rv) builds the WebAssembly libraries for games and text programs. The packager checks the runtime dependencies and adds the engine only for games.
The [console target](console/README.md) shares the library entry point.
The [shared module list](../stdlib/modules/shared_modules.rv) binds the same
generated RustV code in browser and native programs.

See [the playground](../playground/README.md) for the interactive client
and [the native host](../native/README.md) for desktop behavior. Run
`make check-lantern-web` for browser game checks.
