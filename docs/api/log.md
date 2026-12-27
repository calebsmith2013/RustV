# Write task diagnostics

Send progress and failure messages to standard error while reserving standard output for program results. Each line includes a level and a task identifier.

## Choose a level for a message

This example logs progress and a recoverable fallback. Change the count to zero to see the error branch. To change a program's exit status, return an error or an exit code from `main`.

```rustv
use std log;

fn main() {
    log.info("Reading settings");
    log.debug("Checking defaults");
    log.warn("Using the default output directory");
    let count = 4;
    if count == 0 { log.error("No rows to export"); }
    print(int_text(count));
}
```

### `log.info`

Write an `INFO` line for a normal milestone. The root task prints `main`. Each RustV child that logs gets a number for its lifetime, even if it resumes on another thread. Treat that number as a local diagnostic label. It can differ from the ID in a task snapshot.

### `log.debug`

Write a `DEBUG` line immediately. Guard this call with your own verbosity flag if users should be able to suppress diagnostic details.

### `log.warn`

Write a `WARN` line for a recoverable condition. The function returns `unit`, so execution continues after the warning.

### `log.error`

Write an `ERROR` line to stderr. Logging a failure leaves control flow and the program’s exit code to the caller.
