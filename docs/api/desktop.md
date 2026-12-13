# Render and control a desktop form

Use the full Linux SDK to render a JSON layout offscreen, in a virtual session or on a dedicated framebuffer. The layout contains a title, input fields, checks, actions and table column labels. See how to [respond to virtual display events](#respond-to-virtual-display-events).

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

### `desktop.update`

Send a command and two text arguments as a JSON array to the session. For example, `"line"` appends a log line and `"done"` updates status after an action. Supply an empty string for an unused argument. A failed write returns an error.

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

Start an interactive display on a nonempty framebuffer path with optional keyboard and pointer device paths. The call waits for a startup acknowledgement. Device, layout and engine failures propagate.
