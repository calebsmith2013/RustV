# Adapt output to the terminal

Detect dimensions and color support before styling console output. Keep a plain-text fallback for redirected streams. See [displaying bytes in a terminal](../cli.md#display-bytes-in-a-terminal).

## Print a status line with a fallback

Check the stream that will actually receive the message. A pipe can capture stdout while stderr remains attached to a terminal. Restore the default foreground immediately after the colored word.

```rustv
use std terminal;

fn main() -> result<unit> {
    let colors = terminal.stdout_colors();
    let mut start = "";
    if colors.truecolor {
        start = terminal.rgb(80, 180, 120)?;
    } else if colors.basic {
        start = option_unwrap_or(terminal.foreground("green"), "");
    }
    let end = if start == "" { "" } else { terminal.reset_foreground() };
    print(text_join([start, "ready", end], ""));
    if let some(area) = terminal.size() { print(int_text(area.columns)); }
    if terminal.stderr_colors().basic { stderr("Color diagnostics available"); }
    return ok(());
}
```

### `terminal.stdout_colors`

Inspect standard output and return the `basic`, `palette` (256 colors) and `truecolor` capability flags. These describe detected support. The caller chooses what to emit.

### `terminal.stderr_colors`

Inspect color support for standard error independently of stdout. Use this result when styling warnings and progress reports.

To request a color level even when a stream is redirected, set
`FORCE_COLOR` to `1` for basic colors, `2` for a palette or `3` for true
color. A positive level takes priority over `NO_COLOR`. A value of `0`
restores automatic detection. Use `NO_COLOR=1` to request plain output.

### `terminal.foreground`

Look up a color name and return its ANSI foreground escape sequence. Use
`black`, `red`, `green`, `yellow`, `blue`, `magenta`, `cyan` or `white`.
Prefix a name with `bright ` for a lighter shade. The name `purple` is
an alias for `magenta`. You can also pass a six-digit hexadecimal color
such as `#0080ff`. Unknown names and invalid colors produce `none()`.

### `terminal.reset_foreground`

Return the escape sequence that restores the terminal’s default foreground. Background and other text styles remain unchanged.

### `terminal.rgb`

Build an ANSI truecolor foreground sequence from three integers in the range 0 through 255. A channel beyond that range returns an error.

### `terminal.size`

Read the terminal dimensions in character cells as `columns` and `rows`.
The first usable size wins. RustV checks stdout, stderr and stdin in
that order and skips zero dimensions. If all three checks fail, the
result is `none()`.

## Read individual keys in the alternate screen

A full-screen command can read a byte without waiting for Enter. This example
shows a prompt, returns to the original screen after the first byte, and
prints a message when the terminal cannot run an interactive session.

```rustv
use std io;
use std terminal;

fn wait_for_key() -> result<unit> {
    io.write_text("Press a key to return.")?;
    let key = io.read_byte(io.stdin())?;
    if key == none() { return err("Input closed"); }
    ok(())
}

fn main() -> result<unit> {
    if !terminal.with_screen(|| wait_for_key())? {
        print("Interactive screen unavailable.");
    }
    ok(())
}
```

### `terminal.with_screen`

Run one callback with keyboard echo off and byte-at-a-time input. Return
`ok(true)` after it succeeds. The callback can use `io.read_byte` and
`io.write_text`. A key or a pasted string may produce multiple bytes.
Bracketed paste is enabled for terminals that support it.

Use `ok(false)` to choose a line or file interface. The callback is skipped
when input or output is redirected, `TERM=dumb`, or a screen is unavailable
on the target. Screen mode supports Linux, macOS and Windows consoles with
virtual terminal input and output. A nested session or private prompt, an
I/O failure or an error from the callback can return an error.

The SDK leaves the alternate screen and restores the original terminal
modes when the callback returns. It also attempts cleanup on cancellation.
Always return from the callback. Forcing the process to exit can bypass cleanup.
