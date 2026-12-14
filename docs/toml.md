# Query and edit TOML

Use `use std toml;` for configuration files and Cargo manifests. Pick a representation to suit your work.

| Goal | Calls |
| --- | --- |
| Read named fields into a record | Import `use std json;` alongside `use std toml;`, declare a `json struct` and give `toml.decode(raw)?` a result type. See the [typed settings example](api/toml.md). |
| Create a new file from a record | `toml.encode(settings)?` or `toml.encode_pretty(settings)?` returns text. |
| Read data through the JSON API | `toml.parse(raw)?` returns a `json.Value`. |
| Preserve comments, key order and layout | `toml.document(raw)?` returns a `toml.Document`. Use the query and editing operations below. |

## Change a setting

Run the [configuration example](../examples/toml_query.rv).

```sh
build/rustv1 build examples/toml_query.rv -o build/toml-query
build/toml-query
```

The first line gives the original application name. The rest of the output shows the edited document. The line comment stays with its setting.

```text
demo
# settings
[app]
name = "Lantern" # shown in the window
```

The example edits a snapshot. Changes do not reach disk until the caller explicitly writes the result. A failed edit leaves the original document available.

## Build a query

`toml.query(path)?` parses a reusable `toml.Query`. A query starts at the document root. Use a bare key, a quoted TOML key, or `.` for the whole document. Add named fields with dots and index arrays with zero-based brackets. A path may contain up to 128 steps.

| Input path | Meaning |
| --- | --- |
| `package.name` | The `name` key inside `package` |
| `dependencies."a.b"` | A literal key containing a dot |
| `'project name'` | A key containing a space |
| `bin[0].path` | The first binary's source path |
| `matrix[1][3]` | Column four of row two |
| `.` | The complete document |

Use `toml.key(query, name)?` and `toml.index(query, i)?` to append steps without interpolating input into a query string. A dot or bracket in the key stays part of its name. Each call returns a new query.

```rustv
let packages = toml.query("workspace.dependencies")?;
let target = toml.key(packages, "plugin.name")?;
let source = toml.key(target, "path")?;
```

## Inspect a document

- `toml.get_text(doc, query)` returns `some(text)` for a string and `none()` for a missing path or a different type.
- `toml.get_json(doc, query)?` returns optional JSON text. It preserves table order, encodes dates and times as strings, and represents non-finite floats as JSON null. Use `json.parse` to inspect it.
- `toml.fragment(doc, query)` returns an optional TOML document with the selected value and its ancestors. An indexed array keeps only the selected element, now at index zero. This also works for arrays of tables and inline tables.
- `toml.render(doc)` serializes the whole document as TOML.

The query parser reports invalid syntax separately from a missing key. Use `let some(value) = toml.get_text(doc, query) else { return err("expected a name"); };` to require a string.

## Edit a document

`toml.set_text(doc, query, text)?` stores a string, including a string such as `"123"` that could resemble a number. `toml.set_json(doc, query, value)?` stores a scalar, array or inline table from a `json.Value`. For example, `json.parse("12")?` supplies an integer. TOML integers are signed 64-bit values. Edits reject JSON null and out-of-range integers.

A path through a missing field creates a table. A path through an existing scalar replaces that scalar with a table. Inline collections stay inline. Numeric indices must exist. A scalar cannot replace an individual element of an array of tables. Both edit functions retain spacing and comments attached to a replaced scalar. Changing the structure of a table may change formatting. Use `toml.remove(doc, query)?` to remove a field or array entry. Removing a missing path leaves the document unchanged. All three operations reject the root path.

For named table operations, `toml.is_table_at(raw, keys)?` recognizes regular tables. `toml.edit_table(raw, parent, key, keys, values, replace)?` replaces a child table or patches selected fields. In patch mode a null value removes its field. `toml.restore_entry(raw, snapshot, parent, key)?` restores one child from a snapshot, preserving unrelated edits. These three functions work with source text.

## Save an edited file

For a regular file, use the [staged writer](cli.md#publish-a-completed-file) for a same-directory replacement.

```rustv
let output = io.stage(filename)?;
io.write(output, encoding.bytes(toml.render(edited)))?;
io.commit(output)?;
```

Use `io.discard(output)?` to abandon the stage explicitly. Staging the file does not coordinate concurrent editors. Check your source snapshot or hold an application lock if multiple processes can change the configuration.
