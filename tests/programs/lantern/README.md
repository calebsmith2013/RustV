# Lantern host programs

[Renderer and input fixtures](device/README.md) compare SDK output with
independent pixel calculations, SDL device events and recorded input.
Use `make check-render-fixtures` for the offline rendering tests.
[`lantern_effects.rv`](lantern_effects.rv) exercises the frame command
limit and checks text editing, scrolling, scaling and focus on a dummy
window. Run it with `make check-developer-lantern`.

[`developer.rv`](developer.rv) verifies a local revision and a saved
signature, checks pixels and compiles UEFI and Uno images. Run
`make check-developer-lantern` from a Git checkout with a commit.

[`kit_receipts.rv`](kit_receipts.rv) checks the developer installer's file
list, tree rules and SDL identity. `make check-developer-kit` also moves a
real installation and runs applications with it.

[`command_install.rv`](command_install.rv) checks that the standalone game installer matches each library to the command SDK. Run `make check-lantern-standalone` to exercise it in the installed kit.

Programs and replays for rendering, camera movement, collision and controls. Some require a Lantern SDK and a host device fixture.

- [`animation.rv`](animation.rv)
- [`camera.rv`](camera.rv)
- [`checkpoint.rv`](checkpoint.rv) opens a versioned local JSON save, preserves exact 64-bit player IDs and checks that rejected files survive.
- [`collision.rv`](collision.rv)
- [`contacts.rv`](contacts.rv)
- [Form Studio](form_studio.rv) covers editor changes, previews and concurrent saves. Its [HTTP checks](form_studio_web.rv) parse and serialize requests. The [project checks](form_studio_cli.rv) create both templates and exercise collision handling.
- [`ink_capture.rv`](ink_capture.rv) checks the dimensions and full contents of Lantern Ink’s initial software frame on standard input.
- [`print_studio_save.rv`](print_studio_save.rv) checks recovery across windows, redo validation and changes during review using an empty temporary store.
- [`sdk_profile.rv`](sdk_profile.rv) verifies the installed driver’s record profile and library checksums for both Lantern kits.
- [`signal_desk_save.rv`](signal_desk_save.rv) runs the table example against fresh temporary saves under `make check-lantern`. It changes the saved file twice while one window reviews an edit.

[Program index](../README.md) · [Test drivers](../../README.md)
