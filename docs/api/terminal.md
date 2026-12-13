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

### `terminal.foreground`

Look up a color name and return its ANSI foreground escape sequence. Unknown names produce `none()`.

### `terminal.reset_foreground`

Return the escape sequence that restores the terminal’s default foreground. Background and other text styles remain unchanged.

### `terminal.rgb`

Build an ANSI truecolor foreground sequence from three integers in the range 0 through 255. A channel beyond that range returns an error.

### `terminal.size`

Read the terminal dimensions in character cells as `columns` and `rows`. Return `none()` when the size cannot be detected.
