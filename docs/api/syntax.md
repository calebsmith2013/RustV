# Inspect source code with syntax trees

Parse a source string once, then select nodes by grammar kind or child field. The grammar supplies these names, so a Rust `function_item` and a Python `function_definition` need different queries.

## Extract the names of functions

Find up to ten Rust functions and read the `name` field of each declaration. The program prints `greet`. Node line numbers start at one.

```rustv
use std syntax;

fn main() -> result<unit> {
    let tree = syntax.parse("rust", "fn greet() { hello(); }")?;
    for item in syntax.nodes(tree, ["function_item"], 10) {
        if let some(name) = syntax.field(item, "name") {
            print(syntax.text(name, 128));
        }
    }
    return ok(());
}
```

### `syntax.parse`

Build a tree for the named language and retain the source for later text queries. Use `c`, `cpp`, `go`, `java`, `javascript`, `python`, `rust`, `typescript` or `tsx`. Unknown languages return errors. Incomplete code can still produce a tree.

### `syntax.nodes`

Select named nodes in preorder up to `limit`. An empty list of kinds matches every named node. A zero limit returns an empty list.

### `syntax.field`

Return the direct child in a grammar field, or `none()` if that field is absent. The field name describes a role such as `name` or `body`.

### `syntax.text`

Read at most `max_bytes` of a node’s source text. Truncation backs up to a UTF-8 boundary, so a small limit can produce an empty string.

## Compare children with descendants

Read the immediate children of a declaration, then search the whole declaration for identifiers. The second loop reaches `hello` inside the function body.

```rustv
use std syntax;

fn main() -> result<unit> {
    let tree = syntax.parse("rust", "fn greet() { hello(); }")?;
    for item in syntax.nodes(tree, ["function_item"], 1) {
        for child in syntax.children(item) { print(child.kind); }
        for id in syntax.within(item, ["identifier"], 10) {
            print(syntax.text(id, 32));
        }
    }
    return ok(());
}
```

### `syntax.children`

List a node’s immediate named children in source order. Leaf nodes give an empty list.

### `syntax.within`

Search a subtree in preorder, including its root if it matches. Pass an empty kinds list to accept any named node. The limit applies to the entire search.
