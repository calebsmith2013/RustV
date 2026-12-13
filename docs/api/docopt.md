# Parse command lines from a usage string

Use a usage pattern as the specification for a text argument list. The names you write in that pattern are also the keys for looking up matches. See [the command builder](cli.md) for native path arguments and typed specifications.

## Read flags and repeated operands

The usage pattern accepts a repeated verbosity flag, an optional limit and any number of file names. Passing `-vv` prints a count of two, the default limit of five and both file names.

```rustv playground
use std docopt;

fn main() -> result<unit> {
    let spec = "Usage: rows [-v...] [--limit=N] [FILE...]\n\nOptions:\n  -v           Verbose.\n  --limit=N    Row count. [default: 5]\n";
    let ok(m) = docopt.parse(spec, ["-vv", "a.csv", "b.csv"], false, none())
        else { return err("Invalid arguments"); };
    if docopt.flag(m, "-v") { print(int_text(docopt.count(m, "-v"))); }
    if let some(limit) = docopt.number(m, "--limit")? { print(int_text(limit)); }
    for name in docopt.values(m, "FILE") { print(name); }
    return ok(());
}
```

```text
2
5
a.csv
b.csv
```

### `docopt.parse`

Interpret a usage string against text arguments excluding the executable name. Set `options_first` to stop option parsing at the first positional argument. Pass a version string for version requests. The diagnostic branch carries help, version or error output and a status without exiting.

### `docopt.flag`

Test whether a flag, command or matched value is active. A positive repetition count is true.

### `docopt.count`

Read the number of occurrences of a repeated switch or command. An absent key gives zero.

### `docopt.number`

Parse a single matched value or default as an unsigned integer. Absence gives `none()`. A present value that cannot be parsed gives an error.

### `docopt.values`

Collect the text values of a repeated argument in order. Use the same key spelling as in the usage pattern.

## Look up an optional name

Read an optional argument by its angle-bracketed key. Remove `"Ada"` from the input list and use `list<text>()` to test the fallback greeting.

```rustv playground
use std docopt;

fn main() -> result<unit> {
    let usage = "Usage: hello [<name>]\n";
    let ok(m) = docopt.parse(usage, ["Ada"], false, none())
        else { return err("Invalid name"); };
    print(option_unwrap_or(docopt.value(m, "<name>"), "world"));
    return ok(());
}
```

```text
Ada
```

### `docopt.value`

Return one plain argument as optional text, including any declared default. A missing key or a value represented by a flag, count or repeated list yields `none()`.
