# Compiled browser workers

The [runtime library](lib.rv) binds the same in-memory standard modules
as the desktop SDK. A text program uses the [console](../console/README.md)
configuration. Games add the [Lantern adapters](../../native/visual/README.md).
Both use the [runner](game.rv) for launch, standard streams, buffered
downloads and exit status. The [audio shim](engine_audio.rv) is only used
with older engine source overrides.

[Worker messages](../../core/runtime/worker_messages.rv) implements the
shared, testable protocol in ordinary RustV. The native RustV runner holds
the program and frame buffers between polls. The [JavaScript host](../worker.js)
copies each result out before it requests another input region.

[Browser saves](saves.rv) restores a launch snapshot, accepts a checked
replacement between frames and returns changed values to the page. The
[Playground bridge](../../playground/wasm/bridge.rv) uses the same code.
The page owns local storage and Web Locks. A failed refresh leaves the
previous worker state intact. See [the player protocol](../../docs/lantern-web.md#save-across-tabs).

The compiler embeds a copy of the [exports](entry.rv) so it can build without
a preinstalled RustV compiler. Regenerate that one projection with
`build/rustv-import --project lower web/runtime/entry.rv > bootstrap/web_entry.rs`.
Run `make check-web-seed` to compare it. The SDK builder generates the other
bindings in `build/web` at packaging time. Run `make check-lantern-web`
to exercise the installed game and console targets.
