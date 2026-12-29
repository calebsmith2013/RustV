# Convert identifier case

Import `use std case;` to rename identifiers between naming conventions and to make URL slugs. Word boundaries match Rust's [heck](https://docs.rs/heck) crate, so names generated here agree with Rust code that uses it. The [module is written in RustV](../../core/case/case.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly.

## Rename an identifier

Every conversion first splits the input into words. Any character that is not a letter or digit separates words. A lowercase letter followed by a capital ends a word, and in a run of capitals the last one starts the next word when a lowercase letter follows, so an acronym stays together. Digits continue the current word. Conversions then change the case of each word and join the words. Case changes use full Unicode mappings, so `ß` becomes `SS` in capitals and a final Greek sigma becomes `ς`.

```rustv
use std case;

fn main() {
    let name = "XMLHttpRequest v2Beta";
    print(text_join(case.words(name), " | "));
    print(case.snake(name));
    print(case.kebab(name));
    print(case.dot(name));
    print(case.constant(name));
    print(case.camel(name));
    print(case.pascal(name));
    print(case.title(name));
    print(case.train(name));
    print(case.sentence(name));
}
```

```text
XML | Http | Request | v2 | Beta
xml_http_request_v2_beta
xml-http-request-v2-beta
xml.http.request.v2.beta
XML_HTTP_REQUEST_V2_BETA
xmlHttpRequestV2Beta
XmlHttpRequestV2Beta
Xml Http Request V2 Beta
Xml-Http-Request-V2-Beta
Xml http request v2 beta
```

### `case.words`

`words(text value) -> list<text>` returns the words in their original case. Separators are dropped.

### `case.snake`

`snake(text value) -> text` lowercases the words and joins them with `_`, as in `user_id`.

### `case.kebab`

`kebab(text value) -> text` lowercases the words and joins them with `-`, as in `user-id`.

### `case.dot`

`dot(text value) -> text` lowercases the words and joins them with `.`, as in `user.id`.

### `case.constant`

`constant(text value) -> text` uppercases the words and joins them with `_`, as in `USER_ID`.

### `case.camel`

`camel(text value) -> text` lowercases the first word and capitalizes the rest without separators, as in `userId`. Single-letter words can merge into an acronym, so converting again may differ: `camel("B xY")` gives `bXY`, whose words are `b` and `XY`.

### `case.pascal`

`pascal(text value) -> text` capitalizes every word without separators, as in `UserId`. Capitalizing uppercases the first character and lowercases the rest.

### `case.title`

`title(text value) -> text` capitalizes every word and joins them with spaces, as in `User Id`.

### `case.train`

`train(text value) -> text` capitalizes every word and joins them with `-`, as in `User-Id`.

### `case.sentence`

`sentence(text value) -> text` capitalizes the first word, lowercases the rest and joins them with spaces, as in `User id`.

## Make a URL slug

`slug` lowercases text for a URL path or file name. Accented Latin letters from U+00C0 to U+017F lose their accents, and letters such as `ß`, `æ`, `œ`, `þ` and `ł` are spelled out in ASCII. Letters and digits from other scripts are kept in lowercase. Apostrophes are removed, and any other run of characters becomes a single hyphen. The result never starts or ends with a hyphen.

```rustv
use std case;

fn main() {
    for title in ["Crème Brûlée & Café", "Don’t Stop Me Now!", "Łódź, Kraków", "Привет, мир", "Release v1.2.3"] {
        print(case.slug(title));
    }
}
```

```text
creme-brulee-cafe
dont-stop-me-now
lodz-krakow
привет-мир
release-v1-2-3
```

### `case.slug`

`slug(text value) -> text` returns an empty text when the input has no letters or digits.
