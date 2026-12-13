# Read XML elements and events

Collect element names from text or process a file one event at a time. Tag names retain their prefixes. The event interface does not expose attributes or perform namespace resolution.

## List the opening tags

In a small document, keep repeated element names in input order. This prints `shelf`, `book` and `book`.

```rustv
use std xml;

fn main() -> result<unit> {
    let data = "<shelf><book>Lake</book><book/></shelf>";
    for name in xml.elements(data)? { print(name); }
    return ok(());
}
```

### `xml.elements`

Collect start and empty element names, skipping closing tags and text. XML reader errors propagate.

## Walk a document on disk

Save `<note>Hello</note>` in `note.xml`. The loop prints each event kind alongside its value. Whitespace between tags can produce additional text events.

```rustv
use std xml;

fn main() -> result<unit> {
    let events = xml.open(path("note.xml"))?;
    while true {
        let some(event) = xml.next(events)? else { break; };
        print(text_join([event.kind, event.value], " "));
    }
    return ok(());
}
```

### `xml.open`

Open a buffered XML reader for a file. Copies of the stream advance through the same document. File errors are returned when opening.

### `xml.next`

Read the next event, returning `none()` at end of input. For `start`, `end` and `empty` the `value` is the tag name. For `text`, `cdata` or `reference` it holds the corresponding content. Invalid UTF-8 and reader failures return errors.
