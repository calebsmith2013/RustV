# Visual form editor

Run `rustv run designer` from a [generated project](../README.md).
The editor loads `layout.form` from that working directory. Select
a row for its properties, press **Apply**, then **Save**. Preview
validates temporary data without importing application callbacks.

**Start page** splits before the selected field. Select the first field
of a later page to **Join pages**. Dragging reorders fields while keeping
the same number of rows on each page. Removing the only field on a page
removes that page. **Undo** and **Redo** include these changes.

| File | Responsibility |
| --- | --- |
| [main.rv](main.rv) | Window, frame callback and Escape handling |
| [model.rv](model.rv) | Selection, undo and redo, field edits and revision checks on save |
| [properties.rv](properties.rv) | Typed inspectors for the form, a field or a rule |
| [controls.rv](controls.rv) | Pointer hit testing, drag destinations, keyboard shortcuts and preview |
| [paint.rv](paint.rv) | Toolbar, field list, inspector and status messages |

[Editor tests](../../../tests/programs/lantern/form_studio.rv) check the shared controls and use temporary directories for persistence.
