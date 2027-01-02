# RustV credits

Thank you to the RustV contributors and the developers of the libraries,
tools and data used to build and check RustV. The commit history records
individual changes. This guide distinguishes code and data we distribute
from projects used to check compatibility.

## Compatibility work

A project listed here can be a reference for one build and a dependency
of another. Check the lockfile and notices for the build you distribute.

| RustV work | Upstream projects |
| --- | --- |
| Unicode identifiers | [Unicode Character Database](https://www.unicode.org/ucd/), [unicode-ident](https://github.com/dtolnay/unicode-ident) |
| JSON records and native visitors | [Serde](https://serde.rs/), [Serde data model](https://serde.rs/data-model.html), [Serde derive attributes](https://serde.rs/attributes.html), [serde_json](https://github.com/serde-rs/json) |
| Decimal text and delimiter search | [itoa](https://github.com/dtolnay/itoa), [zmij](https://github.com/dtolnay/zmij), [memchr](https://github.com/BurntSushi/memchr) |
| Asynchronous I/O and buffered parsing | [bytes](https://github.com/tokio-rs/bytes), [Tokio](https://tokio.rs/), [tokio-macros](https://github.com/tokio-rs/tokio/tree/master/tokio-macros), [combine](https://github.com/Marwes/combine), [pin-project-lite](https://github.com/taiki-e/pin-project-lite), [futures-util](https://github.com/rust-lang/futures-rs) |
| Initialization, temporary files and paths | [once_cell](https://github.com/matklad/once_cell), [tempfile](https://github.com/Stebalien/tempfile) |
| TLS and certificate interfaces | [aws-lc-rs](https://github.com/aws/aws-lc-rs), [rustls-webpki](https://github.com/rustls/webpki), [rustls](https://github.com/rustls/rustls), [rustls-pki-types](https://github.com/rustls/pki-types), [rustls-platform-verifier](https://github.com/rustls/rustls-platform-verifier), [untrusted](https://github.com/briansmith/untrusted) |
| Secret handling and comparison interfaces | [zeroize](https://crates.io/crates/zeroize), [subtle](https://github.com/dalek-cryptography/subtle), [constant_time_eq](https://crates.io/crates/constant_time_eq) |
| Database and repository interfaces | [rusqlite](https://github.com/rusqlite/rusqlite), [git2-rs](https://github.com/rust-lang/git2-rs) |
| Optional service clients | [bcrypt](https://crates.io/crates/bcrypt), [jsonwebtoken](https://crates.io/crates/jsonwebtoken), [lettre](https://crates.io/crates/lettre), [ldap3](https://crates.io/crates/ldap3), [saml-rs](https://crates.io/crates/saml-rs) |

## Code, data and tools

- RustV uses the Rust compiler, its libraries and LLVM. Some cross-target
  kits use Zig. Their distributions include separate license files.
- The shared runtime uses RustV code tested against the Tokio APIs.
  The [session implementation](stdlib/tls_sessions/README.md) uses
  [Rustls 0.23.49](https://docs.rs/rustls/0.23.49/rustls/) and OpenSSL for
  interoperability testing. The native engine
  sources and notices identify [AWS-LC](https://github.com/aws/aws-lc),
  [SQLite](https://sqlite.org/), [libgit2](https://libgit2.org/) and
  [libssh2](https://libssh2.org/). The RustV stream codec uses
  [zlib](https://zlib.net/) through Python for interoperability tests.
  The Git HTTP reader follows [RFC 9112](https://www.rfc-editor.org/rfc/rfc9112.html)
  and implements the response callbacks used by libgit2. Its archive
  retains [llhttp](https://github.com/nodejs/llhttp) and its notices.
  The Git byte matcher uses the RustV regex engine. We checked its
  behavior against [PCRE2](https://www.pcre.org/current/doc/html/pcre2pattern.html)
  and the built-in driver patterns in the pinned libgit2 sources.
  The unmodified archive retains the PCRE2 sources and notices.
  The bundled client also uses RustV for wildcard matching. We checked
  our matcher against libgit2's version of Git wildmatch by Rich Salz
  and Wayne Davison. The archive retains the original notices.
  The RustV path reader was checked against the archive's UTF-8 routines,
  which credit the Public Software Group.
  We also compared the RustV version 4 index integers with libgit2's
  varint encoder and decoder. We checked stable ordering against
  libgit2's Timsort implementation by Christopher Swenson and Vicent Marti. We
  compared queue ordering with the libgit2 contributors' priority queue.
  We also checked pack windows and object buffers against their zstream
  adapter. We checked pack delta creation and application against
  libgit2's delta implementation, which credits JGit and the original
  Git patch code by Nicolas Pitre. Rename scoring follows the run and
  whitespace rules of libgit2's similarity signatures. We compared vector
  growth, search positions and callback order against its vector implementation. The
  counted line parser and commit message cleanup follow the behavior
  of libgit2's parse.c and message.c. We checked the identity filter
  against its ident.c implementation, including the final four-byte marker. Line
  conversion follows crlf.c and the byte classification in str.c. The object-name and
  abbreviation rules follow oid.c, oid.h and oidarray.c. Buffer and
  string-list behavior follows buf.c, strarray.c and strlist.c. String
  operations, binary patch encoding and path quoting follow str.c and
  str.h. The splice operation in str.c credits the Git project. The
  message trailer rules follow libgit2's trailer.c. The date parser,
  relative calendar rules and mail formatting follow its date.c. Identity parsing,
  environment overrides and header formatting follow signature.c. Configuration
  callbacks and source extents follow config_parse.c. The RustV refspec
  grammar, wildcard transforms and shorthand selection follow refspec.c
  and the corresponding reference checks in refs.c. The RustV mailmap
  reader and name resolution follow mailmap.c. The page ownership and
  aligned allocation rules in the RustV Git pool follow pool.c. The allocator
  table, checked array sizes and string copies follow alloc.c,
  allocators/failalloc.c and allocators/stdalloc.c. Startup, shutdown
  and registration follow runtime.c. Index entry lookup follows index_map.c
  and the probing and resize behavior in util/hashmap.h, derived from khash by Attractive Chaos. See
  the [MIT notice](stdlib/git_driver/NOTICE.txt). Repository options and callbacks
  follow config_cache.c, proxy.c and trace.c. Configuration lists use the
  read, write and snapshot rules from config_list.c. Read-only backends
  follow config_mem.c and config_snapshot.c. Reachability and divergence
  follow the parent marking rules in graph.c. The byte utilities
  follow util.c, including Austin Appleby's public-domain MurmurHash3
  table hash. The [driver notice](stdlib/git_driver/NOTICE.txt) includes
  the University of California terms for binary search. Reference log entries
  and backend operations follow reflog.c. Reference storage, resolution
  limits and the logging policy follow refdb.c. Fetch records follow fetchhead.c.
  Some targets and optional services use [OpenSSL](https://openssl.org/).
- The graphics repositories [LanternEngine](https://github.com/ktheindifferent/LanternEngine)
  and [RustV-SDL](https://github.com/ktheindifferent/RustV-SDL) carry their
  own terms. Credit also goes to [SDL](https://libsdl.org/) and the
  authors of the included fonts, rasterizers and sample assets.
- The source tree includes notices for the color work based on pastel
  and DeltaE, coefficients from Arm Optimized Routines, Tree-sitter,
  Unicode data, certificate roots and the IANA time-zone database.

## Finding the notices

In a checkout, see the LICENSE files in the relevant core module and
the NOTICE files in the SDK's native driver directories. The source
mirror and the workspace lockfiles identify the dependency revisions.
Release packages and application bundles carry component notices for
their targets. Keep the applicable copyright, license and modification
notices when redistributing material. This guide supplements those
notices and grants no rights in third-party material.

## Certificate public key exclusions

The eight excluded keys in the SDK come from
[rustls-webpki 0.103.17](https://github.com/rustls/webpki/tree/7d4f8d83cc13d3f4169ef774aebb6319a376e000/src/data/distrusted).
RustV stores the public key fields in one file. The following notice
accompanies this data.

~~~text
Except as otherwise noted, this project is licensed under the following
(ISC-style) terms:

Copyright 2015 Brian Smith.

Permission to use, copy, modify, and/or distribute this software for any
purpose with or without fee is hereby granted, provided that the above
copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHORS DISCLAIM ALL WARRANTIES
WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHORS BE LIABLE FOR
ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

The files under third-party/chromium are licensed as described in
third-party/chromium/LICENSE.
~~~
