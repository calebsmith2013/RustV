# Native Git provider

[The declarations](lib.rv) connect the Git adapter to libgit2.
[The preparation tool](../../tools/prepare_libgit2.py) checks the pinned
libgit2, libssh2 and zlib archives and stages sources under `build/`.
[The notices](NOTICE.txt) identify the upstream projects and changes.

Run `python3 tests/sdk/vendor_sources.py` to check the pins and
`python3 tests/sdk/git_layout.py` to compare the bindings with the
prepared headers.
