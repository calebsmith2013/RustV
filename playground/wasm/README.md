# Playground WebAssembly

[wasm.rv](wasm.rv) binds the RustV compiler and selected in-memory SDK
modules for the interactive manual. The JavaScript interpreter calls
these native RustV adapters through a WebAssembly instance with no imports.
The [compiled program runtime](../../web/README.md) handles exported
applications.

| Task | Implementation |
| --- | --- |
| Check a single file, library fragment or project | [Compiler entry points](frontend.rv) |
| Resolve SDK objects and dispatch operations | [Worker requests](bridge.rv) |
| Encode a result and preserve integer precision | [Reply tokens](wire.rv), [JSON input](json_input.rv) |
| Read and transform data | [Buffers](buffers.rv), [strings](strings.rv), [CSV and statistics](data.rv), [TOML](toml.rv) |
| Run numeric operations with the requested width | [Scalar math](math_calls.rv) |
| Convert sprites, mix audio or play back input | [SDL](sdl.rv), [sound](sounds.rv), [replay](replay.rv) |

Edit the `.rv` files here. `make build/rustv-frontend.wasm` lowers these
files into `build/playground`. The [RustV builder](../../web/sdk_build.rv)
links the compiler and its verified comparison library directly. The loader
expects no imports, a 2 MiB stack and a 64 MiB maximum linear memory.
Keep request names and response fields in sync with the [browser SDK](../sdk.js).
The host copies returned bytes before the next call can replace the buffer.

Build `make docs` and run `node tests/browser/docs_api.cjs` to compare
the published examples with the worker. Run `make check-lantern-web`
to compare the compiled application path as well.
