# Full SDK display

[The desktop module](../../../stdlib/modules/desktop/) starts this RustV
program in the private Linux engine image. [main.rv](main.rv) selects an
offscreen PNG, a private virtual display or a dedicated Linux framebuffer.
The [desktop API](../../../docs/api/desktop.md) describes the layout and
update messages. Launch the program through that API so it receives the
correct mounts and pipes.

| Change | Files |
| --- | --- |
| Layout and line protocol | [wire.rv](wire.rv) and [session.rv](session.rv) |
| Commands, focus and selection | [app.rv](app.rv), [edit.rv](edit.rv) and [keys.rv](keys.rv) |
| Painting and hit testing | [view.rv](view.rv), [canvas.rv](canvas.rv) and [geometry.rv](geometry.rv) |
| Private X server and tray | [x11.rv](x11.rv) and [bus.rv](bus.rv) |
| Console input and pixel formats | [console.rv](console.rv) and [framebuffer.rv](framebuffer.rv) |

Run `make check-desktop-renderer` on x86-64 Linux. It builds the native
RustV entry point together with the synchronous geometry module and runs
the [form scenarios](tests.rv) and module tests. The checks open no
framebuffer, physical input device or host session bus. Building and
running these checks uses the X11, Cairo, PangoCairo, XKB, GLib and GIO
runtime libraries and XKB data from the [Linux image](../Dockerfile).

Run `make check-sdk-linux-full` to test packaged applications over the
private viewer and tray sockets. [The Gitbox display checks](../../../tests/gitbox/)
exercise actions, background jobs, folder selection and shutdown.
