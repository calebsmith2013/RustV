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

Read a line with echo temporarily disabled on a Linux terminal. The prompt ends with a newline. The same 64 KiB input limit applies to redirected streams. EOF gives `none()` and other operating systems return an error.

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

Read the remaining bytes and fail if they exceed `limit`. Detecting overflow can consume one additional byte.

### `io.write_bytes`

Send the exact bytes to standard output and flush. No decoding or line ending is added.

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

Collect at most `limit` bytes from standard input. Reaching the limit succeeds even if more data follows. Use `io.read_all` to reject a larger input.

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

Set the absolute byte offset from the file’s start and return the new position. Standard input does not support this operation.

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

Consume the remaining text and return at most the last `count` lines in order without their line endings. A count of zero still reads to EOF.

### `io.read_remaining`

Read the rest of a text reader into one string, preserving line endings. Invalid UTF-8 and file errors propagate.

## Publish output after validation

Run in a scratch directory. Change the flag to `false` to discard the staged report. A failed write or an early return before committing leaves the existing destination untouched.

```rustv
use std io;

fn save(bool ready) -> result<unit> {
    let out = io.stage(path("report.txt"))?;
    io.write(out, b"total,42\n")?;
    if !ready { return io.discard(out); }
    return io.commit(out);
}

fn main() -> result<unit> {
    return save(true);
}
```

### `io.stage`

Create a temporary output file in the destination’s existing parent directory. A symlink or other non-regular destination is rejected. A new file starts with private permissions. Replacement preserves the existing file’s basic permission bits.

### `io.write`

Write the complete buffer to a writer. A write failure invalidates every copy of a staged writer so a partial file cannot be committed.

### `io.commit`

Flush and sync a staged file, replace its destination and close every copy of the writer. Unix directory sync can fail after replacement. For standard output this only flushes.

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

Wait up to `timeout_ms` milliseconds for one connection. A timeout returns `none()` and zero polls immediately. Accepted streams initially have no read or write timeout.

### `io.local_timeout`

Change the shared stream’s read and write timeout in milliseconds. Zero disables the timeout.

### `io.local_read_line`

Read one UTF-8 message with at most `max_bytes` before LF. A trailing CR counts toward the limit and is removed. Empty EOF yields `none()`. An oversized frame, timeout or decoding failure yields an error.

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

Connect to a Unix socket and apply the millisecond timeout to the connection and subsequent I/O. A missing or refused socket gives `none()`. Zero disables the timeout.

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
