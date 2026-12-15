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

## Keep an error code and input position

Give callers a stable code they can test separately from the message. A missing field belongs to the input file, so use its line and column. Add context as the failure passes through the application. The outer layers can have their own codes.

```rustv
use std error;

fn main() -> result<unit> {
    let missing = error.with_code(error.new("Missing count"), "count");
    let field = error.at(missing, error.position("orders.csv", 12, 4));
    let problem = error.context(field, "Reading orders");
    let found = option_ok_or(error.find_code(problem, "count"), "missing code")?;
    let site = option_ok_or(error.location(found), "missing position")?;
    let code = option_ok_or(error.code(found), "no code")?;
    print(f"{code} at {site.line},{site.column}");
    print(error.render(problem));
    ok(())
}
```

```text
count at 12,4
Reading orders
  caused by [count] Missing count at orders.csv:12:4
```

### `error.with_code`

Return a copy with the supplied code on its outer layer. The original value and all causes retain their previous codes.

### `error.code`

Read the current layer’s optional code. An empty string is still a supplied code.

### `error.find_code`

Search from the outside in and return the first matching error, including its causes. Return `none()` if no layer has that code.

### `error.position`

Build a location from a source name and one-based line and column numbers. Use zero for an unknown column or zero for both numbers when only the source is known.

### `error.at`

Return an error with a location attached to its outer layer. Use `error.here()` for the current call site or `error.position` for an input location.

### `error.location`

Read the optional location on this layer. A location has `source`, `line` and `column` fields.

### `error.render`

Format each cause on a separate line. Both `render` and `report` include codes and locations when present.

## Follow an error through a program

Convert a text failure once, then use `?` to propagate a structured error. Each call to `trace` adds a message and a source location only when the operation fails. In this example the deepest layer still says why the value was rejected.

```rustv
use std error;

fn read() -> result<int> { err("Expected digits") }

fn load() -> result<int, error.Error> {
    let count = error.trace(error.capture(read()), "Reading count")?;
    ok(count)
}

fn main() -> result<unit> {
    let err(problem) = load() else { return err("Expected failure"); };
    let start = error.here();
    let site = option_ok_or(error.location(problem), "missing site")?;
    if site.source != start.source { return err("unexpected source"); }
    print(int_text(error.depth(problem)));
    for layer in error.chain(problem) { print(error.message(layer)); }
    print(error.report(error.root(problem)));
    ok(())
}
```

```text
2
Reading count
Expected digits
Expected digits
```

### `error.capture`

Convert `result<T>` into `result<T, error.Error>`. Keep a successful value intact and turn a text failure into a single error.

### `error.trace`

Wrap a structured failure with a message and the location of this call. Its arguments evaluate in order on either path. The compiler supplies the source coordinates. A successful call creates no error layer or owned location.

### `error.here`

Return an `error.Location` for this call in the RustV file, including the filename without its directories. Lines and columns start at one. Each Unicode scalar counts as one column.

### `error.depth`

Count all layers, including the current one. A new error has depth one.

### `error.chain`

Return a list from the outermost layer to the original cause. Each entry shares its existing causes.

### `error.root`

Follow the chain to the innermost failure. A single error returns itself.

## Cross a text error boundary

Use `explain` to wrap a text error in one step. Supply a callback to `with_context` when preparing the description takes work. At a text-only boundary, `into_text` converts the chain to a single report.

```rustv
use std error;

fn main() -> result<unit> {
    let value = error.explain(err::<int>("No rows"), "Import");
    let detailed = error.with_context(value, || "Orders");
    if let err(message) = error.into_text(detailed) { print(message); }
    let good = error.capture(ok::<int>(7));
    print(int_text(error.into_text(error.with_context(good, || "Skipped"))?));
    ok(())
}
```

```text
Orders: Import: No rows
7
```

### `error.explain`

Convert a text failure into a structured cause and wrap it with the supplied message.

### `error.with_context`

Call the description function exactly once on failure and wrap the structured cause. Success skips the callback.

### `error.into_text`

Convert a structured failure into the same text as `error.report`. Success keeps the payload. Inspect codes or locations before this conversion if you need them.
