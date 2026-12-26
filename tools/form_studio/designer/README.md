# Visual form editor

Run `rustv run designer` from a [generated project](../README.md).
The editor loads `layout.form` from that working directory. Select
a row for its properties, press **Apply**, then **Save**. Preview
validates temporary data without importing application callbacks.

| File | Responsibility |
| --- | --- |
| [main.rv](main.rv) | Window, frame callback and Escape handling |
| [model.rv](model.rv) | Selection, undo and redo, field edits and revision checks on save |
| [properties.rv](properties.rv) | Typed inspectors for the form, a field or a rule |
| [controls.rv](controls.rv) | Pointer hit testing, drag destinations, keyboard shortcuts and preview |
| [paint.rv](paint.rv) | Toolbar, field list, inspector and status messages |

[Editor tests](../../../tests/programs/lantern/form_studio.rv) check the shared controls and use temporary directories for persistence.
