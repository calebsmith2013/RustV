# Native Git provider

[The declarations](lib.rv) connect the Git adapter to libgit2.
[The preparation tool](../../tools/prepare_libgit2.py) checks the pinned
libgit2 and libssh2 archives and stages sources under `build/`.
[The private header](zlib.h) adapts their streaming calls to the
[RustV reader](../../core/compression/zlib_read.rv) and
[writer](../../core/compression/zlib_write.rv). The header handles
the two libraries' allocation callbacks and pointer advances. The
[bindings](stream.rv) borrow the slices for each call. This interface
is internal to the pinned sources. Run `make check-codecs` to exchange
complete streams and partial packets with an independent decoder.
[The notices](NOTICE.txt) identify the upstream projects and changes.

[Compression windows](../../core/git/git_zstream.rv) feed the same zlib
reader and writer from mapped packs and growable object buffers.
A pack can have more objects after the current stream. A standalone
object must finish at the end of its input. The [private header
patch](../../tools/patches/libgit2-rustv-zstream.patch) keeps a workspace
and the unconsumed byte count. The client no longer builds zstream.c.

The [HTTP adapter](rustv_git_http.h) passes fields and body spans from
the [RustV response reader](../../core/git/git_http.rv) to the pinned
client. It retains one line and returns body bytes directly from the
current socket read. The original archive still contains llhttp. The
SDK omits that parser and its C wrapper from the build. On Unix, run
`python3 tests/library/git_http.py` after building the full SDK to test
the bundled engine directly against a local Git server.

The pinned Git client uses the same [RustV wildcard matcher](../../core/git/git_wildmatch.rv)
as the repository reader. Pathspecs can match across slashes. Directory
rules keep a single star within a component and use a double star to
match complete directories. Both accept non-UTF-8 names.

The [version 4 index codec](../../core/git/git_varint.rv) reads and writes
the number of bytes to remove from the previous filename. The [index
patch](../../tools/patches/libgit2-rustv-index.patch) passes the available
byte count so the decoder can check the prefix and the suffix terminator
without reading into the checksum.

[Git text](../../core/git/git_text.rv) uses the shared UTF-8 reader for
path comparisons and additionally rejects Unicode noncharacters. File
name lengths and diff header boundaries follow the client's byte grouping
rules, which also count structurally complete but invalid sequences.

[Fetch records](../../core/git/git_fetchhead.rv) retain raw reference
names, branch and tag labels, and the merge flag in `FETCH_HEAD`.
The [adapter](fetchhead.rv) removes URL user information and appends
records under a single Git file lock. The target headers supply the
size of the opaque lock buffer.

[Reference resolution](../../core/git/git_refdb.rv) limits symbolic
chains, keeps the last symbolic name of an unborn branch and decides
when to log an update. The [adapter](refdb.rv) checks backend callbacks
and holds one database reference for each live log, reference and cursor.

[Reference logs](../../core/git/git_reflog.rv) expose the newest entry
first. The [adapter](reflog.rv) copies each message and signature, selects
the repository's reference backend and releases each entry once.
Removing a record can also reconnect its neighbors.

[Byte utilities](../../core/git/git_utility.rv) parse bounded integers,
compare byte strings, split fields and search binary buffers. The
[adapter](utility.rv) returns cursors in caller-owned storage. It reuses
the vector search and stable sort for callbacks with a payload.

[Revision history](../../core/git/git_divergence.rv) follows parents in
generation or timestamp order. The [adapter](divergence.rv) borrows node
identities and parent lists from a single walk. RustV tracks each side
independently, so a shared ancestor ends both counts.

[Read-only configuration](../../core/git/git_backend.rv) accepts a
configuration document or individual key and value pairs. Snapshots
read the source iterator once, preserving included rows and duplicates.
The [backend](backend.rv) publishes the list only after a successful read.

[Configuration lists](../../core/git/git_values.rv) retain every value
in file order. Reads select the last value. A write requires a single
entry from the file being edited. The [list adapter](values.rv) keeps
keys and source paths alive while any entry or iterator refers to them.

[Repository settings](../../core/git/git_options.rv) resolve the fifteen
cached keys, including platform line endings and abbreviation lengths.
The [adapter](options.rv) keeps the configured allocator for proxy URLs
and uses the [private accessor](../../tools/patches/libgit2-rustv-options.patch)
for the target's atomic cache slots.

[Index lookup](../../core/git/git_index_map.rv) folds raw path bytes
for the hash and compares the stage before consulting the case mode.
The [entry table](index_map.rv) borrows the index's entries. Its arrays
go back to the configured allocator when the index is released.

[Runtime ownership](../../core/git/git_runtime.rv) starts the engine
on the first acquisition and drains callbacks in reverse order on the
last shutdown. The [callback table](lifetime.rv) has a separate lock
so initializers can install cleanup functions.

[Allocation sizes](../../core/git/git_allocation.rv) are checked before
the [client callbacks](allocation.rv) run. Counted ranges keep embedded
zero bytes. Bounded string copies stop at the first NUL. Startup preserves
callbacks installed by the application.

[Allocation pools](../../core/git/git_pool.rv) round byte requests and
record strides to pointer alignment. The [page owner](pool.rv) uses the
client allocator. Earlier pointers stay valid as the pool grows. Clearing
a pool releases all its pages and keeps its item size.

