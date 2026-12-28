# Build a point-and-click panel

Use `std ui` to connect [forms](forms.md) to [layout rectangles](layout.md). The panel owns one editable form and keeps track of focus, pointer capture and text selection. Each input produces a new panel. Supply events yourself or use [Lantern](lantern.md#edit-a-form-in-a-window) for input, clipboard actions and drawing.

Try the [Print Studio application](../../examples/lantern/print_studio.rv) with the Lantern SDK. It renders a live print proof, changes ink sets, validates an edition and saves it locally. The [recorded session](../../examples/lantern/print_studio.json) submits an empty title, fixes it, drags a slider and saves the result in isolated replay storage.

## Open a saved form

Start with a [form design](forms.md#design-a-reusable-form) for both the
controls and their validation rules. A fixed action row stays in reach
even when the fields need to scroll. Press Enter on the arrival field in
this example. The date check focuses the departure field.

```rustv playground
use std forms as f;
use std layout as l;
use std ui;

fn main() -> result<unit> {
    let plan = f.design("Room","Reserve",[
        f.date("arrival","Arrival","2032-02-29"),
        f.date("departure","Departure","2032-02-28")
    ],[f.Rule("arrival",f.Relation::Before,"departure","Choose a later day")])?;
    let view = ui.form_view(plan,l.Rect(12,56,420,264))?;
    let ready = ui.view_focus(view,some("arrival"))?;
    let tried = ui.view_step(ready,ui.key(ui.Key::Enter))?;
    let panel = ui.view_panel(tried);
    print(option_unwrap_or(ui.focused(panel),"No field"));
    print(option_unwrap_or(f.message(ui.model(panel),"departure"),"Ready"));
    let custom = ui.design_panel(plan,[
        ui.control("arrival",l.Rect(8,8,204,76)),
        ui.control("departure",l.Rect(220,8,204,76)),
        ui.submit("go","Book",l.Rect(8,92,416,40))
    ])?;
    print(int_text(list_len(ui.controls(custom))));
    let split = f.with_page_breaks(plan,[1])?;
    let start = ui.form_view(split,l.Rect(12,56,420,264))?;
    let (current,total) = ui.form_position(ui.view_panel(start));
    print(f"Step {current + 1} of {total}");
    ok(())
}
```

```text
departure
Choose a later day
3
Step 1 of 2
```

### `ui.form_view`

Create a [scrollable view](#scroll-a-form) with one field per row in design
order. Use `ui.view_panel` to read its panel and `ui.viewport` with
`"@fields"` to inspect the scroll area. Draw a title separately with
`forms.headings`. The submit and reset buttons emit `"@submit"` and
`"@reset"`. Invalid submissions instead reveal and focus the first issue.
Check the action after each update before using `forms.pairs`.

Give the view at least 240 by 168 logical pixels. Each dimension is limited
to 8,192, and the right and bottom edges to 16,384. The field column reserves
12 pixels for a scrollbar. Use [Lantern's view helpers](lantern.md#scroll-in-a-window)
to connect pointer, keyboard and wheel input.

With [page breaks](forms.md#split-a-form-into-steps), Continue and Back
change the visible rows in place. They preserve the draft without
emitting a submit action. Enter activates the forward action. A failed
final check reveals the first invalid field, even on an earlier page.
Reset restores every page and returns to the first. Use a fresh
`ui.form_view` to change the design. `ui.replace` and `ui.view_replace`
reject replacements of a paged panel.

### `ui.form_position`

Read `(page,count)` from a panel. For a view, pass `ui.view_panel(view)`.
Use `page + 1` in a visible label. Ordinary panels return `(0,1)`.

### `ui.design_panel`

Use your own controls for a fresh draft of the design. Each named field
needs a control. The panel applies the stored rules whenever it processes
a submit button. Replacing the model or changing positions with `ui.replace`
preserves the rules. A replacement that would invalidate a rule fails.
Create a fresh panel to use a different design.

## Scale a form

Pass the same display to layout, input and painting. Its screen is the
rectangle you can draw into, in pixels. Its area is the grid in which
controls, scroll offsets and selection positions live. This example
switches to a larger, higher contrast view while someone edits a name.

```rustv playground
use std forms;
use std layout as l;
use std ui;

fn main() -> result<unit> {
    let plan = forms.design("Visit","Book",[
        forms.required(forms.input("name","Name","",24))
    ],[])?;
    let screen = l.Rect(8,12,320,240);
    let day = ui.display(screen,ui.Theme::Light,100,false)?;
    let start = ui.display_form(plan,day)?;
    let active = ui.view_focus(start,some("name"))?;
    let edited = ui.view_step(active,ui.typing("Lee"))?;
    let large = ui.display(screen,ui.Theme::HighContrast,200,true)?;
    let next = ui.resize_form(edited,large)?;
    print(forms.value(ui.model(ui.view_panel(next)),"name")?);
    let grid = ui.display_info(large).area;
    print(f"{grid.width} by {grid.height}");
    let pointer = ui.display_event(large,ui.pointer(28,24,false,false,false));
    print(f"{pointer.x},{pointer.y}");
    let box = option_ok_or(ui.display_box(large,l.Rect(10,6,20,10)),"hidden")?;
    print(f"{box.x},{box.y}");
    print(int_text(ui.motion_duration(large,150)));
    ok(())
}
```

```text
Lee
160 by 120
10,6
28,24
0
```

### `ui.display`

Specify a physical rectangle, a [theme](../api-types.md#uitheme), an
integer percentage from 100 through 200 and a reduced motion preference.
Use at least 240 by 168 pixels, up to 8,192 on each axis and at most
16,777,216 pixels in total. The right and bottom edges must fit within
16,384. Pass the result to [Lantern](lantern.md#draw-a-scaled-form)
or use the conversion functions below with your own renderer.

### `ui.display_info`

Read the screen, logical area, theme, percentage and motion preference.
The area starts at (0, 0). Each size is the physical size multiplied by
100 and divided by the percentage, rounded down. Use the actual sizes
for drawing and input so that the last row of pixels remains reachable.

### `ui.display_form`

Lay out a design in the logical area. Below 240 logical pixels wide or
168 high the action buttons join the scrolling column as full-width
rows. Tab or scroll to bring them into view. Wider and taller views
keep the usual fixed row.

### `ui.resize_form`

Pass a view created by `ui.form_view`, `ui.display_form` or an earlier
resize and a new display. Keep the returned view. It retains the page,
draft, validation messages, disabled controls, focus and text selection.
The old vertical offset is clamped and adjusted to reveal the focus.
A resize cancels pointer capture, hover and pending actions. Process a
submit before changing displays. For a custom panel, use `ui.view_replace`.

### `ui.display_event`

Map a physical pointer to a logical pixel before calling `ui.view_step`.
A pointer outside the screen stays outside for hit testing. Its coordinates
stop at the nearest edge so an existing drag can finish. Keyboard events
pass through unchanged. Lantern's `display_input` already converts the event.

### `ui.display_box`

Convert a logical rectangle, such as the visible part of a placement, to
a physical rectangle. The result is clipped to the display. A hidden,
empty or overflowing rectangle gives `none()`. Adjacent controls share a
single boundary even at fractional scales.

### `ui.motion_duration`

Get the requested number of milliseconds, or zero when reduced motion is
enabled. When the result is zero, show the final state immediately.
Keep application timeouts independent of animation preferences.

## Validate before saving

The order of the controls in `panel` determines tab order and paint order. Submitting an invalid form reveals the errors and focuses the first invalid field in schema order. A successful submit emits the name of the button. The application chooses when to persist and commit.

```rustv playground
use std ui;
use std layout as l;
use std forms as f;

fn main() -> result<unit> {
    let data = f.create([f.required(f.input("city","City","",24))])?;
    let entry = ui.control("city",l.Rect(0,0,160,60));
    let save = ui.submit("save","Save",l.Rect(0,64,100,28));
    let initial = ui.panel(data,[entry,save])?;
    let enter = ui.key(ui.Key::Enter);
    let invalid = ui.step(initial,enter)?;
    print(option_unwrap_or(ui.focused(invalid),"none"));
    let draft = ui.step(invalid,ui.typing("Oslo"))?;
    let ready = ui.step(draft,enter)?;
    let name = option_unwrap_or(ui.action(ready),"none");
    let value = f.value(ui.model(ready),"city")?;
    print(f"{name} {value}");
    ok(())
}
```

```text
city
save Oslo
```

### `ui.control`

Place a named form field in a rectangle. The field supplies the type, label, hint and validation rule.

### `ui.submit`

Create a button that submits the form before emitting its action. A panel accepts at most one such button. Enter uses it from a single-line editor or a panel without focus. In a memo press the word modifier with Enter to submit.

### `ui.panel`

Pair a form with controls. Include each field exactly once. Supply unique nonblank names, nonblank button captions and valid nonempty bounds. A button cannot share a name with a field. Disabled controls remain visible and skip focus.

### `ui.key`

Make a keyboard event. Set `shift` for reverse tab or extending selection, and `word` for word movement or erasure. `Key::All` selects all text. Pressing Escape releases capture and clears focus.

### `ui.step`

Apply one event. Tab cycles through active controls. Left and right move the caret or change a choice or slider. Up and down adjust numbers and sliders, change a choice or move between logical lines in a memo. Home and End move to the limits. Activate a button, toggle or choice with Space or Enter. Send printable characters in `committed`.

### `ui.focused`

Get the keyboard target, if any. Leaving an enabled field marks it as visited for validation.

### `ui.typing`

Make a text event for committed input. Editing replaces the selected range within the field's scalar limit. Single-line controls drop pasted newlines. Memos retain line breaks.

### `ui.action`

Read a button action immediately after `step`. The next step clears it, even for an idle event. A failed submit emits no action.

### `ui.model`

Read the current form. Use `forms.value`, `forms.issues` or `forms.pairs` to inspect its draft.

## Capture the pointer

A slider keeps moving after the pointer leaves its bounds. A button activates only if the release lands on the button that received the press. Send both edges in one sample for a fast tap.

```rustv playground
use std ui;
use std layout as l;
use std forms as f;

fn main() -> result<unit> {
    let data = f.create([f.slider("zoom","Zoom",0,0,100,5)])?;
    let mut items = ui.fields(data,[l.Rect(10,10,101,60)])?;
    push(items,ui.button("help","Help",l.Rect(10,76,100,26)));
    let start = ui.panel(data,items)?;
    let drag = ui.step(start,ui.pointer(60,30,true,true,false))?;
    let active = option_unwrap_or(ui.captured(drag),"-");
    let over = option_unwrap_or(ui.hovered(drag),"-");
    print(f"drag {active} over {over} at {ui.slider_position(drag,active)?}");
    let end = ui.step(drag,ui.pointer(200,30,false,false,true))?;
    let target = option_unwrap_or(ui.hit(end,20,80),"-");
    print(f"zoom {f.number(ui.model(end),active)?}, next {target}");
    ok(())
}
```

```text
drag zoom over zoom at 50
zoom 100, next help
```

### `ui.fields`

Combine a form and one rectangle per field in schema order. Append buttons or rearrange the returned list before constructing a panel.

### `ui.button`

Create a named action button. The application receives its name without validation or changes to the draft.

### `ui.pointer`

Make a pointer event with logical coordinates, press edge, held state and release edge. Set `inside` to false when outside the view. During a drag continue to send the nearest representable coordinates. For text controls set `caret` to the scalar index under the pointer.

### `ui.captured`

Read the pressed target. Capture ends on release, cancellation or a pointer sample with no edges and no button down.

### `ui.hovered`

Read the last active target under the pointer. Hover and capture may refer to different controls.

### `ui.hit`

Hit-test from the last painted rectangle toward the first. A disabled top control blocks controls underneath. Outside points have no target.

### `ui.slider_position`

Return the zero-based horizontal pixel of a slider thumb on the full control width. The first and last pixels represent the two endpoints. Thin controls can span many steps. Midpoint ties round upward.

## Disable a control during a save

Disable the button as soon as the request starts. This cancels a press
in progress. The release of that press cannot start another request,
even if you re-enable the button first.

```rustv playground
use std ui;
use std forms;
use std layout as l;

fn main() -> result<unit> {
    let button = ui.submit("save", "Save", l.Rect(0, 0, 120, 36));
    let panel = ui.panel(forms.create([])?, [button])?;
    let held = ui.step(panel, ui.pointer(50, 12, true, true, false))?;
    let busy = ui.enable(held, "save", false)?;
    if !ui.enabled(busy, "save") { print("Saving"); }
    let ready = ui.enable(busy, "save", true)?;
    let released = ui.step(ready, ui.pointer(50, 12, false, false, true))?;
    if is_some(ui.action(released)) { return err("unexpected second write"); }
    let clicked = ui.step(released, ui.pointer(50, 12, true, false, true))?;
    print(option_unwrap_or(ui.action(clicked), "no action"));
    ok(())
}
```

```text
Saving
save
```

### `ui.enabled`

Check whether a named field or button can receive input. Unknown names
return `false`. Disabled controls stay in the layout and accessibility tree.

### `ui.enable`

Pass a panel, control name and desired state. Unknown names return an
error. Disabling a control clears its own focus, hover, capture and
outstanding action. Disabled controls block hits on anything behind them.
Tab skips them and Enter cannot activate a disabled submit button.
For a field the panel also updates its [form](forms.md#read-a-complete-submission),
which retains the draft and clears custom errors on a change of state.

## Show the selected text

The visible line and caret use [Unicode scalar offsets](editing.md). For a fixed-width font pass the available columns and rows, then use `line_index` to translate pointer coordinates back into the original text.

```rustv playground
use std ui;
use std forms as f;
use std layout as l;
use std editing;

fn main() -> result<unit> {
    let data = f.create([f.input("name","Name","Joséphine",30)])?;
    let p = ui.panel(data,[ui.control("name",l.Rect(0,0,120,60))])?;
    let end = ui.focus(p,some("name"))?;
    let mut move = ui.key(ui.Key::Left);
    move.shift = true;
    let draft = ui.step(end,move)?;
    let line = option_ok_or(ui.selection(draft),"no text")?;
    let shown = ui.lines(draft,"name",5,1)?;
    let at = option_ok_or(ui.line_index(shown,2,0),"empty")?;
    print(f"selected {editing.selected(line)}, column 2 at {at}");
    ok(())
}
```

```text
selected e, column 2 at 5
```

### `ui.focus`

Set an active target by name or use `none()` to clear it. Moving into a text control places the caret at the end. An unknown or disabled target gives an error.

### `ui.selection`

Return the focused `editing.Line` for text, integer, date and memo fields. A collapsed selection has equal anchor and caret. Other controls give `none()`.

### `ui.lines`

Return visible text, selection intervals and a relative caret for fixed-width drawing. Single-line fields scroll horizontally. Memos break at line endings and wrap by scalar count, keeping the caret row visible. Supply positive dimensions and at most 4,096 rows.

### `ui.line_index`

Map a visible column and row to the original scalar offset. Clamp to line ends. A row below the last visible line maps to its end. An empty list has no index.

## Replace the model or layout

Replace a model after saving or applying external validation. A resize can supply different rectangles with the same names. Revert always uses the last committed form values.

```rustv playground
use std ui;
use std layout as l;
use std forms as f;

fn main() -> result<unit> {
    let data = f.create([f.input("port","Port","Hilo",30)])?;
    let entry = ui.control("port",l.Rect(0,0,144,64));
    let undo = ui.reset("undo","Revert",l.Rect(0,68,144,30));
    let p = ui.panel(data,[entry,undo])?;
    let next = ui.replace(p,f.edit(data,"port","Lima")?,ui.controls(p))?;
    let tap = ui.pointer(20,80,true,false,true);
    let after = ui.step(next,tap)?;
    print(f.value(ui.model(after),"port")?);
    ok(())
}
```

```text
Hilo
```

### `ui.reset`

Create a button that restores saved values before emitting its action. The form's enabled states persist.

### `ui.replace`

Validate a replacement form and control list. Preserve focus by name if possible, clamp the selection to new text and clear hover, capture and action. Keep disabled buttons by name. The replacement form sets the field states.

### `ui.controls`

Return the panel's current controls in paint order.

## Scroll a form

Use a view to keep actions fixed while scrolling the fields. The panel still owns the data and the tab order. Read it with `ui.view_panel` after each input. Give a field bounds in its own pane's content coordinates. Leave fixed controls out of every pane.

```rustv playground
use std ui;
use std layout as l;
use std forms as f;

fn main() -> result<unit> {
    let data = f.create([f.required(f.input("title", "Title", "", 30))])?;
    let p = ui.panel(data, [
        ui.control("title", l.Rect(8, 206, 148, 60)),
        ui.submit("save", "Save", l.Rect(10, 140, 120, 32))
    ])?;
    let body = ui.Pane("body", "", l.Rect(10, 10, 180, 120), l.Size(168, 276), ["title"]);
    let before = ui.view(p, [body])?;
    let press = ui.pointer(30, 150, true, false, true);
    let errors = ui.view_step(before, press)?;
    let place = option_ok_or(ui.viewport(errors, "body"), "missing pane")?;
    print(int_text(place.window.y));
    let draft = ui.view_step(errors, ui.typing("Weaving"))?;
    let ready = ui.view_step(draft, ui.key(ui.Key::Enter))?;
    let submitted = ui.view_panel(ready);
    print(option_unwrap_or(ui.action(submitted), "pending"));
    let stored = f.commit(ui.model(submitted))?;
    let updated = ui.view_replace(ready, stored, ui.controls(submitted), [body])?;
    let saved = ui.view_enable(updated, "save", false)?;
    let top = ui.view_move(saved, "body", 0, 0)?;
    let page = ui.view_page(top, false, false);
    let wheel = ui.view_scroll(page, 20, 50, false, true, 20);
    print(int_text(option_ok_or(ui.viewport(wheel, "body"), "pane")?.window.y));
    let again = ui.view_focus(wheel, some("title"))?;
    print(int_text(option_ok_or(ui.viewport(again, "body"), "pane")?.window.y));
    ok(())
}
```

```text
146
save
100
146
```

### `ui.Pane`

Give the pane a unique nonblank name, a parent name (`""` for the screen), outer bounds, a content size and the names of its controls. A child's outer bounds are relative to its parent's content. An overflowing axis reserves a 12-pixel scrollbar along the opposite edge. This can make a second scrollbar necessary. Leave at least 24 pixels of track length and one pixel of usable width and height.

### `ui.view`

Put a panel into up to 128 panes, at most 16 levels deep. List parents before children. Bounds and extents must be nonempty. Each control belongs to at most one pane. Contain controls and children in the specified content size. Keep sibling panes disjoint and leave their area clear of the parent's own controls. Overlapping controls in the same pane still follow panel paint order. Building the view clears pointer state and reveals the focused control.

### `ui.view_panel`

Get the current panel for `ui.model`, `ui.selection`, `ui.action` and the other panel queries. Use the view functions to step and hit test it in screen coordinates.

### `ui.viewport`

Look up a named pane. Read `window` for its offset and usable dimensions in content pixels, `limit` for the last legal offsets and `visible` for its clipped screen area. A completely hidden pane has an empty visible rectangle. An unknown name returns `none()`.

### `ui.view_move`

Set both offsets in one pane. Clamp them to its limits, discard the one-step action and cancel pointer capture. This works while a parent hides the pane.

### `ui.view_scroll`

Scroll under a screen point by a pixel distance. Set `horizontal` for horizontal movement or `back` for smaller offsets. Pass unused distance from the innermost pane to its parent until consumed or at the outer edge. A captured pointer blocks wheel movement.

### `ui.view_page`

Page by one usable width or height in the focused pane. At an edge try its parent. With no focused pane use the first scrollable root on that axis. Keyboard focus stays on its control.

### `ui.view_enable`

Change a field or button's availability inside a scrolling view. It follows `ui.enable`, preserves pane offsets and leaves independent scrollbar drags in progress. Read the resulting control state with `ui.enabled(ui.view_panel(view), name)`.

### `ui.view_focus`

Focus an enabled control and scroll each containing pane enough to reveal it. For a control wider or taller than the visible space, align the start of that axis. Use `none()` to clear focus.

### `ui.view_replace`

Update the form, controls and panes. Preserve focus and clamp the text selection as in `ui.replace`. Restore pane offsets by name, clamp to the new sizes and clear capture. Call `ui.view_focus` to bring a moved control back into view.

## Connect a window

[Lantern](lantern.md#scroll-in-a-window) handles pointer coordinates, the clipboard, keyboard commands and rendering. A custom renderer can use the same clipped rectangles for painting and input. Here a horizontal scrollbar stays below a partly visible button.

```rustv playground
use std ui;
use std layout as l;
use std forms;

fn main() -> result<unit> {
    let p = ui.panel(forms.create(list<forms.Field>())?, [
        ui.button("open", "Open", l.Rect(16, 4, 88, 32))
    ])?;
    let pane = ui.Pane("rail", "", l.Rect(10, 20, 100, 60), l.Size(240, 48), ["open"]);
    let first = ui.view(p, [pane])?;
    let next = ui.view_scroll(first, 34, 28, true, false, 40);
    let visible = ui.placements(next)[0];
    let event = ui.pointer(10, 24, true, true, false);
    let target = option_ok_or(ui.view_target(next, event), "button")?;
    print(f"{visible.left} {visible.visible.width} {target.x}");
    print(option_unwrap_or(ui.view_hit(next, 10, 24), "miss"));
    let held = ui.view_step_inset(next, event, 9)?;
    print(f"{ui.view_captured(held)}");
    print(int_text(list_len(ui.scrollbars(held))));
    let up = ui.view_step(held, ui.pointer(10, 24, false, false, true))?;
    print(option_unwrap_or(ui.action(ui.view_panel(up)), "cancelled"));
    ok(())
}
```

```text
24 64 24
open
true
1
open
```

### `ui.placements`

Read visible controls in paint order. Clip each to `visible` on screen. Begin the source at `left`, `top` inside the original control. Both offsets stay nonnegative even when the unclipped control would begin offscreen.

### `ui.scrollbars`

Get visible tracks and optional thumbs in screen coordinates. A parent can clip a thumb entirely while leaving part of the track visible. Use `dragging` for feedback.

### `ui.view_hit`

Find the top control under a screen point after clipping. Disabled controls block the hit. Right and bottom edges are exclusive. Scrollbars and empty areas return `none()`.

### `ui.view_target`

Resolve a press or captured pointer sample to the control and zero-based pixel coordinates inside it. While dragging outside the control the result clamps to its nearest pixel. Use these coordinates with `ui.lines` and `ui.line_index` to supply a text caret in the event.

### `ui.view_captured`

Return true while holding a control, thumb or scrollbar track. Continue forwarding release events outside the pane.

### `ui.view_step`

Process a screen-space pointer or keyboard event. A track click pages toward the pointer. Dragging uses the initial grip point. Tab and failed validation reveal the new focus. Pointer presses leave a partly visible control in place. Read `ui.action(ui.view_panel(next))` before the next event.

### `ui.view_step_inset`

Process the same event with each slider's endpoints moved in by the given number of pixels. Leave at least two distinct endpoint pixels. All other control geometry stays unchanged.

## Open a menu or dialog

Start with a [view](#scroll-a-form) and put it on a desktop. The desktop routes input to the front view. A menu takes over until the user chooses a command or dismisses it.

This form opens the choice list with Enter. Down and Enter change the field from a pencil to a brush. The second menu offers two actions. The current selection survives opening and dismissing a dialog.

```rustv playground
use std ui;
use std forms as f;
use std layout as l;

fn main() -> result<unit> {
    let data = f.create([f.choice("tool","Tool","pen",[("pen","Pencil"),("paint","Brush")])])?;
    let p = ui.panel(data,[ui.control("tool",l.Rect(12,16,168,64))])?;
    let view = ui.view_focus(ui.view(p,list<ui.Pane>())?,some("tool"))?;
    let mut d = ui.desktop(view,l.Rect(0,0,248,196),28)?;
    let enter = ui.key(ui.Key::Enter);
    d = ui.dispatch(d,enter,12)?;
    d = ui.dispatch(d,ui.key(ui.Key::Down),145)?;
    d = ui.dispatch(d,enter,253)?;
    let panel = ui.view_panel(ui.front(d).view);
    print(f.value(ui.model(panel),"tool")?);
    let actions = [
        ui.Command("back","Undo","Ctrl+Z",false,false),
        ui.Command("grid","Show grid","G",true,true)
    ];
    d = ui.open_menu(d,l.Rect(180,10,60,32),168,actions,none())?;
    let menu = option_ok_or(ui.popup(d),"menu closed")?;
    print(menu.rows[0].item.label);
    d = ui.dispatch(d,enter,390)?;
    print(option_ok_or(ui.chosen(d),"no action")?.name);
    d = ui.push_dialog(d,"Settings",view)?;
    d = ui.dispatch(d,ui.key(ui.Key::Escape),611)?;
    print(option_ok_or(ui.closed(d),"still open")?.name);
    ok(())
}
```

```text
paint
Undo
grid
Settings
```

### `ui.desktop`

Put a view at the root. Supply a nonempty screen rectangle and a positive menu row height in pixels. At least one row must fit. The screen controls menu placement. The views keep their own coordinates.

### `ui.front`

Read the top [layer](../api-types.md#uilayer). The root has an empty name. Read its model with `ui.model(ui.view_panel(ui.front(d).view))`.

### `ui.push_dialog`

Place a named view on top. Use up to 16 dialogs with distinct, nonblank names. The new view receives focus on its first available control if it has no focus. Underlying views retain focus, text selections and scroll positions. Opening a dialog cancels a menu or drag.

### `ui.closed`

Read the layer just closed by `ui.close_dialog` or Escape. An application can use the form it contains after a successful submit, or ignore its contents on cancellation. Read the value before the next desktop update.

### `ui.Command`

Give a command a unique nonblank name, a nonblank display label, optional hint text, an enabled flag and a check mark flag. The hint can describe a shortcut implemented by the application. It does not bind a key.

### `ui.open_menu`

Anchor 1 to 4,096 commands to a valid rectangle. Supply a positive width and, optionally, a command name to highlight. An unknown name fails. An unavailable command falls back to the first enabled one. The menu prefers to fit below the anchor. Otherwise it tries above, uses the side with more whole rows or overlaps the anchor when neither side fits a row. Width is limited to the screen.

### `ui.popup`

Read the visible [menu rows](../api-types.md#uimenurow), the first row index, the total count and the menu bounds. `field` identifies the form field behind a choice list. A command menu has no field.

### `ui.chosen`

Read the command accepted in the most recent update, including an accepted choice. Check it before opening another menu or dialog. When handling form actions, use `ui.action(ui.view_panel(ui.front(d).view))`.

### `ui.dispatch`

Pass one [event](../api-types.md#uievent) and the current time in milliseconds. A click, Enter or Space on a choice opens its list. Arrow keys can still change a closed field directly.

| Input while a menu is open | Effect |
| --- | --- |
| Up, Down, Home, End | Navigate enabled rows. The arrows wrap. |
| Enter or Space | Accept the highlighted command. |
| Committed text | Search label prefixes without regard to case. Type again within 700 ms to extend a match. Repeat one letter to cycle through matches. |
| Pointer press and release | Commit only when both land on the same enabled row. An outside press dismisses the menu and is consumed. |
| Tab or Shift+Tab | Dismiss the menu and move focus. |
| Escape | Dismiss just the menu. Another Escape closes the front dialog, if any. |

Search uses [Unicode lowercase](text.md#normalize-a-label) and keeps at most 256 scalars in a prefix. A clock moving backwards begins a new search. A menu with no enabled entries can still be dismissed.

## Fit a menu to a small window

Use the visible rows when drawing a menu yourself. This choice list spans two pages. A page movement exposes the fourth item. Scrolling the wheel back one row exposes the original selection again. Cancel the preview before resizing the desktop.

```rustv playground
use std ui;
use std layout as l;
use std forms as f;

fn main() -> result<unit> {
    let styles = [("a","Arc"),("b","Box"),("c","Cross"),("d","Dot")];
    let data = f.create([f.choice("shape","Shape","b",styles)])?;
    let field = ui.control("shape",l.Rect(0,0,156,56));
    let v = ui.view(ui.panel(data,[field])?,list<ui.Pane>())?;
    let area = option_ok_or(ui.view_bounds(v),"empty")?;
    let mut d = ui.desktop(v,l.Rect(0,0,area.width,96),20)?;
    d = ui.open_choices(d,"shape",area.width)?;
    d = ui.desktop_page(d,false,false);
    let show = option_ok_or(ui.popup(d),"closed")?;
    for row in show.rows { print(row.item.label); }
    d = ui.desktop_scroll(d,6,70,false,true,1);
    let control = ui.pointer(12,11,true,true,false);
    if is_none(ui.desktop_target(d,control)) { print("menu owns input"); }
    d = ui.desktop_resize(ui.cancel(d),l.Rect(0,0,232,174),24)?;
    d = ui.set_front(d,v);
    d = ui.push_dialog(d,"Options",v)?;
    print(int_text(list_len(ui.layers(d))));
    d = ui.dispatch_inset(d,ui.key(ui.Key::Tab),10,9)?;
    d = ui.close_dialog(d)?;
    print(option_ok_or(ui.closed(d),"missing form")?.name);
    ok(())
}
```

```text
Cross
Dot
menu owns input
2
Options
```

### `ui.layers`

Return all layers in paint order, starting with the root. Only the front view receives input.

### `ui.set_front`

Install a replacement view in the current layer. This ends any open menu, pointer capture or pending action. To keep focus and scroll offsets when a form changes size, first adapt its controls with `ui.view_replace`.

### `ui.close_dialog`

Close the front dialog, restoring its parent. The root cannot be closed. Applications can inspect the result through `ui.closed`.

### `ui.view_bounds`

Find the smallest rectangle around the outer panes and fixed controls. Scrolling a pane does not change this rectangle. An empty view returns `none()`.

### `ui.desktop_resize`

Change the screen rectangle and menu row height. The same limits as `ui.desktop` apply. Resizing cancels any popup and releases the pointer. Use `ui.set_front` to update a view whose layout also changed.

### `ui.open_choices`

Focus and reveal an enabled choice field, then list its options in a menu of the requested width. The current option has a check mark. Accepting an option updates and touches the form. Escape keeps the previous value.

### `ui.dispatch_inset`

Dispatch using the specified thumb inset for slider tracks, as in `ui.view_step_inset`. The default is zero.

### `ui.desktop_target`

Look up the pointer target in the front view for caret calculations. Returns `none()` while a popup owns the pointer.

### `ui.desktop_scroll`

Pass pointer coordinates, the horizontal and backward flags, and a distance in pixels. An open menu accepts vertical scrolling inside its bounds, rounded up to whole rows. The wheel cannot scroll the underlying view until the menu closes.

### `ui.desktop_page`

Move a menu by one visible page or send a page movement to the front view. Horizontal movement is ignored while a menu is open.

### `ui.cancel`

Close any menu, release pointer capture and clear transient actions. The current view and its focused field stay in place. Use this when the window loses input focus.

## Pan and zoom a canvas

In a picture editor, the pixel under a pointer and the rectangle highlighted on the screen need to agree. Start with a window in screen pixels and a size in source pixels. Scale by a ratio, then keep the returned canvas for the next input. The same geometry works for tiles or cells on a grid.

```rustv playground
use std ui;
use std layout as l;

fn main() -> result<unit> {
    let frame = l.Rect(4,8,80,60);
    let picture = l.Size(16,8);
    let start = ui.fit_canvas(frame,picture)?;
    let p = ui.projection(start);
    let expected = ui.Projection(frame,picture,l.Rect(4,18,80,40),l.Size(80,40),0,0,80,16,false);
    if p != expected { return err("unexpected projection"); }
    print(f"visible {p.screen.width} x {p.screen.height}");
    let (u,v) = option_ok_or(ui.canvas_hit(start,44,38),"outside")?;
    let zoom = ui.canvas_zoom(start,44,38,10,1)?;
    let cell = option_ok_or(ui.canvas_box(zoom,l.Rect(u,v,1,1)),"hidden")?;
    print(f"pixel {u},{v} begins at {cell.x},{cell.y}");

    let full = ui.canvas(frame,picture,10,1)?;
    let shifted = ui.canvas_move(full,40,10);
    let moved = ui.canvas_step(shifted,ui.key(ui.Key::Right));
    let small = ui.canvas_resize(moved,l.Rect(0,0,40,30))?;
    let centered = ui.projection(ui.canvas_center(small,0,0)?);
    print(f"origin {centered.left},{centered.top}");
    ok(())
}
```

```text
visible 80 x 40
pixel 8,4 begins at 44,38
origin 0,0
```

### `ui.canvas`

Start at the top left of a scaled image. Pass the screen window, source size, numerator and denominator. Dimensions and scale components must each be between 1 and 1,048,576. The window must have representable right and bottom edges. No image is allocated.

### `ui.fit_canvas`

Choose the largest uniform scale showing the whole source. Extra space is divided between the two sides. An odd pixel goes on the right or bottom.

### `ui.projection`

Read the window, source, scale, full scaled extent, visible screen rectangle, offsets in scaled pixels and drag state. The extent rounds up on each axis.

### `ui.Projection`

Build a description for display or comparison. Use `ui.canvas` to create the state that receives input.

### `ui.canvas_move`

Set horizontal and vertical offsets in scaled pixels. They stop at the last full view on each axis. This ends a drag.

### `ui.canvas_hit`

Map a screen coordinate to a source column and row. Pixels outside the image, including the margins, return `none()`. Each axis rounds down after applying the inverse scale.

### `ui.canvas_box`

Map a source rectangle to its visible screen pixels. Both edges round up before clipping. This can return `none()` for an invalid rectangle, an empty intersection or a source cell that occupies no screen pixel at the current scale.

### `ui.canvas_center`

Bring a source pixel to the center, limited by the edges. Reject positions outside the source.

### `ui.canvas_zoom`

Set a new scale around a screen position. The same source pixel stays under the pointer when visible at the new scale and within the scroll limits. A point outside the displayed image anchors the zoom at its center.

### `ui.canvas_resize`

Change the window while keeping the same scale and centering the previous view as far as the edges allow. Resize and zoom end any drag.

### `ui.canvas_step`

Drag from the visible image, including past the window edge. Escape cancels the drag. Move one screen pixel with an arrow or sixteen with Shift. Home and End go to opposite corners. Use [Lantern input](lantern.md#compare-two-images) or supply your own events.

## Resize two panes

Drag the divider or move it with the keyboard. Give input to the active control only. For a picture comparison, keep both images at the same location and use the pane rectangles as masks.

```rustv playground
use std ui;
use std layout as l;

fn main() -> result<unit> {
    let frame = l.Rect(10,10,206,80);
    let start = ui.split(frame,true,6,40,40,100)?;
    let held = ui.split_step(start,ui.pointer(112,30,true,true,false));
    let moved = ui.split_step(held,ui.pointer(137,30,false,false,true));
    let pane = ui.split_parts(moved);
    let expected = ui.Panes(l.Rect(10,10,125,80),l.Rect(135,10,6,80),l.Rect(141,10,75,80),false);
    if pane != expected { return err("unexpected divider"); }
    print(f"left {pane.first.width} right {pane.second.width}");
    let even = ui.split_move(moved,100);
    let wide = ui.split_resize(even,l.Rect(10,10,306,80))?;
    print(int_text(ui.split_parts(wide).first.width));
    ok(())
}
```

```text
left 125 right 75
150
```

### `ui.split`

Supply bounds, direction, divider thickness, two minimum pane sizes and the desired first pane size. Use `true` for side by side and `false` for top and bottom. The divider must leave at least one pixel for the panes and enough for both minimums. Bounds have the same limits as a canvas.

### `ui.split_parts`

Read the two panes, divider and drag state. Pane and divider rectangles partition the bounds without overlap. Either pane can collapse to zero if its minimum permits.

### `ui.Panes`

Describe the first pane, divider, second pane and drag state together. Use `ui.split` to create the control.

### `ui.split_move`

Set the first pane size in pixels, respecting both minimums. Record the new proportion and release any drag.

### `ui.split_resize`

Apply the last chosen proportion to the available space after subtracting the divider. Rounding and temporary minimums do not replace this proportion. Reject an impossible size.

### `ui.split_step`

Start a drag on the divider and track the pointer until release. Escape restores the previous proportion. The arrows along the split axis move the divider by one pixel, or sixteen with Shift. Home and End move it to its limits.

## Compose a word and undo it once

Use an input method's provisional text to preview a conversion. Only a committed conversion belongs in the form or the undo history. All positions count Unicode scalars, including the offsets supplied by the platform adapter.

```rustv playground
use std forms as f;
use std history;
use std layout as l;
use std ui;

fn main() -> result<unit> {
    let data = f.create([f.input("city", "City", "京都", 12)])?;
    let panel = ui.panel(data, [ui.control("city", l.Rect(0, 0, 132, 24))])?;
    let start = ui.select_range(ui.focus(panel, some("city"))?, 2, 0)?;
    let journal = history.start(start, 10);
    let ime = ui.preedit(ui.compose(start)?, "とうきょう", 0, 5)?;
    let (a, b) = ui.composition_span(ime);
    let shown = ui.composition_line(ime);
    print(f"{shown.value} {a}..{b}");
    let done = ui.commit_composition(start, ime, "東京")?;
    let saved = history.record(journal, done);
    print(f.value(ui.model(saved.current), "city")?);
    let back = history.undo(saved);
    print(f.value(ui.model(back.current), "city")?);
    ok(())
}
```

```text
とうきょう 0..5
東京
京都
```

### `ui.select_range`

Set the anchor and caret of a focused input, memo, integer or date. Reverse selections are allowed. Out-of-range positions, a missing editor or an active pointer capture return an error.

### `ui.compose`

Capture the current draft and selection in an enabled editor outside a drag. Keep one composition for this focus session. Drop it on cancellation, focus loss, undo or a new session.

### `ui.preedit`

Replace the entire provisional spelling and its selection. Both endpoints are relative to that spelling. The candidate can temporarily exceed the field's size. Each provisional or committed segment accepts at most 4,096 scalars and excludes line breaks and control characters.

### `ui.composition_span`

Return the half-open interval to underline in the field preview.

### `ui.composition_line`

Return a preview with the candidate substituted for the original selection. Its anchor and caret are in the preview's coordinates. The underlying form stays unchanged.

### `ui.commit_composition`

Replace the selected text with a completed conversion and collapse the selection after it. Empty text cancels. Reject excess text instead of clipping it. If the form, focus or selection differs from the original, or a pointer owns capture, discard the pending conversion. Numeric and date editors accept a draft for later validation. Retire the token after use.

## Preview a conversion in a form

An input method can send multiple provisional spellings before the
user accepts a conversion. Show those updates in the field, then
record just the accepted edit in the undo history. In this example
the draft keeps its first city until confirmation.

```rustv playground
use std forms;
use std layout;
use std ui;

fn main() -> result<unit> {
    let data = forms.create([forms.input("place", "Place", "東京", 10)])?;
    let field = ui.control("place", layout.Rect(0, 0, 150, 32));
    let base = ui.focus(ui.panel(data, [field])?, some("place"))?;
    let selected = ui.select_range(base, 2, 0)?;
    let panel = ui.panel_preedit(selected, "なら", 0, 2)?;
    let active = option_ok_or(ui.pending_composition(panel), "no preview")?;
    print(ui.composition_line(active).value);
    print(forms.value(ui.model(panel), "place")?);

    let view = ui.view_preedit(ui.view(panel, [])?, "ならし", 0, 3)?;
    let shown = ui.lines(ui.view_panel(view), "place", 12, 1)?;
    print(shown[0].value);
    let mut confirm = ui.key(ui.Key::Enter);
    confirm.committed = "奈良市";
    let saved = ui.view_step(view, confirm)?;
    print(forms.value(ui.model(ui.view_panel(saved)), "place")?);
    ok(())
}
```

```text
なら
東京
ならし
奈良市
```

### `ui.panel_preedit`

Show a candidate in the focused editor. The anchor and caret are Unicode
scalar offsets in the candidate. Both can move independently. Cancel with
`panel_preedit(panel, "", 0, 0)`. A preview changes the text returned by
`ui.lines`. The form, its validation messages and the selection returned
by `ui.selection` still describe the saved draft.

When a conversion arrives, send its text in the event's `committed` field
to `ui.step`. If Return arrives in that event, the text is accepted once
and the form stays open. An overlong conversion returns an error. While
a candidate is visible, the input method owns cursor and editing keys.
Tab, loss of focus, pointer selection and an explicit selection change
retire the preview.

### `ui.view_preedit`

Apply the same update to a view, keeping each pane's current scroll
offset. A pending conversion survives `ui.resize_form`. Use
`ui.view_step` for the completed text. Send an empty preview on
cancellation, even if the editor no longer has focus.

### `ui.pending_composition`

Get the current composition from a panel or from `ui.view_panel(view)`.
Use `ui.composition_span` to locate the provisional spelling for an
underline. The result is empty after commit or cancellation.

## Describe a panel to assistive technology

Send a platform bridge the controls in tab order. Rebuild its state when a panel changes. Hover alone produces no change. The application decides which platform events to announce.

```rustv playground
use std forms as f;
use std layout as l;
use std ui;

fn main() -> result<unit> {
    let form = f.create([f.required(f.input("name", "Name", "", 32))])?;
    let box = l.Rect(0, 0, 144, 24);
    let p = ui.panel(form, [ui.control("name", box)])?;
    let entries = ui.accessibility(p);
    let base = ui.AccessNode("name", ui.Role::Field, some(f.Kind::Input),
        "Name", "", "", true, true, false, none(), box);
    if entries[0] != base { return err("unexpected field"); }
    let next = ui.focus_issue(p)?;
    for key in ui.access_changes(p, next) { print(key); }
    let updated = ui.accessibility(next);
    if updated[0].focused && is_some(updated[0].issue) {
        print("needs attention");
    }
    ok(())
}
```

```text
name
needs attention
```

### `ui.AccessNode`

Describe one control by name, role, optional field kind, label, hint, display value, enabled, required and focused states, visible issue and bounds. Button nodes have a caption and no field kind.

### `ui.accessibility`

Read all panel controls, including disabled ones. Choices report the selected caption. An unvisited field has no visible issue. The values can include user input. Keep them inside the application's accessibility session.

### `ui.access_changes`

List added, moved or changed names in current order, then removed names in previous order. Treat a moved item as changed even if its bounds are identical.

### `ui.focus_issue`

Reveal the first invalid enabled field in declaration order and move focus there. Leave a valid panel untouched.
