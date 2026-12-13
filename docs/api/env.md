# Read the process environment

Inspect configuration inherited from the process that started your program. Preserve non-UTF-8 paths until display time with the [filesystem API](fs.md).

## Locate a cache directory

Prefer the user's configured directory and fall back to a local path. The diagnostic prints the operating system and process ID without requiring any particular environment variables.

```rustv
use std env;
use std fs;

fn main() {
    let root = option_unwrap_or(env.path("XDG_CACHE_HOME"), path(".cache"));
    let label = option_unwrap_or(env.get("APP_NAME"), "report");
    print(text_join([label, env.os(), int_text(env.process_id())], " "));
    print(fs.display(root));
    print(fs.display(env.temp_dir()));
}
```

### `env.path`

Read an environment variable as an optional native path, preserving non-Unicode bytes. A missing variable yields `none()` and an empty value stays present.

### `env.get`

Read the named environment variable as text. Missing values and values that cannot be represented as UTF-8 both yield `none()`.

### `env.os`

Return the target operating system name, such as `linux`, `windows` or `macos`. This is a platform identifier and contains no distribution or version information.

### `env.temp_dir`

Return the operating system's temporary directory as a native path. Other processes may share this directory. Create a unique file or directory before writing data.

### `env.process_id`

Return the current process ID as an unsigned integer. Use it to distinguish running instances in diagnostics. An OS can reuse IDs after a process exits.
