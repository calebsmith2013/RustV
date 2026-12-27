# Browser runtime

[entry.rs](entry.rs) participates in the compiler's web target.
[lib.rs](lib.rs) hosts browser programs, [game.rs](game.rs) supplies
game integration and [engine_audio.rs](engine_audio.rs) handles sound.
[The worker driver](sdk_build.rv) builds the WebAssembly libraries for games and text programs. The packager verifies the comparison library and adds the engine only for games.
The [console target](console/README.md) shares the library entry point.
The [shared module list](../stdlib/modules/shared_modules.rv) binds the same
generated RustV code in browser and native programs.

See [the playground](../playground/README.md) for the interactive client
and [the native host](../native/README.md) for desktop behavior. Run
`make check-lantern-web` for browser game checks.
