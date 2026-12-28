# Render and control a desktop form

Use the full Linux SDK to render a JSON layout offscreen, in a virtual session or on a dedicated framebuffer. The layout contains a title, input fields, checks, actions and table column labels. See how to [respond to virtual display events](#respond-to-virtual-display-events).

Install the matching full SDK when upgrading. Its `engines/` directory includes the compiled `rustv-desktop` helper. The same 1040 × 720 logical canvas drives snapshots, virtual sessions and framebuffer displays.

A [standalone command](../toolchain.md#build-a-standalone-command-sdk) can call these APIs. Set `RUSTV_SDK` to the matching full Linux SDK root when starting the command and pass `sdk_path()` to the renderer.

## Save an offscreen preview

Run in a scratch directory to create `preview.png`. Each field gives an identifier, label and initial value. Each action gives a key and a button caption. The form also supplies a Close button.

```rustv
use std desktop;
use std json;

json struct Form(text title, list<list<text>> fields, list<list<text>> checks,
                 list<list<text>> actions, list<text> columns);

fn main() -> result<unit> {
    let form = Form("Notes", [["name", "Name", "Ada"]], [["pin", "Pin"]],
                    [["show", "Show"]], ["Name", "State"]);
    return desktop.snapshot(sdk_path(), json.encode_record(form)?, path("preview.png"));
}
```

### `desktop.snapshot`

Render a form offscreen and publish a PNG in the destination’s existing parent directory. A renderer failure or response without a PNG signature returns an error. A successful call replaces the selected file.

## Respond to virtual display events

Start in a directory where `notes-screen` does not exist. The virtual display exposes `display.sock` inside that directory. Connect a compatible display client, press Show and close the form to finish. A real application can decode the event as JSON with `json.decode`.

```rustv
use std desktop;

fn main() -> result<unit> {
    let form = "{\"title\":\"Notes\",\"fields\":[],\"checks\":[],\"actions\":[[\"show\",\"Show\"]],\"columns\":[\"Name\",\"State\"]}";
    let screen = desktop.virtual(sdk_path(), form, path("notes-screen"))?;
    while let some(event) = desktop.next(screen)? {
        print(event);
        desktop.update(screen, "line", "Received a request", "")?;
        desktop.update(screen, "done", "Ready", "")?;
    }
    return ok(());
}
```

### `desktop.virtual`

Start a new offscreen session in a fresh owner-only directory. A pre-existing directory, unavailable Linux display engine or failed startup returns an error. The final session handle owns the display lifetime.

### `desktop.next`

Wait for one newline-terminated JSON event from the display. The returned text includes the newline. EOF gives `none()`. Incomplete or oversized lines beyond the 1 MiB read limit fail.

## Work with the form

Start the example in a directory without `welcome-screen`. Connect to its virtual display, edit the name and press **Greet**. Each action appends one greeting to the log and marks the form ready for another action.

```rustv
use std desktop;
use std json;

fn main() -> result<unit> {
    let layout = "{\"title\":\"Welcome\",\"fields\":[[\"name\",\"Name\",\"Ada\"]],\"checks\":[],\"actions\":[[\"show\",\"Greet\"]],\"columns\":[]}";
    let screen = desktop.virtual(sdk_path(), layout, path("welcome-screen"))?;
    while let some(event) = desktop.next(screen)? {
        let record = json.parse(event)?;
        let field = option_ok_or(json.pointer(record, "/fields/name"), "missing name")?;
        let name = option_ok_or(json.text(field), "expected a name")?;
        desktop.update(screen, "line", "Hello, " + name, "")?;
        desktop.update(screen, "done", "Ready", "")?;
    }
    ok(())
}
```

### `desktop.update`

Send a command and two text arguments as a JSON array to the session. For example, `"line"` appends a log line and `"done"` updates status after an action. Supply an empty string for an unused argument. A failed write returns an error.

Press Tab or Shift+Tab to move between controls. Press Space or Enter to operate a focused button. Select text with Shift and the arrow keys or drag across a field. Ctrl+A selects the field, Ctrl+Z undoes an edit and Ctrl+Y redoes it. Copy, cut and paste with Ctrl+C, Ctrl+X and Ctrl+V stay inside this form session. A field holds up to 65,536 UTF-8 bytes. The editor moves across whole graphemes, including combining accents.

A button sends an event such as `{"action":"show","fields":{"name":"Ada"},"checks":{"pin":false}}`. Set unique nonempty identifiers within each group. Fields and checks keep their values across actions. An ordinary form waits for a `done` update before enabling its action buttons again. A button keyed `clear` resets the table and log locally. Drag the divider to resize these panels and use the wheel or Page Up and Page Down to scroll.

| Update | First argument | Second argument | Result |
| --- | --- | --- | --- |
| `row` | Stable row name | Status | Add the row or replace its second cell in place |
| `row_detail` | Existing row name | Detail | Set the third cell |
| `line` | Message | Empty | Append to the activity log |
| `summary` | Caption | Empty | Change the optional summary above the table |
| `done` | Status | Empty | Finish a regular action |
| `quit` | Empty | Empty | Close the display |

Use up to three result columns. The display retains up to 2,000 log lines within 8 MiB and 65,536 table rows within 32 MiB, including the row lookup keys. Send individual updates as complete lines of at most 1 MiB including the newline.

**Choose a directory**

Add `"directory"` as the fourth entry in a field, for example `["folder","Folder",".","directory"]`. Browse sends the action `directory` with the two fields `field` and `path`. The application chooses which directories to expose. Reply with a `directories` update whose first argument is the field identifier and whose second argument contains JSON such as `{"location":"/projects","parent":false,"children":["demo","notes"]}`. Double-click a folder or press Enter to request its contents. Use this folder commits the location and Escape cancels.

**Keep a tray session running**

Supply a `tray` object with `service` (a D-Bus service name), `id` (an icon basename), `description` and optionally `icon` (a base64 PNG up to 1024 × 1024). A virtual tray starts collapsed and publishes `bus.sock` beside `display.sock`. Close hides the form. The tray button or an `activate` update restores it. Tray actions can run concurrently. Send one `job_done` with a log message per completed action, including each directory request.

Specify checks as `[key,label]` or `[key,label,onAction,offAction]` for immediate events. An optional `sheet` object gives an `open` action key, a `title` and its own `actions` array. Send `sheet_text` with multiline text as the first argument to update its contents. See the [Gitbox form](https://github.com/ktheindifferent/RustV/blob/main/ports/gitbox/gui/gitbox_gtk.rv) for a working example.

## Select a display at launch

Pass a JSON layout as the first argument and choose a virtual directory with the second. If a third argument names a dedicated framebuffer, the program uses that device instead. Only select a device that belongs to this application. The two empty input arguments leave keyboard and pointer paths unspecified.

```rustv
use std desktop;
use std fs;
use std encoding;

fn main() -> result<unit> {
    let argv = args();
    if list_len(argv) < 2 { return err("Expected a layout file and session directory"); }
    let form = encoding.text(fs.read_regular_bounded(argv[0], 65536)?)?;
    let screen = if list_len(argv) == 3 {
        desktop.open(sdk_path(), form, fs.display(argv[2]), "", "")?
    } else {
        desktop.resume_virtual(sdk_path(), form, argv[1])?
    };
    while let some(event) = desktop.next(screen)? { print(event); }
    return ok(());
}
```

### `desktop.resume_virtual`

Start a virtual session with recovery of an unused private display directory. It can also create a new directory. Active directories and sockets still in use return an error.

### `desktop.open`

Start an interactive display on a nonempty framebuffer path with optional keyboard and pointer device paths. The call waits for a startup acknowledgement. Device, layout and engine failures propagate. Use a numbered `/dev/fbN` truecolor device with non-overlapping RGB channels at 16, 24 or 32 bits per pixel. Input paths, when supplied, must name numbered `/dev/input/eventN` devices. The SDK scales to the visible viewport, preserves row padding and leaves the device mode unchanged.
