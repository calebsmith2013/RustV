# Compose byte readers and writers

Use the native `streams.Reader` and `streams.Writer` traits for a pipeline that works with memory, files or your own data source. Each operation returns the state for the next one. An empty read marks the end of input. A short read can be followed by more data.

## Read a header and copy the body

Read three bytes even when they arrive in pieces. Stop after two more bytes, keep both buffers and finish the copy. Only the last step flushes the writer.

```rustv
use std streams;
use std bytes;

fn main() -> result<unit> {
    let data = streams.from_bytes(b"v1:hello");
    let reader = streams.buffer_reader(data, 4)?;
    let writer = streams.buffer_writer(streams.sink(), 8)?;
    let (header, body) = streams.read_exact(reader, 3)?;
    let prefix = streams.pump(body, writer, 2)?;
    let tail = streams.transfer(prefix.source, prefix.output)?;
    let message = streams.contents(tail.output.output);
    print(bytes.utf8_lossy(header) + bytes.utf8_lossy(message));
    ok(())
}
```

```text
v1:hello
```

### `streams.from_bytes`

Open a memory cursor at offset zero. Reusing the original value reads from the start.

### `streams.sink`

Create an empty in-memory writer. Keep the return value of each `write`.

### `streams.contents`

Join the parts of a sink into one byte buffer. Flush a surrounding buffered writer first.

### `streams.buffer_reader`

Read ahead by up to the given capacity for small requests. Large requests can pass through directly. Use a capacity from 1 through 16,777,216 bytes. Keep the returned reader so the next call can use the prefetched bytes.

### `streams.buffer_writer`

Accumulate small writes until they reach the given threshold, from 1 through 16,777,216 bytes. A large write first drains pending parts and passes through directly. Call `flush()` to write the remainder. Dropping a value discards pending data.

### `streams.read_exact`

Return precisely the requested number of bytes and the advanced reader. Zero leaves it unchanged. Reads over 16,777,216 bytes and early ends of input return errors.

### `streams.pump`

Copy at most `limit` bytes in chunks up to 64 KiB. Return both states and the number of bytes copied in this call. A limit of zero leaves both states alone. Pending bytes can remain buffered.

### `streams.transfer`

Copy through end of input and flush the final writer, including for empty input. A failed read, write or flush propagates immediately. Changes to shared handles before an error remain in effect.

## Write a custom reader and writer

The reader below supplies one byte at a time. The writer counts the bytes it accepts. A reader implements `read(self, int size) -> result<(bytes, Self)>` and returns at most `size` bytes for a positive request. A writer implements `write(self, bytes data) -> result<Self>` and accepts the entire chunk or returns an error. Override `flush(self) -> result<Self>` if it holds pending data.

```rustv
use std streams;
use std bytes;

struct Repeat(int left);
impl streams.Reader for Repeat {
    fn read(self, int size) -> result<(bytes, Self)> {
        if size == 0 { return err("empty request"); }
        if self.left == 0 { return ok((b"", self)); }
        ok((b"x", Repeat(self.left - 1)))
    }
}

struct Count(int total);
impl streams.Writer for Count {
    fn write(self, bytes data) -> result<Self> {
        ok(Count(self.total + bytes.len(data)))
    }
}

fn main() -> result<unit> {
    let (first, rest) = streams.read_chunk(Repeat(4), 8)?;
    let copied = streams.transfer(rest, Count(bytes.len(first)))?;
    print(f"{copied.output.total} bytes");
    ok(())
}
```

```text
4 bytes
```

### `streams.read_chunk`

Request 1 through 16,777,216 bytes and return the chunk and next state. Reject an oversized response from a custom reader. Use this checked operation when reading an unfamiliar implementation.

## Copy a staged file

All copies of an [I/O handle](io.md) share a cursor or destination. The temporary directory keeps this example self-contained. The new file becomes visible only after the explicit commit.

```rustv
use std streams;
use std io;
use std fs;

fn main() -> result<unit> {
    let work = fs.temporary()?;
    let file = fs.join(work.path, "message.bin");
    let staged = io.stage(file)?;
    let output = streams.Output(staged);
    streams.transfer(streams.from_bytes(b"hello"), output)?;
    io.commit(staged)?;
    let file_reader = io.open(file)?;
    let saved = streams.transfer(streams.Input(file_reader), streams.sink())?;
    io.close(file_reader)?;
    print(f"{saved.count} saved");
    ok(())
}
```

```text
5 saved
```

### `streams.Input`

Adapt an `io.Reader` from a file or standard input. The caller owns the handle and closes it when done. Avoid mixing direct reads with a buffered adapter that has prefetched data.

### `streams.Output`

Adapt an `io.Writer`. Its flush calls `io.flush`. For a staged file, choose `io.commit` or `io.discard` after the pipeline finishes.

## Resume from saved memory state

Use the record constructors when you already have a cursor or pending bytes. For a fresh pipeline the helper functions validate the capacities for you.

```rustv
use std streams;
use std bytes;

fn main() -> result<unit> {
    let memory = streams.Memory(b"abcdef", 4);
    let reader = streams.BufferedReader(memory, 4, b"abcd", 2);
    let saved = streams.Sink([b"before "]);
    let writer = streams.BufferedWriter(saved, 8, [b">"], 1);
    let resume = streams.Transfer(reader, writer, 0);
    let done = streams.transfer(resume.source, resume.output)?;
    print(bytes.utf8_lossy(streams.contents(done.output.output)));
    ok(())
}
```

```text
before >cdef
```

### `streams.Memory`

Pair immutable bytes with the offset of the next byte. An offset past the end is invalid.

### `streams.Sink`

Start a sink with an ordered list of previously accepted chunks.

### `streams.BufferedReader`

Rebuild a reader from the advanced source, capacity, prefetched bytes and next offset within those bytes. The offset can equal the pending length.

### `streams.BufferedWriter`

Rebuild a writer from its destination, capacity, pending chunks and their total byte count. The count must be less than the capacity.

### `streams.Transfer`

Carry the current reader, writer and number of bytes copied together. To resume, pass its `source` and `output` to the next call.
