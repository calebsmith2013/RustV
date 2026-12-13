# Explain failures with error chains

Use `result<T,error.Error>` to pass a failure up through several layers while preserving the original message. Print a [log entry](log.md) once at the boundary.

## Show a short message and its cause

Wrap a low-level failure at the point where you know what the program was trying to do. The complete report here reads `Opening settings: Missing file`.

```rustv
use std error;

fn main() {
    let problem = error.new("Missing file");
    let failure = error.context(problem, "Opening settings");
    print(error.message(failure));
    if let some(inner) = error.cause(failure) {
        print(error.message(inner));
    }
    stderr(error.report(failure));
}
```

### `error.new`

Construct an error from a text message with no underlying cause. Keep enough detail for a caller to diagnose the original failure.

### `error.context`

Wrap an existing error with a new outer message. The first argument becomes the cause, so repeated wrapping preserves every layer.

### `error.message`

Return just the message on the current error. Use this for a short heading when displaying the causes separately.

### `error.cause`

Return the next inner error as an option. The original error created by `error.new` ends the chain with `none()`.

### `error.report`

Format the full chain as one string, from the outermost message to the original cause, separated by a colon and space. The caller decides where to print it.
