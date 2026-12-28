# env

Read inherited settings through `use std env;`. [The API guide](../../docs/api/env.md) covers missing values, native paths and text.

[`env.rv`](env.rv) validates lookup names, converts native values to text when requested and widens the process ID. Keep the operating system access in the [SDK adapter](../../stdlib/modules/env/adapter.rv).

Run `python3 tools/contracts.py stdlib.env --stage 2` after building stage 2. The [native path tests](../../tests/programs/storage/native_paths.rv) launch a separate process to check non-Unicode values.