[Mailmaps](../../core/git/git_mailmap.rv) match identities by address
and optional name. Later sources replace a matching key. The
[client adapter](mailmap.rv) reads the working file, a configured blob
and an extra file in that order. A bare repository uses the blob at
HEAD by default.

[Refspec parsing](../../core/git/git_refspec.rv) shares the byte rules
for remote configuration and network transfers. A push can copy its
source name or select a revision. Fetch exclusions have no destination.
The [client adapter](refspec.rv) owns the strings in each rule and
resolves short names against the advertised reference list.

[Configuration callbacks](../../core/git/git_config_events.rv) retain the
physical byte ranges needed to edit a file, including continued lines.
The [standalone settings reader](../../core/git/git_config.rv) uses the
same [lexical rules](../../core/git/git_settings.rv) for quotes, keys,
comments and escapes. A bare key and an empty value remain distinct.

[Commit and tag signatures](../../core/git/git_signatures.rv) preserve
the original name and email bytes and the sign of a zero time offset.
Author and committer overrides share a clock reading and fall back to
repository settings. The [adapter](signatures.rv) owns their allocations
and hands both identities to the caller only after both succeed.

[Git dates](../../core/git/git_date_parse.rv) accept object headers,
numeric and named dates, and relative calendar expressions. The reflog
reader shares [duration and zone names](../../core/git/git_date_words.rv).
The [clock adapter](calendar.rv) consults the local timezone and the CRT
for daylight transitions. Mail dates use English names in every locale.

[Commit trailers](../../core/git/git_trailers.rv) preserve byte offsets
and order across repeated keys and continuations. The [adapter](buffers.rv)
allocates the selected paragraph and a single array of key and value pointers.

[String storage](../../core/git/git_strings.rv), [binary patch codecs](../../core/git/git_codecs.rv)
and [path escapes](../../core/git/git_escape.rv) operate on counted bytes.
The [adapter](strings.rv) keeps the client allocator and distinguishes
borrowed bytes from failed allocations. The [C shim](../../tools/patches/libgit2-rustv-args.patch)
reads variadic arguments and invokes the platform formatter.

[Public buffers and string lists](../../core/git/git_buffers.rv) share
the identity filter's binary detection. The [adapter](buffers.rv) returns
storage through the same allocator that supplied it. A failed string
copy releases each completed entry before returning the error.

[Object names](../../core/git/git_oid.rv) have twenty bytes in the
bundled client. A parsed prefix clears its remaining digits. The
shortener packs full names into a bounded trie and owns the stored bytes.
Its [adapter](oid.rv) also supplies the client's thread-local formatter,
empty blob and tree names and object arrays.

[Newline conversion](../../core/git/git_filters.rv) respects text
attributes, automatic binary detection and existing index content.
The buffered filter and direct checkout count the extra bytes before
writing CRLF. Clean removes only the CR in a CRLF pair.

[Identity expansion](../../core/git/git_filters.rv) scans the
first $Id$ marker and checks the entire file for binary data. A working
tree read may split the marker or byte order mark at any byte. The
[filter adapter](filters.rv) registers the same rules with the bundled
client and returns its output through the client's allocation.

[Line parsing and message cleanup](../../core/git/git_lines.rv)
share the same whitespace rules. Patch and mail cursors read counted
bytes, including embedded NULs. The [adapter](lines.rv) measures each
C string once when cleaning a commit message and returns the result in
the client's buffer.

[Vector operations](../../core/git/git_vector.rv) choose insertion
slots, check range edits and compact repeated entries. The [native
adapter](vector.rv) keeps the array in the client's allocator because
the client's inline operations and priority queues share that storage.

[Rename similarity](../../core/git/git_runs.rv) uses the same run
sampler as staged changes. Worktree files are read in 4 KiB windows.
The sampler retains at most 127 values at each end of the distribution.

The [pack decoder](../../core/git/git_delta.rv) validates both lengths
and the ranges of literal and copy commands before reading the base.
The [delta writer](../../core/git/git_delta_write.rv) reuses the same
16-byte window index across targets. Only the packer holds a reference
to the base. Returned buffers use the client's allocator.

The [priority queue](../../core/git/git_queue.rv) orders commit walks and
keeps the highest ranked entries of a bounded queue. Git supplies its
comparison function and owns the backing vector. The adapter borrows
the vector again after every allocation.

The [stable sort](../../core/git/git_sort.rv) compares entries in their
original slots. It sorts indices in RustV and applies the permutation
through pointer swaps. Equal entries keep their original order. The
driver omits libgit2's C implementation of Timsort.

The [regex adapter](rustv_git_regex.h) gives the bundled client a
compiled RustV [byte pattern](../../core/regex/regex_api.rv). The full
SDK shares a single copy with the standard library. The driver passes
raw bytes for paths and messages, including invalid UTF-8. Dispose each
pattern after use. [Lookarounds and capture references](../../core/regex/regex_git.rv)
use bounded stacks. A search returns `GIT_EINVALIDSPEC` on exhaustion and
`GIT_ENOTFOUND` for a miss. The HTTP test calls this interface directly
to check match offsets, spare slots, failed patterns and repeated disposal.

Run `python3 tests/sdk/vendor_sources.py` to check the pins and
`python3 tests/sdk/git_layout.py` to compare the bindings with the
prepared headers.
