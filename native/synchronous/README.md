# Synchronous Lantern callbacks

A host calls a RustV function while it owns the frame and the input devices.
Use `use lantern engine;` for the [callback API](../../docs/api/engine.md).
See [Embedding RustV](../../docs/embedded.md) for a complete host. For
applications with a RustV event loop, start with the [Lantern
helpers](../lantern/README.md).

| Source | Responsibility |
| --- | --- |
| [engine.rv](engine.rv) | Convert vector, camera and controller values. Query keyboard, mouse and gamepad state. Compute visibility, ray intersections and movement. |
| [canvas.rv](canvas.rv) | Lend a frame for one callback. Bound drawing coordinates, pair clip pushes and pops and restore the entry clip on early returns. |

Both files use the [native profile](../../docs/native-projects.md) and
share one generated module. After an edit, update the [bootstrap
copies](../../bootstrap/lantern/README.md) and verify the API with
`python3 tools/standard_signatures.py`. Run `make compiler-lantern` and
`python3 tests/sdk/lantern_host.py build/lantern-local` to exercise an
actual frame, input, camera and movement against the pinned engine.
