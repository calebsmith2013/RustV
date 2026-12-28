# io

Stream files, terminal input and local messages. Import with `use std io;`.

[API guide](../../docs/api/io.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Echo a line of text | `io.read_line`, `io.write_text`, `io.write_line` |
| Detect redirected streams | `io.stdin_terminal`, `io.stdout_terminal`, `io.stderr_terminal` |
| Prompt for private input | `io.prompt_line`, `io.secret_line` |
| Separate a header from a byte stream | `io.stdin`, `io.next_line`, `io.read_all` |
| Copy a bounded prefix | `io.read_stdin`, `io.stdout` |
| Read a file in chunks | `io.open`, `io.read_up_to`, `io.read_chunk` |
| Reposition a reader | `io.skip`, `io.seek_tail`, `io.seek` |
| Read a log as text | `io.open_text_file`, `io.tail_lines`, `io.read_remaining` |
| [Save a file](../../docs/api/io.md#save-a-file) | `io.save_file` |
| Publish output after validation | `io.stage`, `io.write`, `io.flush` |
| Serve one local message | `io.local_bind`, `io.local_accept`, `io.local_timeout` |
| Contact a local listener | `io.local_connect`, `io.local_exchange_line` |
| Relay standard input | `io.local_forward_stdin` |
| Read a framed message | `io.peek_byte`, `io.read_byte`, `io.read_exact` |
| Process lines within a scope | `io.with_reader`, `io.next_line_bounded`, `io.fold_lines` |
| Publish validated output | `io.with_writer`, `io.write_text_to`, `io.write_line_to` |
| Stream typed JSON Lines | `io.write_json_line`, `io.next_json_line`, `io.fold_json_lines` |
| Copy and inspect bounded chunks | `io.fold_chunks`, `io.for_each_chunk`, `io.copy_up_to` |
| Handle open and commit failures | `io.open_detailed`, `io.read_chunk_detailed`, `io.stage_detailed` |

## Source files

[`io.rv`](io.rv) [`io_frame.rv`](io_frame.rv) [`io_read.rv`](io_read.rv) [`io_write.rv`](io_write.rv)

The [SDK adapter](../../stdlib/modules/io/io_adapter.rv) links the implementation to the native runtime.

## Tests

[`stdlib.io`](../../tests/contracts/stdlib/io.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.io --stage 2
```
