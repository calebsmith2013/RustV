# Read and edit TOML configuration

Use typed records for settings, or a `toml.Document` to preserve the original layout during edits. The [configuration guide](../toml.md) shows how to save a finished edit to disk.

## Load typed settings

Import both `toml` and `json` to use typed records. Declare the expected fields with `json struct` and specify the destination type on the binding. Each encoder creates fresh TOML text from that record. Choose a document for preserving source comments.

```rustv
use std toml;
use std json;

json struct Settings(text name, int jobs);

fn main() -> result<unit> {
    let settings: Settings = toml.decode("name = 'demo'\njobs = 3\n")?;
    print(settings.name);
    print(toml.encode(settings)?);
    print(toml.encode_pretty(settings)?);
    return ok(());
}
```

### `toml.decode`

Deserialize TOML source into the requested type. A record annotation selects the schema. Invalid TOML and incompatible fields return errors.

### `toml.encode`

Serialize a compatible record or table as TOML text. A value that TOML cannot represent, such as an unsupported top-level shape, returns an error.

### `toml.encode_pretty`

Serialize a value using the TOML encoder’s expanded formatting for readability. This can change an array's layout and does not retain input comments.

## Read a nested value

Build a query from a table name, a literal key and a zero-based array position. Using `toml.key` preserves the dot in the actual key name. Extract a string, a JSON representation or the surrounding TOML fragment.

```rustv playground
use std toml;
use std json;

fn main() -> result<unit> {
    let raw = "[server]\n'host.names' = ['local', 'backup']\n";
    let doc = toml.document(raw)?;
    let hosts = toml.key(toml.query("server")?, "host.names")?;
    let first = toml.index(hosts, 0)?;
    print(option_unwrap_or(toml.get_text(doc, first), "missing"));
    if let some(data) = toml.get_json(doc, hosts)? { print(data); }
    if let some(part) = toml.fragment(doc, first) { print(part); }
    print(json.encode(toml.parse(raw)?));
    return ok(());
}
```

```text
local
["local","backup"]
[server]
'host.names' = ['local']

{"server":{"host.names":["local","backup"]}}
```

### `toml.parse`

Decode TOML into a dynamic `json.Value`. Use the [JSON guide](json.md) to inspect it. Invalid source returns an error and source formatting is discarded.

### `toml.document`

Parse an editable snapshot that retains key order, comments and whitespace. Syntax errors are returned before any edits occur.

### `toml.query`

Parse a reusable path with dotted keys and bracketed indices. A single dot selects the root. Invalid syntax and paths longer than 128 steps return errors.

### `toml.key`

Return a new query with a literal table key appended. Dots, spaces and brackets in the key are taken literally. A step beyond the query limit returns an error.

### `toml.index`

Append a zero-based array index to a query. The selected item is checked when applying the query. An oversized query returns an error.

### `toml.get_text`

Return a string at the selected path as optional text. A missing path or a value of another type gives `none()`.

### `toml.get_json`

Return optional JSON text for the selection. A missing path yields `none()` after `?`. Dates and times become strings, nonfinite floats become JSON null and conversion errors propagate.

### `toml.fragment`

Return a TOML snippet containing the selection and its ancestors. Selecting one array index retains only that element at index zero. An absent path yields `none()`.

## Edit a snapshot

Keep the original document while producing an updated copy. The name remains a string, the count is numeric, and the obsolete setting disappears. Render the result to obtain the file contents.

```rustv playground
use std toml;
use std json;

fn main() -> result<unit> {
    let doc = toml.document("name = 'old' # label\nlegacy = true\n")?;
    let renamed = toml.set_text(doc, toml.query("name")?, "new")?;
    let scaled = toml.set_json(renamed, toml.query("jobs")?, json.parse("4")?)?;
    let result = toml.remove(scaled, toml.query("legacy")?)?;
    print(toml.render(result));
    return ok(());
}
```

```text
name = "new" # label
jobs = 4

```

### `toml.set_text`

Store a string at a non-root path and return the edited document. Numeric-looking text stays a string. Missing tables can be created, while indexed elements must already exist.

### `toml.set_json`

Convert a JSON scalar, array or object to a TOML value at a non-root path. Invalid indices, null and integers outside the signed 64-bit range produce errors.

### `toml.remove`

Remove a key or an indexed element and return a new document. A missing path leaves the document unchanged. Removing the root returns an error.

### `toml.render`

Serialize the whole document back to TOML text, retaining the layout of untouched content. Call a writer separately to publish changes.

## Patch a named table and undo one edit

Use the text-level table operations to update only selected settings. Here the second edit restores the old value of `jobs` while keeping the newly added `verbose` key.

```rustv
use std toml;
use std json;

fn main() -> result<unit> {
    let raw = "[build]\njobs = 2\n";
    if toml.is_table_at(raw, ["build"])? {
        let values = [json.parse("4")?, json.parse("true")?];
        let changed = toml.edit_table(raw, list<text>(), "build",
            ["jobs", "verbose"], values, false)?;
        print(toml.restore_entry(changed, raw, "build", "jobs")?);
    }
    return ok(());
}
```

### `toml.is_table_at`

Check whether a list of literal keys identifies a regular table. Inline tables and missing keys return false. Invalid source returns an error.

### `toml.edit_table`

Patch a named child table using parallel lists of keys and JSON values. Set `replace` to start with an empty table. Null deletes a field. Mismatched lengths and incompatible parents return errors.

### `toml.restore_entry`

Restore a single child of a top-level table from a snapshot, retaining unrelated edits. An originally absent key is removed. Invalid TOML or an incompatible destination table can return an error.
