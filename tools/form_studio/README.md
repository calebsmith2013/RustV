# Form Studio

[Create and edit a form](../../docs/toolchain.md#build-a-form-visually)
with `rustv new --form NAME` or `rustv new --form --web NAME`. These
files are embedded in the [project templates](../../bootstrap/starters.rs).
Each project gets one application entry point and an independent
[visual editor](designer/README.md).

| Source | Installed role |
| --- | --- |
| [desktop.rv](desktop.rv) | Desktop `main.rv` draws a Lantern window with a scrollable form. |
| [web.rv](web.rv) | Web `main.rv` serves a local signup form and validates each submission. |
| [events.rv](events.rv) | The application's `on_submit` function receives validated values. |
| [layout.form](layout.form) | The ordered fields, labels, defaults and rules for the workshop example. |

Select a field after the first and choose **Start page**. Use **Preview**
to move between steps. The desktop app keeps a draft in memory. The web
app sends the other pages' values back as hidden fields. Use public
sample data. Only a successful final check calls `on_submit`.

The app embeds its layout. Rebuild it after edits. The editor starts
from the file on disk and never rewrites the callback. Run
`make check-form-studio` from the repository root with both engine
submodules available.
