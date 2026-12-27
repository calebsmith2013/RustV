# cli

Build and test a command-line interface. Import with `use std cli;`.

[API guide](../../docs/api/cli.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Parse arguments and report diagnostics | `cli.flag`, `cli.command`, `cli.parse_args` |
| Test positional input and defaults | `cli.value`, `cli.positional`, `cli.required` |
| Validate numbers and count switches | `cli.number`, `cli.nonzero`, `cli.range` |
| Preserve native paths | `cli.file`, `cli.operand`, `cli.path_hint` |
| Collect repeated values | `cli.repeat`, `cli.allow_hyphen`, `cli.values` |
| Normalize named choices | `cli.choices`, `cli.describe_choices`, `cli.choice_alias` |
| Express relationships between options | `cli.required_unless`, `cli.conflicts`, `cli.requires` |
| Keep compatibility spellings | `cli.alias`, `cli.visible_alias`, `cli.short_only` |
| Dispatch a subcommand | `cli.subcommand`, `cli.command_alias`, `cli.hidden_command` |
| Tailor short and long help | `cli.summary`, `cli.author`, `cli.hide_choices` |
| Give generated help a stable layout | `cli.alphabetical`, `cli.fixed_width`, `cli.help_template` |
| Generate a completion script | `cli.completion` |
| Render a manual page | `cli.manpage` |

## Source files

[`cli.rv`](cli.rv) [`cli_bourne.rv`](cli_bourne.rv) [`cli_completion.rv`](cli_completion.rv) [`cli_elvish.rv`](cli_elvish.rv) [`cli_fish.rv`](cli_fish.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/command/cli.rv) links the implementation to the native runtime.

## Tests

[`stdlib.cli`](../../tests/contracts/stdlib/cli.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.cli --stage 2
```
