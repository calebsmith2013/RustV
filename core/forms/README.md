# forms

Validate and submit a form. Import with `use std forms;`.

[API guide](../../docs/api/forms.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Design a reusable form | `forms.design`, `forms.insert_field`, `forms.move_field`, `forms.with_rules` |
| Save and reopen a design | `forms.encode_design`, `forms.decode_design`, `forms.instantiate` |
| [Split a form into steps](../../docs/api/forms.md#split-a-form-into-steps) | `forms.with_page_breaks`, `forms.advance_page`, `forms.bind_page` |
| Describe a booking | `forms.create`, `forms.input`, `forms.memo` |
| Guide the next edit | `forms.issues`, `forms.local_issue`, `forms.message`, `forms.touch` |
| Read a complete submission | `forms.enable`, `forms.enabled`, `forms.bind` |
| [Recover unfinished edits](../../docs/api/forms.md#recover-unfinished-edits) | `forms.start_draft`, `forms.draft_edit`, `forms.undo`, `forms.redo`, `forms.encode_draft`, `forms.restore_draft` |
| Review another editor's changes | `forms.draft_conflicts`, `forms.merge_draft` |
| Save a new reset point | `forms.changes`, `forms.commit`, `forms.reset` |
| Validate related fields and ignore late replies | `forms.apply_rules`, `forms.review`, `forms.resolve` |

## Source files

[`forms.rv`](forms.rv) [`forms_review.rv`](forms_review.rv) [`forms_design.rv`](forms_design.rv) [`forms_pages.rv`](forms_pages.rv)

The [shared module list](../../stdlib/modules/shared_modules.rv) connects this source to the native SDK and compiled web programs.

## Tests

[`stdlib.forms`](../../tests/contracts/stdlib/forms.rv) · [`stdlib.forms_review`](../../tests/contracts/stdlib/forms_review.rv) · [`stdlib.forms_design`](../../tests/contracts/stdlib/forms_design.rv) · [`stdlib.forms_pages`](../../tests/contracts/stdlib/forms_pages.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.forms stdlib.forms_review stdlib.forms_design stdlib.forms_pages --stage 2
```
