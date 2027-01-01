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

The [HTTP adapter](rustv_git_http.h) passes fields and body spans from
the [RustV response reader](../../core/git/git_http.rv) to the pinned
client. It retains one line and returns body bytes directly from the
current socket read. The original archive still contains llhttp. The
SDK omits that parser and its C wrapper from the build. On Unix, run
`python3 tests/library/git_http.py` after building the full SDK to test
the bundled engine directly against a local Git server.

Run `python3 tests/sdk/vendor_sources.py` to check the pins and
`python3 tests/sdk/git_layout.py` to compare the bindings with the
prepared headers.
