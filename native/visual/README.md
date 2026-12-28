# Lantern visual bindings

Native RustV modules connect [the Lantern SDK](../../docs/api/lantern.md) to
the pinned [engine](../../stdlib/lantern/) and [RustV-SDL](../../stdlib/rustv-sdl/).
Use [the portable helpers](../../core/lantern/README.md) for game logic
and [the application helpers](../lantern/README.md) for panels and input.

| Task | Sources |
| --- | --- |
| Create windows, track frame handles and run a game | [lantern.rv](lantern.rv), [widgets.rv](widgets.rv) |
| Position a desktop input method and keep previews out of recordings | [lantern.rv](lantern.rv), [effects.rv](effects.rv), [replay.rv](replay.rv) |
| Draw shapes, sprites and text | [polygons.rv](polygons.rv), [sprites.rv](sprites.rv), [typeface.rv](typeface.rv) |
| Apply lighting at the physical display resolution | [lighting.rv](lighting.rv), [light_pass.rv](light_pass.rv) |
| Decode sound and queue frame effects | [clips.rv](clips.rv), [effects.rv](effects.rv) |
| Read gamepads and support earlier contact APIs | [gamepad.rv](gamepad.rv), [contact_stream.rv](contact_stream.rv) |
| Share input names, play and record updates | [replay_keys.rv](replay_keys.rv), [replay_format.rv](replay_format.rv), [replay.rv](replay.rv) |

From the repository root, run `make check-lantern` for desktop applications.
Use `make check-lantern-web` with the WebAssembly toolchain to compare
browser playback. The [build rules](../../mk/playground.mk) lower these
sources to `build/visual/`. Relative includes for generated audio, lighting
and UI code resolve from that directory. Edit the RustV sources here.
