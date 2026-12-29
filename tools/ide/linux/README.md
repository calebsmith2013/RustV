# Linux Studio adapter

[main.rv](main.rv) hosts the module emitted from the ordinary RustV sources in
[Studio](../README.md). The adapter uses the [native RustV dialect](../../../docs/native-projects.md#build-a-native-rustv-program).
The build supplies `RUSTV_IDE_MODULE` and embeds the module at compile time.

[gtk.rv](gtk.rv) declares the GTK 3 and GtkSourceView 4 interfaces.
[widgets.rv](widgets.rv) and [editor.rv](editor.rv) retain controls by ID
and queue application events. [picker.rv](picker.rv) ranks commands,
paths and inline matches. [Context selection](../context_picker.rv) keeps
checked rows and previews in the Studio event loop. [menus.rv](menus.rv) handles context
menus. Widget drag and drop accepts only sources within this window.
[follow.rv](follow.rv) handles scrolling while GTK lays out streaming text and keeps the reader in place when older timeline rows expire. Editor, log and review
search contexts have independent lifetimes. Tab and Shift+Tab move between paired find and replace fields. File previews in the picker, [project replacements](../replace_review.rv), [code blocks](../block_panel.rv)
and [request comparison](../request_compare.rv) use a read-only GtkSourceView to
number the actual file lines. The bridge keeps a reference to each
background GtkSourceBuffer until it belongs to a text view or the tab
closes. Saving, undoing and applying grouped edits work on either kind
of buffer, including one the user has never displayed.

[paired.rv](paired.rv) links two read-only views on a shared vertical adjustment. Its source map supplies real line numbers and original text for the clipboard. Search stays separate from the underlying review. A search across pages uses a plain buffer without a view so GTK only lays out the visible page.

[jobs.rv](jobs.rv) moves pipe I/O off the
main thread and keeps each child in a separate process group.

[display.rv](display.rv) gets the mapped window from a private X server
and forwards scaled keyboard and pointer input. It loads XTEST only for
a desktop preview. [web.rv](web.rv) handles a per-run WebKitGTK view
and its snapshot callback. [surface.rv](surface.rv) shares Cairo drawing,
PNG conversion and screenshot coordinates between views.
[marks.rv](marks.rv) renders pins, numbers, boxes and arrows onto the
destination context only. Drag events use the inverse camera transform.
Text drafts use a GtkSourceBuffer with undo history cleared on reset. The message field measures wrapped text in its actual allocation and caps the height of long pastes. Typed @ and / triggers share a bounded non-modal menu. A paste bypasses both triggers.
[comparison.rv](comparison.rv) pans and zooms two captures together. Its
divider stays inside the visible image. Pins and changed pixels are
overlays and never enter the saved evidence.

[widgets.rv](widgets.rv) distinguishes internal field drops above and below a row from attachment drops. [editor.rv](editor.rv) gives Design access to the existing tab's undo manager. Both Code and Design operate on the same GtkSourceBuffer.

[dates.rv](dates.rv) moves the selected calendar date across month and year boundaries. During a form test, the current row owns the source link even when the user clicks a toolbar button. [surface.rv](surface.rv) draws the validated form area after resolving pending allocations.

Run `make check-ide-desktop` at the repository root. This uses a temporary
display and projects, including a second display for the game preview.
