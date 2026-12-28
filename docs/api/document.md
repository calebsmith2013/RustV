# Extract text from documents

The full Linux SDK bundles document converters. Start with the installed capabilities and use `sdk_path()` to select the SDK root. The [toolchain guide](../toolchain.md) covers SDK variants. Supply the filename extension without a leading dot.

A [standalone command](../toolchain.md#build-a-standalone-command-sdk) can inspect a converter installation and call these APIs. Set `RUSTV_SDK` to the matching full Linux SDK root when starting the command. With no engines installed, `document.profile` returns `"none"` and extraction returns an error.

## Identify installed converters

Print the available converter groups and a compact profile identifier. Store the profile with cached results if you need to notice a change to the installed converters.

```rustv
use std document;

fn main() -> result<unit> {
    let sdk = sdk_path();
    print(document.capabilities(sdk));
    print(document.profile(sdk)?);
    return ok(());
}
```

### `document.capabilities`

Describe availability of PDF, office and ebook conversion in a human-readable string. An installation without the required runtime tools reports unavailability through the text.

### `document.profile`

Return a profile string based on available converter groups and the SDK engine inventory. With no converters the value is `"none"`. A missing or unreadable inventory when tools are present gives an error.

## Read a report with a deadline

Put a PDF in `report.pdf` and an RTF document in `notes.rtf`. The example converts the PDF with the default deadline and gives the notes 15 seconds. Check `document.capabilities` first on an unfamiliar installation.

```rustv
use std document;
use std fs;
use std text;

fn main() -> result<unit> {
    let sdk = sdk_path();
    let pdf = fs.read_regular_bounded(path("report.pdf"), 67108864)?;
    let rtf = fs.read_regular_bounded(path("notes.rtf"), 67108864)?;
    let report = document.extract(sdk, "pdf", pdf)?;
    let notes = document.extract_for(sdk, "rtf", rtf, 15000)?;
    print(int_text(text.char_count(report)));
    print(int_text(text.char_count(notes)));
    return ok(());
}
```

### `document.extract`

Convert a supported document to UTF-8 text with a 120-second deadline. Supported extensions include `pdf`, `doc`, `docx`, `odt`, `rtf`, `epub`, `mobi`, `azw`, `azw3`, `fb2` and `chm`. The content must match the extension. Input is limited to 64 MiB and output to 32 MiB.

### `document.extract_for`

Extract document text with a caller-supplied timeout in milliseconds, capped at 120,000. A timeout, unavailable converter, invalid document, excessive input or output, or invalid UTF-8 gives an error.
