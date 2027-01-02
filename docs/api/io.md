# Stream files, terminal input and local messages

Choose a buffered `io.Reader` to mix line and byte operations. For one-shot reads or path checks see [filesystem operations](fs.md). Copies of a reader or staged writer share its state.

## Echo a line of text

Supply a line of standard input or leave it empty to see the end-of-input branch. A blank line still counts as a line.

```rustv playground
use std io;

fn main() -> result<unit> {
    if let some(line) = io.read_line()? {
        io.write_text("Read ")?;
        io.write_line(line)?;
    } else {
        io.write_line("No input")?;
    }
    return ok(());
}
```

```text
No input
```

### `io.read_line`

Read a UTF-8 line from standard input and remove its LF or CRLF ending. End of input gives `none()`. Invalid UTF-8 or an I/O failure gives an error.

### `io.write_text`

Write text to standard output and flush without adding a newline. Write and flush errors propagate.

### `io.write_line`

Write text followed by LF and flush standard output. Propagate the result to detect a closed pipe.

## Detect redirected streams

Check each stream separately. For example, a program can read from a pipe and still display progress on the terminal attached to standard error. The playground simulates redirected streams.

```rustv playground
use std io;

fn main() {
    if io.stdin_terminal() { print("Interactive input"); }
    if io.stdout_terminal() { print("Interactive output"); }
    if io.stderr_terminal() { print("Interactive diagnostics"); }
    if !io.stdin_terminal() { print("Reading a stream"); }
}
```

```text
Reading a stream
```

### `io.stdin_terminal`

Test whether standard input is a terminal. Use this before displaying interactive prompts.

### `io.stdout_terminal`

Test whether standard output is a terminal. This lets a formatter omit decoration when piping output.

### `io.stderr_terminal`

Test whether standard error is a terminal. Use this independently of standard output for progress messages.

## Prompt for private input

On Linux, type a name and a short private note at the terminal. The program confirms receipt without echoing the note. Both prompts return an option so closing input can cancel the operation.

```rustv
use std io;

fn main() -> result<unit> {
    if !io.stdin_terminal() { return err("Use a terminal"); }
    let some(name) = io.prompt_line("Name? ")? else { return ok(()); };
    if let some(note) = io.secret_line("Private note")? {
        io.write_line(text_join(["Received a note from", name], " "))?;
    }
    return ok(());
}
```

### `io.prompt_line`

Flush a prompt without a newline, then read one UTF-8 line. The 64 KiB limit includes its ending. Trailing CR and LF characters are removed, and EOF gives `none()`.

### `io.secret_line`

Read a line with echo temporarily disabled on a Unix or Windows terminal. The prompt ends with a newline. The same 64 KiB input limit applies to redirected streams. EOF gives `none()`. Targets without terminal control return an error.

## Separate a header from a byte stream

Pipe a text header ending in LF followed by binary data into this example. Only the body reaches standard output. Use a single reader for both steps so bytes already buffered remain available.

```rustv
use std io;

fn main() -> result<unit> {
    let input = io.stdin();
    let some(header) = io.next_line(input)? else { return err("Missing header"); };
    let body = io.read_all(input, 1048576)?;
    return io.write_bytes(body);
}
```

### `io.stdin`

Get a reader for the process-wide standard input buffer. Reading through one handle advances all the others.

### `io.next_line`

Read the next UTF-8 line from a reader, stripping an LF or CRLF ending. EOF returns `none()` and an unterminated last line still counts. Binary data may cause a decoding error.

### `io.read_all`

Read the remaining bytes and fail if they exceed `limit`. Detecting overflow consumes one additional byte. A subsequent read on the same handle starts after that byte. The maximum `int` limit reads through EOF.

### `io.write_bytes`

Send the exact bytes to standard output and flush. No decoding or line ending is added.

## Save a file

Use a path and a complete byte buffer. Handle an error in the current
window so the user can keep working. On a desktop this example creates
or replaces `notes.txt` in the working directory.

