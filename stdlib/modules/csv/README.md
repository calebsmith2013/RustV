# CSV adapters

[Format and alignment](format.rv) adapt the same [CSV codec](../../../core/csv/README.md)
for files, in-memory data and browser code. Keep raw fields as shared
byte slices until the caller asks for text.

[Streaming I/O](stream.rv) connects a blocking reader or staged writer to
the parser. Copies of a handle share a cursor or encoder. Finishing
takes the encoder once, flushes its output and returns the writer for
publication. A failed batch closes every copy. The [typed binding](csv_typed.rv)
connects generated record fields to column positions and defaults.

Read [the CSV guide](../../../docs/api/csv.md) or run
`python3 tools/contracts.py stdlib.csv stdlib.csv_records stdlib.csv_cursor`
from the top of a built checkout. Keep the [adapter index](../README.md)
and the [portable build](../../../tools/build_portable_sdk.py) in sync.
