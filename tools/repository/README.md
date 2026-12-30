# Directory and library source checks

Run `make check-layout` at the root of a Git checkout. Stage new files and
their guides first. The checker reads the working copies of paths listed
in the index, including files under hidden, tracked directories.

- [guides.rv](guides.rv) requires a readable, nonempty `README.md` in each
  tracked directory except `.github/`. Its [checks guide](../../.github/CHECKS.md)
  has a different name because GitHub gives a README there priority over
  the project homepage. The checker flags tracked `.rs` files outside the top-level
  `bootstrap/` directory and expects exactly one relative link per module guide in
  [the API index](../../docs/api/README.md). A submodule's own repository
  maintains the guides below its root. The checker resolves single-line
  Markdown links and double-quoted HTML `src` and `href` paths relative
  to each guide. It compares paths with the index and skips fenced examples,
  web URLs, queries and fragments. It never opens a link target.
- [annotations.rv](annotations.rv) uses [the RustV scanner](../../docs/api/source.md)
  to find named functions, methods, trait declarations and host calls in
  the RustV sources under [core](../../core/), [native](../../native/),
  [stdlib](../../stdlib/), [web/runtime](../../web/runtime/) and
  [playground/wasm](../../playground/wasm/). This includes new folders,
  platform bindings and the [portable SDL copy](../../stdlib/sdl/src/).
  The pinned Lantern and RustV-SDL repositories are separate. Put a `//` description
  immediately above the declaration, including its modifiers. Native
  attributes can span multiple lines between the note and signature.
  Leave no blank line between them. A callback
  type, quoted example or commented-out declaration adds no requirement.
- [main.rv](main.rv) reports missing descriptions by file, line and name.
  Review each description with the implementation. This check detects
  absent comments and cannot establish whether a comment is accurate.
  Update SDL descriptions in RustV-SDL and refresh the
  [pinned copy](../../PROJECT-CONTEXT/lantern.md).
- [tests.rv](tests.rv) covers nested paths, submodules, malformed inputs,
  duplicate links, quoted tokens, modifiers and indented methods.
- [editions.rv](editions.rv) checks release and preview versions, links
  the two hosted manuals and installs [responsive navigation](editions.css).
  See [staging a preview](../../PROJECT-CONTEXT/editor.md#stage-a-documentation-preview)
  for the directory layout and verification steps. The tool operates on
  fresh site copies and leaves offline archives independent.