```rustv playground
use std io;

fn main() {
    match io.save_file(path("notes.txt"), b"Buy paper\n") {
        ok(_) { print("Ready"); }
        err(problem) { print(problem); }
    }
}
```

```text
Ready
```

### `io.save_file`

Return `result<unit>`. On native systems, publish the complete file
using [a staged writer](#publish-output-after-validation). The parent
directory must exist. An empty buffer produces an empty file. Use
[`io.with_writer`](#publish-validated-output) to produce the contents in several steps.

In the playground and compiled web apps, offer a download. Only the last
path component is used. An empty or unusable name becomes
`rustv-output.bin`. Success means the worker accepted the bytes. The user
still needs to choose the download. The worker keeps the last successful
offer in the current response. An offer over 8 MiB returns an error and
leaves the previous offer intact. The playground also enforces its ordinary
memory and execution limits.

## Copy a bounded prefix

Pipe data into the program to copy up to 512 bytes. More input can remain unread. Pass the writer to other output routines before committing if you want to add a trailer.

```rustv
use std io;

fn main() -> result<unit> {
    let prefix = io.read_stdin(512)?;
    let output = io.stdout();
    io.write(output, prefix)?;
    return io.commit(output);
}
```

### `io.read_stdin`

Collect at most `limit` bytes from standard input. Reaching the limit succeeds even if more data follows. Use `io.read_all` with a native reader to reject a larger input.

Compiled web programs can read from the input supplied at launch. A [compiled console](../cli.md#read-binary-input-in-a-compiled-console) can accept raw bytes. `io.read_stdin` and `io.read_line` share one cursor. A line containing invalid UTF-8 returns an error and advances past that line. This can happen if a byte read splits a multibyte character.

### `io.stdout`

Get a writer for standard output. Committing it flushes the stream. Discarding it cannot undo bytes already written.

## Read a file in chunks

Create `sample.bin` with at least four bytes. Read its four-byte header, then count bytes in the remaining chunks. A short chunk can be followed by another chunk.

```rustv
use std bytes;
use std io;

fn main() -> result<unit> {
    let input = io.open(path("sample.bin"))?;
    let header = io.read_up_to(input, 4)?;
    if bytes.len(header) != 4 { return err("Short header"); }
    let mut total = 0;
    while true {
        let part = io.read_chunk(input, 8192)?;
        if bytes.len(part) == 0 { break; }
        total = total + bytes.len(part);
    }
    print(int_text(total));
    return ok(());
}
```

### `io.open`

Open a buffered file reader positioned at the start. Open again for an independent position. A missing or unreadable file returns an error.

### `io.read_up_to`

Keep reading until `size` bytes arrive or EOF occurs. Sizes from zero through 16 MiB are valid. Check the returned length for a complete record.

### `io.read_chunk`

Perform one read of up to `size` bytes, retrying interruptions. The size must be between one byte and 16 MiB. Empty output means EOF.

## Reposition a reader

Use a file with at least 16 bytes. The example skips its first four bytes, finds the last four bytes, then returns to the beginning. Print the positions to see the difference between a distance and an offset.

```rustv
use std io;

fn main() -> result<unit> {
    let reader = io.open(path("sample.bin"))?;
    print(int_text(io.skip(reader, 4)?));
    print(int_text(io.seek_tail(reader, 4)?));
    print(int_text(io.seek(reader, 0)?));
    return ok(());
}
```

### `io.skip`

Advance by a byte count and return the distance traversed. A pipe can stop short at EOF. A seekable file can advance past its end.

### `io.seek_tail`

Move to `length` bytes before the end and return the resulting absolute offset. Standard input, positions before the start and lengths outside the signed seek range fail.

### `io.seek`

Set the absolute byte offset from the file’s start and return the new position. You can seek past the end of the file. Offsets above `0x7fffffffffffffff` fail without moving the cursor. Standard input does not support this operation.

## Read a log as text

Open `app.log` twice. The first pass retains just the last three lines. The second reads the complete file with its original line endings. Both passes expect UTF-8.

```rustv
use std io;

fn main() -> result<unit> {
    let log = path("app.log");
    let reader = io.open_text_file(log)?;
    for line in io.tail_lines(reader, 3)? { print(line); }
    let all = io.read_remaining(io.open_text_file(log)?)?;
    return io.write_text(all);
}
```

### `io.open_text_file`

Open a buffered file as a shared `io.TextReader`. Decoding takes place when a text operation reads it.

### `io.tail_lines`

Consume the remaining text and return at most the last `count` lines in order without their line endings. A count of zero still reads to EOF and reports invalid UTF-8. The buffer grows only as lines arrive, up to `count` lines.

### `io.read_remaining`

Read the rest of a text reader into one string, preserving line endings. Invalid UTF-8 and file errors propagate.

## Publish output after validation

Run in a scratch directory. Change the flag to `false` to discard the staged report. A failed write or an early return before committing leaves the existing destination untouched.

```rustv
use std io;
use std task;

fn save(bool ready, option<task.Cancellation> stop) -> result<unit> {
    let out = io.stage(path("report.txt"))?;
    io.write(out, b"total,42\n")?;
    io.flush(out)?;
    if !ready { return io.discard(out); }
    if let some(token) = stop {
        if !io.commit_until(out, token)? { return err("Deadline expired"); }
        return ok(());
    }
    return io.commit(out);
}

fn main() -> result<unit> {
    return save(true, some(task.deadline(task.cancellation(), 30000)));
}
```

### `io.stage`

Create a temporary output file in the destination’s existing parent directory. A symlink or other non-regular destination is rejected. A new file starts with private permissions. Replacement preserves the existing file’s basic permission bits. On Unix it leaves set-user-ID, set-group-ID and sticky bits clear.

### `io.write`

Write the complete buffer to a writer. A write failure invalidates every copy of a staged writer so a partial file cannot be committed.

### `io.flush`

Send pending bytes to the underlying writer. This flushes standard output and leaves a staged file open for further writes. Use `io.commit` to synchronize and publish that file. The [stream adapters](streams.md) also flush through this call.

### `io.commit`

Flush and sync a staged file, replace its destination and close every copy of the writer. Unix directory sync can fail after replacement. For standard output this only flushes.

### `io.commit_until`

Close all copies of a staged file and return `ok(true)` after successful publication. Pass a `task.Cancellation` token from `task.deadline` or `task.cancellation`. Cancellation observed before flushing or at the final check before replacement discards the temporary file and returns `ok(false)`. Once replacement starts, wait for its actual result. Directory sync can fail after replacement. Standard output and writers borrowed from a callback cannot be committed this way.

### `io.discard`

Close a staged writer without publishing. Dropping its final handle also abandons the file. Closing an already closed stage returns an error.

## Serve one local message

On Unix, run this listener and then the client below in a second terminal in the same directory. Use a dedicated subdirectory because binding sets the parent permissions to `0o700`. The listener waits up to 30 seconds for a connection.

```rustv
use std io;

fn main() -> result<unit> {
    let file = path("echo-private/service.sock");
    let some(server) = io.local_bind(file)? else { return err("Already active"); };
    if let some(peer) = io.local_accept(server, 30000)? {
        io.local_timeout(peer, 5000);
        if let some(message) = io.local_read_line(peer, 4096)? {
            io.local_write_line(peer, message)?;
        }
    }
    return ok(());
}
```

### `io.local_bind`

Listen on a Unix socket in a private directory, creating the directory if needed. The socket mode is `0o600`. An active listener yields `none()`, a stale socket can be replaced, and a non-socket entry fails. Dropping the last listener removes its socket.

### `io.local_accept`

Wait up to `timeout_ms` milliseconds for one connection. A timeout returns `none()` and zero polls immediately. On Windows, the timeout includes waiting for an earlier accept on the same named pipe. Accepted streams initially have no read or write timeout.

### `io.local_timeout`

Change the shared stream’s read and write timeout in milliseconds. Zero disables the timeout.

### `io.local_read_line`

Read one UTF-8 message with at most `max_bytes` before LF. A trailing CR counts toward the limit and is removed, even if the LF arrives separately. A lone LF gives `some("")` and empty EOF gives `none()`. An oversized frame, timeout or decoding failure yields an error. After a timeout, retry to continue the same line. A pending Windows pipe read stays with its stream until the next call or until the stream closes. After a size error, increase `max_bytes` or close the connection. A decoding failure consumes that line.

### `io.local_write_line`

Write UTF-8 text followed by LF and flush the local stream. Keep embedded newlines out of a single message. A broken connection or timeout returns an error.

## Contact a local listener

With the echo listener running, this client prints `hello`. Handle the missing listener case separately from a connection failure.

```rustv
use std io;

fn main() -> result<unit> {
    let file = path("echo-private/service.sock");
    let some(peer) = io.local_connect(file, 2000)? else { return err("Start the server"); };
    print(io.local_exchange_line(peer, "hello")?);
    return ok(());
}
```

### `io.local_connect`

Connect to a Unix socket and apply the millisecond timeout to the connection and subsequent I/O. A missing or refused socket gives `none()`. A busy listener can take several attempts. They share the original timeout. Zero disables the timeout.

### `io.local_exchange_line`

Send one line and read one reply of up to 65,536 bytes. EOF before the reply, a timeout or a framing error fails the exchange.

## Relay standard input

Start the echo listener again, then run this program and type a line. Leave input open while waiting for the reply. The background sender owns standard input during the relay.

```rustv
use std io;

fn main() -> result<unit> {
    let file = path("echo-private/service.sock");
    let some(peer) = io.local_connect(file, 10000)? else { return err("No listener"); };
    io.local_forward_stdin(peer)?;
    if let some(reply) = io.local_read_line(peer, 4096)? { print(reply); }
    return ok(());
}
```

### `io.local_forward_stdin`

Start a background thread that copies raw standard input to the local stream. The result reports startup failures. The thread shuts down the socket when forwarding ends, including at EOF.

## Read a framed message

A file named `message.bin` holds the bytes `ABC|tea`. Check a byte without advancing the cursor, then mix exact reads with delimited fields. The byte after the last delimiter can start a final unterminated record.

```rustv
use std io;
use std encoding;

fn main() -> result<unit> {
    let input = io.open(path("message.bin"))?;
    if io.peek_byte(input)? != some(65) { return err("header"); }
    let first = option_ok_or(io.read_byte(input)?, "empty")?;
    let next = encoding.text(io.read_exact(input, 1)?)?;
    let last = option_ok_or(io.read_until(input, 124, 8)?, "field")?;
    let offset = io.tell(input)?;
    print(f"{first} {next} {encoding.text(last)?} at {offset}");
    let name = option_ok_or(io.read_until(input, 124, 8)?, "name")?;
    print(encoding.text(name)?);
    io.close(input)
}
```

```text
65 B C at 4
tea
```

### `io.peek_byte`

Return the next byte as an integer from 0 through 255 without consuming it, or `none` at EOF. Waiting for input can block on a pipe.

### `io.read_byte`

Return the next byte and advance by one, or return `none` at EOF.

### `io.read_exact`

Read exactly the requested byte count, up to 16 MiB. A zero-length request succeeds on an open reader. A short final read consumes the remaining bytes and returns an error.

### `io.read_until`

Read a binary field up to a single delimiter byte. The delimiter is consumed and excluded from the result. With delimiter `10`, a preceding CR stays in the field and counts toward the limit. Use `io.next_line_bounded` to remove CRLF. Two successive delimiters enclose an empty field. EOF with no bytes left returns `none`. Supply a limit from 1 byte through 16 MiB. An oversized field is discarded through the delimiter or EOF before returning an error. This limits buffering. A live stream can still take time to reach its next delimiter.

### `io.tell`

Return the byte offset of the next read, accounting for buffered data. Requires a seekable file.

### `io.close`

Close a file opened with `io.open`, including all its aliases. Repeated closes succeed. Standard input and scoped readers cannot be closed manually.

## Process lines within a scope

Put `1`, `2` and `3` on separate lines in `numbers`. The first pass totals the file and the second prints each line number. A limit applies to each line independently. These operations also work with `io.stdin()` in a native program.

```rustv
use std io;

fn main() -> result<unit> {
    let sum = io.with_reader(path("numbers"), |input| {
        io.fold_lines(input, 16, 0, |total, number, line| ok(total + parse_int(line)?))
    })?;
    print(f"sum {sum}");
    let input = io.open(path("numbers"))?;
    io.next_line_bounded(input, 16)?;
    io.for_each_line(input, 16, |number, line| {
        print(f"{number} read {line}");
        ok(())
    })?;
    io.close(input)
}
```

```text
sum 6
1 read 2
2 read 3
```

### `io.with_reader`

Open the file, run the callback and close the reader on return, including early returns through `?`. Opening failure skips the callback. Copies handed out by the callback expire with the scope, even when the future is dropped.

### `io.next_line_bounded`

Read one UTF-8 line with a byte limit from 1 through 16 MiB. The limit excludes LF or CRLF. A lone final CR counts as data. Return `some("")` for a blank line and `none` at EOF. Invalid UTF-8 and overlong lines are consumed through the line ending or EOF before reporting an error.

### `io.fold_lines`

Call the step with the accumulator, one-based line number and text. Numbering starts at one for each call, from the current cursor. Return the initial accumulator for empty input. Stop at the first reading or callback error and include the line number. The next line remains available after a callback error.

### `io.for_each_line`

Visit each line with its one-based number and text under the same limit and stopping rules. Return `ok(())` from the callback to continue.

## Publish validated output

Write a complete file to a temporary location beside `names.txt`. Running this example replaces `names.txt` on success. Return an error from the callback to keep the previous file.

```rustv
use std io;

fn main() -> result<unit> {
    let file = path("names.txt");
    io.with_writer(file, |out| {
        io.write_text_to(out, "Daily ")?;
        io.write_line_to(out, "menu")?;
        io.write_lines(out, ["tea", "coffee"])
    })?;
    io.with_reader(file, |input| {
        io.for_each_line(input, 24, |number, item| {
            print(item);
            ok(())
        })
    })
}
```

```text
Daily menu
tea
coffee
```

### `io.with_writer`

Stage output and run a callback. An error discards the staged file. On success commit it and return the callback value. Only the scope can commit or discard the writer. Copies expire on return or cancellation. The same file and permission rules as `io.stage` and `io.commit` apply, including possible directory sync errors after replacement.

### `io.write_text_to`

Write a UTF-8 string without a terminator to an open writer.

### `io.write_line_to`

Write UTF-8 text followed by one LF byte. Embedded line breaks remain in the text.

### `io.write_lines`

Write the list in order, adding one LF after each element. Stop at the first write error.

## Stream typed JSON Lines

Each line encodes a separate record. A newline inside a JSON string stays escaped. Running this example replaces `orders.jsonl`. A bad field in the second entry would identify both line 2 and the field path.

```rustv
use std io;
use std json;

json struct Order(text name, int units);

fn main() -> result<unit> {
    let file = path("orders.jsonl");
    io.with_writer(file, |out| {
        io.write_json_line(out, Order("tea", 3))?;
        io.write_json_line(out, Order("coffee", 2))
    })?;
    let total = io.with_reader(file, |input| {
        io.fold_json_lines::<Order, int>(input, 128, 0, |sum, row, order| ok(sum + order.units))
    })?;
    print(f"{total} units");
    let input = io.open(file)?;
    let some(order) = io.next_json_line::<Order>(input, 128)? else { return err("empty"); };
    print(order.name);
    io.for_each_json_line::<Order>(input, 128, |row, next| { print(next.name); ok(()) })?;
    io.close(input)
}
```

```text
5 units
tea
coffee
```

### `io.write_json_line`

Encode a value that satisfies `json` and append one LF. The encoder finishes before writing the record.

### `io.next_json_line`

Read and decode one bounded UTF-8 line. An empty line is invalid JSON. EOF returns `none`. You can resume after a bad record.

### `io.fold_json_lines`

Decode one record at a time and call the step with the accumulator, one-based line number and typed value. The explicit type parameters are record type, then accumulator type. A read, decode or callback error stops the fold on that line.

### `io.for_each_json_line`

Pass the one-based line number and decoded record to a visitor. Returns the first error with its line number.

## Copy and inspect bounded chunks

Use `message.bin` containing `ABC|tea`. The example replaces `header.bin` and `body.bin` with a prefix and the validated remainder. For a strict size limit, propagate the copy error out of `with_writer` to discard a partial file.

```rustv
use std io;
use std bytes;

fn main() -> result<unit> {
    let input = io.open(path("message.bin"))?;
    let total = io.fold_chunks(input, 4, 0, |count, offset, chunk| ok(count + bytes.len(chunk)))?;
    io.seek(input, 0)?;
    io.for_each_chunk(input, 4, |offset, data| ok(()))?;
    io.seek(input, 0)?;
    let a = io.with_writer(path("header.bin"), |out| io.copy_up_to(input, out, 4))?;
    let b = io.with_writer(path("body.bin"), |out| io.copy_bounded(input, out, 3))?;
    io.close(input)?;
    print(f"{total} bytes split into {a} and {b}");
    ok(())
}
```

```text
7 bytes split into 4 and 3
```

### `io.fold_chunks`

Call the step with the accumulator, zero-based offset and a nonempty chunk up to the requested size. Offsets count bytes consumed by this call. Reads can be short. Choose a size from 1 byte through 16 MiB. The first read or callback error includes the offset.

### `io.for_each_chunk`

Visit each nonempty chunk with its starting offset. A failed visit stops before reading another chunk.

### `io.copy_up_to`

Copy at most the requested byte count in chunks up to 64 KiB. Return the actual count, possibly zero. Leave any remaining bytes unread.

### `io.copy_bounded`

Copy through EOF or fail if the input exceeds the total limit. Check the next byte without consuming it. On overflow the writer already contains the allowed prefix. Use a scoped writer when a partial result would be invalid.

## Handle open and commit failures

Use these variants to keep a structured cause while staging, publishing or reading a file. The example publishes the original and then copies it under a deadline.

```rustv
use std error;
use std fs;
use std io;
use std task;

fn main() -> result<unit> {
    let dir = fs.temporary()?;
    let original = fs.join(dir.path, "original");
    let out = error.into_text(io.stage_detailed(original))?;
    io.write(out, b"42")?;
    error.into_text(io.commit_detailed(out))?;
    let input = error.into_text(io.open_detailed(original))?;
    let data = error.into_text(io.read_chunk_detailed(input, 8))?;
    io.close(input)?;
    let copy = error.into_text(io.stage_detailed(fs.join(dir.path, "copy")))?;
    io.write(copy, data)?;
    let stop = task.deadline(task.cancellation(), 5000);
    if error.into_text(io.commit_until_detailed(copy, stop))? {
        print("saved");
    }
    ok(())
}
```

```text
saved
```

### `io.open_detailed`

Open an input file. [Inspect the cause](error.md#identify-a-system-failure) to distinguish `not_found` from `permission_denied`.

### `io.read_chunk_detailed`

Read a chunk with the same size limits as `io.read_chunk`. An empty result indicates end of input. A closed reader reports `closed`.

### `io.stage_detailed`

Prepare a temporary sibling. A non-regular destination reports `invalid_target`. Other failures retain the operating system cause.

### `io.commit_detailed`

Flush and publish the staged file. The outer message identifies the failed operation. If syncing the parent directory fails after replacement, the new file is already visible.

### `io.commit_until_detailed`

Use the cancellation and publication rules of `io.commit_until`. A cancellation observed before replacement yields `ok(false)`. Publication yields `ok(true)`. An I/O error retains its cause.
