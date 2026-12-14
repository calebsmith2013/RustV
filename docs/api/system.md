# Use the clipboard and notifications

Use `std system` to handle an explicit action in a native application. The helpers run on a background worker. A desktop session and the operating system's permissions are required. For editing in a browser game, see [Lantern text input](lantern.md#edit-a-selection-with-the-keyboard).

## Copy a result or signal completion

Run this example with one argument. Choose `copy` to copy a result, `paste` to print the clipboard text or `notify` to request a desktop message. With no arguments the program only prints the choices. Clipboard contents can be private, so paste only when someone asks to see them.

```rustv
use std system;

fn main() -> result<unit> {
    let inputs = args();
    if list_len(inputs) == 1 {
        let choice = path_text(inputs[0])?;
        if choice == "copy" {
            system.copy_text("Orchard run • 240 points")?;
            return ok(());
        }
        if choice == "paste" {
            print(system.clipboard_text()?);
            return ok(());
        }
        if choice == "notify" {
            system.notify("Export finished", "Your animation is ready.")?;
            return ok(());
        }
    }
    print("Use copy, paste or notify.");
    return ok(());
}
```

### `system.copy_text`

Copy up to 1 MiB of UTF-8 text without NUL characters. The command receives the text as data. On Linux, install `wl-clipboard` for Wayland, or `xclip` or `xsel` for X11. On macOS the helper uses `pbcopy`. Windows uses Windows PowerShell and the system clipboard.

### `system.clipboard_text`

Read up to 1 MiB of UTF-8 text. Preserve whitespace, including trailing newlines. A missing helper, failed request, timeout or invalid text returns an error. On macOS the helper uses `pbpaste`. Linux and Windows use the same desktop tools as `copy_text`.

### `system.notify`

Request a plain-text notification with a nonblank title up to 128 bytes and a body up to 4,096 bytes. Neither field may contain NUL. This uses `notify-send` on Linux, `osascript` on macOS and a Windows notification icon through Windows PowerShell. A successful request may still be hidden by the desktop's notification settings.
