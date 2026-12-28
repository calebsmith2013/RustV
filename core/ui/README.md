# ui

Build a point-and-click panel. Import with `use std ui;`.

[API guide](../../docs/api/ui.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Open a saved form | `ui.form_view`, `ui.form_position`, `ui.design_panel` |
| Scale a form | `ui.display`, `ui.display_form`, `ui.resize_form` |
| Validate before saving | `ui.control`, `ui.submit`, `ui.panel` |
| Capture the pointer | `ui.fields`, `ui.button`, `ui.pointer` |
| Disable a control during a save | `ui.enabled`, `ui.enable`, `ui.view_enable` |
| Show the selected text | `ui.focus`, `ui.selection`, `ui.lines` |
| Replace the model or layout | `ui.reset`, `ui.replace`, `ui.controls` |
| Scroll a form | `ui.view`, `ui.view_panel`, `ui.viewport` |
| Connect a window | `ui.placements`, `ui.scrollbars`, `ui.view_hit` |
| Open a menu or dialog | `ui.desktop`, `ui.front`, `ui.push_dialog` |
| Fit a menu to a small window | `ui.layers`, `ui.set_front`, `ui.close_dialog` |
| Pan and zoom a canvas | `ui.canvas`, `ui.fit_canvas`, `ui.projection` |
| Resize two panes | `ui.split`, `ui.split_parts`, `ui.split_move` |
| [Show provisional input](../../docs/api/ui.md#preview-a-conversion-in-a-form) | `ui.panel_preedit`, `ui.view_preedit`, `ui.pending_composition` |
| Compose a word and undo it once | `ui.compose`, `ui.preedit`, `ui.commit_composition` |
| Describe a panel to assistive technology | `ui.accessibility`, `ui.access_changes`, `ui.focus_issue` |

## Source files

[`ui.rv`](ui.rv) [`ui_input.rv`](ui_input.rv) [`ui_canvas.rv`](ui_canvas.rv) [`ui_overlay.rv`](ui_overlay.rv) [`ui_view.rv`](ui_view.rv) [`ui_display.rv`](ui_display.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[Keyboard and pointer navigation on paged forms](../../tests/contracts/stdlib/forms_pages.rv) runs in `stdlib.forms_pages`.

[`stdlib.ui`](../../tests/contracts/stdlib/ui.rv) · [`stdlib.ui_view`](../../tests/contracts/stdlib/ui_view.rv) · [`stdlib.ui_canvas`](../../tests/contracts/stdlib/ui_canvas.rv) · [`stdlib.ui_input`](../../tests/contracts/stdlib/ui_input.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.ui stdlib.ui_input stdlib.ui_view stdlib.ui_canvas --stage 2
```
