# Native Windows examples

Run `make check-windows-examples` from a source checkout with the
[Win64 tools](../../docs/portable-sdk.md#build-a-native-windows-application).
Both examples use synthetic input and print only a summary.

| Example | What it checks |
| --- | --- |
| [Environment](environment.rv) | Match a domain name and GUID to the same CSV row, expand a path against an explicit base and require a bounded timeout. |
| [Contact labels](contact_labels.rv) | Link the directory and local Windows libraries together, read two vCards and measure the label text on a partially used A4 sheet. |

Neither program opens a directory session, launches a child process, or sends data to a printer.
