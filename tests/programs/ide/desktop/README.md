# Studio desktop workflow

[main.rv](main.rv) replaces only Studio’s entry point. It pumps the native
event loop against temporary projects and uses its own executable as the
local assistant. It exercises streaming, chat switching, approval
verification, guarded edits, restoration, stale merge choices and project
rename. Restore checks exercise individual changes, grouped attachment,
disk conflicts, hidden tabs, CRLF, a filtered return and undo across files.
Project replacement covers filtered search, keyboard navigation,
literal edits, attaching a diff, concurrent updates, grouped undo and
redo on both sides of a save. Large edits exercise early Enter, paging,
the match limit, tab groups and background buffer lifetimes. The review
tests cover numbered marks, note lines, undo, inspection, retests, the
verified PNG and coordinates in the outgoing text. Studio also checks
inline attachments, slash completion, undoable prompt insertion, personal
prompt edits, expanded composer visibility during a request, changing the next draft during a reply, the last sent request, filtering across groups, oversized sources,
cross-run screenshot previews and resetting attachment choices. It compares
the outgoing prompt with the last send, checks a changed file against a
version approval and rechecks the tab before sending. It also opens complete
code blocks by their displayed tag, previews insertions, attaches chat text
and rejects stale replacements. The Ask queue checks delivery with and
without History, approval expiry, edits, cancellation, errors, file changes
and screenshot mismatch. The fixture waits for the driver to release each
reply after preview verification so that CPU load cannot decide whether
approval expires. Timeline checks cover
filtering, expiring rows, overlapping tools, timing, reported plans and the
boundary between a streamed message and its final version.

Side-by-side checks compare the exact versions in all six reviews, search both columns across pages, step through changes, fold and expand lines, and close during alignment. Actions on the hidden page must have no effect.

The Design checks exercise dropdown defaults, form and rule edits, source selection, drag operations, undo, assistant proposals and an external merge.
Local form tests check page navigation, leap day, discrete slider values, focus, field definitions without answers, an unsaved source hash and F8 capture before stopping.
The suite also runs the console, WebKit at a phone width, the project designer
and a Lantern game. Review checks read the original PNG and exercise
zoom, search, linked follow-ups, pixel comparison, F8 drafts after stop,
verification and attachments across runs.

Run `make check-ide-desktop` from the repository root. Each completed
workflow prints a success line. The fixture does not use a connected AI provider.
