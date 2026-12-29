# Linux Studio adapter

[main.rv](main.rv) hosts the module emitted from the ordinary RustV sources in
[Studio](../README.md). The adapter uses the [native RustV dialect](../../../docs/native-projects.md#build-a-native-rustv-program).
The build supplies `RUSTV_IDE_MODULE` and embeds the module at compile time.

[gtk.rv](gtk.rv) declares the GTK 3 and GtkSourceView 4 interfaces.
[widgets.rv](widgets.rv) and [editor.rv](editor.rv) retain controls by ID
and queue application events. Restoring a saved control suppresses just its synchronous signals, including `notify::active` on a Settings switch. The settings sample and document tabs share the same GtkSourceView style and spacing controls. The icon theme searches the process’s temporary assets for [Studio symbols](../symbols.rv) and falls back to a system icon when a drawing is unavailable. [picker.rv](picker.rv) ranks commands,
paths and inline matches. [Commands](../palette.rv) keeps the Studio event loop active during selection. [Context selection](../context_picker.rv) keeps
checked rows and previews in the Studio event loop. [menus.rv](menus.rv) handles context
menus. Widget drag and drop accepts only sources within this window.

[Pane navigation](../panels.rv) reserves Ctrl+F6 and Ctrl+Shift+F6 before
forwarding keystrokes to a shell or preview. Only focus mapped, sensitive
widgets in the requested pane. Use `control_name` to name fields separately
from placeholder text and help. Icon buttons use the first action in
the tooltip, including when a narrow window hides their caption.

[follow.rv](follow.rv) handles scrolling while GTK lays out streaming text. It transfers the reading position with a chat and keeps the reader in place when older timeline rows expire. Editor, log and review
search contexts have independent lifetimes. Two text marks preserve the
scope of a restricted editor search. Return character and UTF-8 offsets
from the same GtkSourceSearchContext for navigation and review.
Tab and Shift+Tab move between paired find and replace fields. `code_output` creates a read-only GtkSourceView for [New file](../create_file.rv), the picker, [project replacements](../replace_review.rv), [code blocks](../block_panel.rv)
and [request comparison](../request_compare.rv). All of these can show line numbers. The bridge keeps a reference to each
background GtkSourceBuffer until it belongs to a text view or the tab
closes. Ctrl+click resolves the identifier under the pointer in a RustV editor. Previews and comparisons check the highlighted character again after GTK wraps the new text. Saving, undoing and applying grouped edits work on either kind
of buffer, including one the user has never displayed.

[paired.rv](paired.rv) links two read-only views on a shared vertical adjustment. Its source map supplies real line numbers and original text for the clipboard. Search stays separate from the underlying review. A search across pages uses a plain buffer without a view so GTK only lays out the visible page.

[jobs.rv](jobs.rv) moves pipe I/O off the
main thread and keeps each child in a separate process group.

[terminal.rv](terminal.rv) loads GTK 3 [VTE](https://gnome.pages.gitlab.gnome.org/vte/gtk3/) 0.70+ on demand. VTE owns each PTY, scrollback and child watch. Keep the [asynchronous spawn callback](https://gnome.pages.gitlab.gnome.org/vte/gtk3/method.Terminal.spawn_async.html) and the pointer return of [vte_regex_unref](https://gnome.pages.gitlab.gnome.org/vte/gtk3/method.Regex.unref.html) in sync with the GTK 3 declarations. The adapter emits events for spawn, exit, focus and selection state. Use [VTE pattern matching](https://gnome.pages.gitlab.gnome.org/vte/gtk3/method.Terminal.match_add_regex.html) to underline candidate project locations. A [Ctrl+click](https://gnome.pages.gitlab.gnome.org/vte/gtk3/method.Terminal.match_check_event.html) reads one token. Studio resolves it against Explorer. The selection actions read only the selected text. After a paste gesture, [request clipboard text](https://docs.gtk.org/gtk3/method.Clipboard.request_text.html) once and [paste the reviewed text](https://gnome.pages.gitlab.gnome.org/vte/gtk3/method.Terminal.paste_text.html) through VTE. Leave ordinary key combinations to the shell while it has focus.

[display.rv](display.rv) gets the mapped window from a private X server
and forwards scaled keyboard and pointer input. It loads XTEST only for
a desktop preview. Form Studio waits for visible controls before accepting
the first frame. Other desktop apps may present a solid color. [web.rv](web.rv) handles a per-run WebKitGTK view,
navigation and retry, page search through WebKitFindController, gutters on both axes and the snapshot callback.
On request, attach the Web Inspector (`WebKitWebInspector`)
frontend to a separate Studio container. A narrow page can be too small for
WebKit's default attachment. Handle both attach and open-window. Close the
inspector before removing its parent or the inspected view.
Capture checks the load counter, viewport and page address on either side of the
asynchronous operation so a new page cannot inherit the old route. [surface.rv](surface.rv) shares Cairo drawing,
PNG conversion and screenshot coordinates between views.
[marks.rv](marks.rv) renders pins, numbers, boxes and arrows onto the
destination context only. Drag events use the inverse camera transform.
Go to Line uses the GtkTextBuffer line index and a temporary tag. Keep
the scroll origin until cancel or commit. Previewing a jump must leave
the real selection and undo history intact.

Text drafts use a GtkSourceBuffer with undo history cleared on reset. `rv_exchange_text` swaps complete text views. The active composer has a placeholder overlay around the scroll area and the stored drafts have plain scroll areas. Each buffer reports changes only while it owns the active slot. The message field measures wrapped text in its actual allocation and caps the height of long pastes. Typed @ and / triggers share a bounded non-modal menu. A paste bypasses both triggers.
[comparison.rv](comparison.rv) pans and zooms two captures together. Its
divider stays inside the visible image. Pins and changed pixels are
overlays and never enter the saved evidence.

[widgets.rv](widgets.rv) uses a vertical insertion marker for fields and a horizontal position for editor tabs. The drop handler keeps the two file paths in separate event fields. Assistant attachments use their own target. [editor.rv](editor.rv) gives Design access to the existing tab's undo manager. Both Code and Design operate on the same GtkSourceBuffer.

[dates.rv](dates.rv) moves the selected calendar date across month and year boundaries. During a form test, the current row owns the source link even when the user clicks a toolbar button. [surface.rv](surface.rv) draws the validated form area after resolving pending allocations.

Run `make check-ide-desktop` at the repository root. This uses a temporary
display and projects, including a second display for the game preview.
