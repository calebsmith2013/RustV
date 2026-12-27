# Interactive lessons

[lessons.json](lessons.json) orders the examples, selects source files
and declares checks, replays and project assets. Edit the RustV source
beside the manifest. Use the [ferry](ferry.rv) and [Aurora postcard](aurora_post.rv)
projects as examples of packaging assets with a lesson.

[Reopen a print order](drafts.rv) reads a recovery copy against a second
editor's values. Its challenge switches which side of the conflict wins.
Keep the starting program in sync with the [form example](../api/forms.md#recover-unfinished-edits).

The [site builder](../../tools/build_docs.py) validates lesson inputs and
prepares the playground and downloads. Run `make docs` at the repository
root, then check [the rendered examples](../../tests/browser/README.md).
