# Run programs and communicate with children

Pass each argument separately to keep spaces and punctuation intact. Use [standard I/O](io.md) for the child’s side of a line protocol. The examples that relaunch the executable check `args()` first so the child performs its work only once.

## Choose how to capture output

On a Unix host with `printf` on the executable search path, compare bounded text, separate output channels and direct terminal output. All three calls pass one message containing a space.

```rustv
use std process;

fn main() -> result<unit> {
    let program = path("printf");
    let words = ["%s\n", "Hello RustV"];
    let message = process.read_text(program, words, 1024)?;
    let report = process.capture_command(program, words)?;
    if !report.success { return err(report.stderr); }
    if report.stdout != message { return err("Output changed"); }
    if let some(status) = process.run_inherited(program, words)? {
        return err(status);
    }
    return ok(());
}
```

### `process.read_text`

Capture up to `maximum` bytes of UTF-8 standard output from a successful program. Input and error output are disconnected. Oversize output, invalid UTF-8, startup failure and nonzero exit all return errors.

### `process.capture_command`

Collect separate `stdout` and `stderr` strings plus a `success` flag. A failed exit still gives a record. Invalid text is replaced during decoding. Use only when the complete output fits in memory.

### `process.run_inherited`

Run a program with the parent’s standard streams and wait for it. Success gives `none()`, an unsuccessful exit gives a status string, and failure to start or wait gives an error.

## Run a fixed shell command

Use a trusted, fixed script when shell syntax is necessary. This example expects a POSIX shell and prints the working directory. Pass variable arguments separately with `process.read_text`.

```rustv
use std process;

fn main() -> result<unit> {
    print(process.shell_text(sdk_path(), "pwd", 4096)?);
    return ok(());
}
```

### `process.shell_text`

Capture bounded UTF-8 output from a script in the SDK shell or host shell. Full Linux installations can use bundled Dash. Fallbacks are `cmd.exe` on Windows and `sh` elsewhere. Excess output and unsuccessful exits are errors.

## Stream child diagnostics

Build and run this program with no arguments. It invokes itself twice, once via its executable path and once with the convenience call. Drain each pipe before waiting so a child writing a large amount of output can finish.

```rustv
use std process;

fn show(process.Invocation job) -> result<unit> {
    while let some(line) = process.next_line(job)? { print(line); }
    let status = process.finish(job)?;
    if status != 0 { return err(int_text(status)); }
    return ok(());
}

fn main() -> result<unit> {
    if list_len(args()) > 0 {
        print("Child ready");
        return ok(());
    }
    let program = process.executable()?;
    show(process.start_program(program, [path("worker")])?)?;
    return show(process.start_self([path("worker")])?);
}
```

### `process.executable`

Return the current executable’s native path as reported by the operating system. Failure to identify it yields an error.

### `process.start_program`

Launch a program with native path arguments and a shared pipe for stdout and stderr. The child receives no stdin. Dropping the last invocation handle terminates and waits for an unfinished child.

### `process.start_self`

Start another copy of the current executable with merged output. Use a distinct argument to select the child’s entry path.

### `process.next_line`

Read one line of merged output, or `none()` at EOF. It removes line endings, replaces invalid UTF-8 and NUL characters, and marks lines truncated after 64 KiB.

### `process.finish`

Wait for an invocation and return its numeric exit code. A termination without a normal exit code reports 1. An OS wait failure is an error.

## Exchange a line with a worker

Run with no arguments. The child reads one request and echoes it with its line ending. The parent writes the reply directly because `process.pipe_read` retains that ending.

```rustv
use std io;
use std process;

fn main() -> result<unit> {
    if list_len(args()) > 0 {
        if let some(line) = io.read_line()? { io.write_line(line)?; }
        return ok(());
    }
    let child = process.pipe_self([path("echo")])?;
    process.pipe_write(child, "ping")?;
    if let some(reply) = process.pipe_read(child)? { io.write_text(reply)?; }
    if !process.pipe_wait(child)? { return err("Worker failed"); }
    return ok(());
}
```

### `process.pipe_self`

Start this executable with separate pipes to its stdin and stdout. The child inherits stderr. Copies share one handle and access is serialized.

### `process.pipe_write`

Send a line to the child, adding LF and flushing. A closed input pipe or write failure returns an error.

### `process.pipe_read`

Read a UTF-8 line from the child, keeping its line ending. EOF gives `none()`. Invalid text and read failures are errors. A blocked read holds the shared handle.

### `process.pipe_wait`

Close the child’s input and wait for exit, returning whether it succeeded. Read any expected output first to avoid blocking on a full pipe.

## Send a short job to the background

On Linux, run without arguments in a scratch directory. The program prints the new process ID. Look for `Job finished` in `job-private/run.log` after the child exits. The parent directory is reserved for this job.

```rustv
use std process;

fn main() -> result<unit> {
    if list_len(args()) > 0 {
        print("Job finished");
        return ok(());
    }
    let log = path("job-private/run.log");
    let pid = process.background_self([path("once")], log, 1048576)?;
    print(int_text(pid));
    return ok(());
}
```

### `process.background_self`

Launch this executable in a detached Linux session with both output streams appended to a private log. The call sets the log directory to `0o700` and the file to `0o600`. A log larger than a nonzero `rotate_bytes` moves to the same name ending in `.1` before launch. The returned PID confirms startup only.
