# html

Compose HTML pages and forms. Import with `use std html;`.

[API guide](../../docs/api/html.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Combine text with markup | `html.plain`, `html.escape`, `html.element` |
| Publish a form | `html.page`, `html.image`, `html.field` |
| [Collect answers across pages](../../docs/api/forms.md#split-a-form-into-steps) | `html.form_page`, `forms.bind_page` |
| Upload files and plot readings | `html.file_input`, `html.upload_form`, `html.sparkline` |
| Show progress as data arrives | `html.page_parts`, `html.progress`, `html.meter` |
| Play a recording | `html.audio`, `html.video`, `html.download` |
| Draw a waveform | `html.waveform` |

## Source files

[`html.rv`](html.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[Page rendering and binding](../../tests/contracts/stdlib/forms_pages.rv) runs in `stdlib.forms_pages`.

[`stdlib.html`](../../tests/contracts/stdlib/html.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.html --stage 2
```
