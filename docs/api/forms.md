# Validate and submit a form

Define fields once with `std forms`. Edit a local draft or bind name-value pairs from a request. Keep each returned form to preserve the change. The original snapshot stays available for undo or comparison. Values are text so a draft can include an empty number, a partially typed date or another mistake a person can fix.

## Describe a booking

Supply field names separately from labels. Names are stable keys for submissions. Captions and hints can change with the UI language.

```rustv playground
use std forms as f;

fn main() -> result<unit> {
    let booking = f.create([
        f.required(f.input("artist","Name","",40)),
        f.date("date","Day","2028-02-29"),
        f.choice("room","Room","A",[("A","Studio"),("B","Hall")]),
        f.integer("people","Guests",2,1,12),
        f.slider("light","Brightness",60,10,100,5),
        f.toggle("sound","Bring speakers",false),
        f.hint(f.memo("notes","Notes","",240),"Access requirements")
    ])?;
    let count = list_len(f.fields(booking));
    let notes = option_ok_or(f.field(booking,"notes"),"missing field")?;
    print(f"{count} fields, {notes.hint}");
    print(f"ready {f.valid(booking)}");
    ok(())
}
```

```text
7 fields, Access requirements
ready false
```

### `forms.create`

Validate up to 4,096 unique fields. A name starts with an ASCII letter or underscore and continues with ASCII letters, digits, underscore or hyphen. The maximum length is 128 bytes. Labels must be nonblank. Labels, hints and choice strings exclude ASCII control characters. Required fields can start empty or unchecked. Numeric defaults must be valid.

### `forms.input`

Add a single-line text field with a limit of 1 to 262,144 Unicode scalars. Reject ASCII control characters on validation.

### `forms.memo`

Use the same length rules with tabs and newlines allowed. Convert CRLF and lone carriage returns to LF before checking length.

### `forms.date`

Accept an empty value or an exact Gregorian `YYYY-MM-DD` in years 0001 through 9999. A date has no time or time zone.

### `forms.choice`

Supply one to 4,096 pairs of stored values and captions. Values must be unique and both strings nonblank. Use an empty value for no selection.

### `forms.integer`

Make a required unsigned integer field with inclusive endpoints. Accept one to twenty decimal digits within the range of `int` and the field bounds.

### `forms.slider`

Make a required integer with a positive step. The maximum must exceed the minimum and land on a step measured from the minimum.

### `forms.toggle`

Create a checkbox with text values `"1"` for checked and `"0"` for unchecked.

### `forms.required`

Require nonblank input, a date, a choice or a checked box. Numeric fields are already required. Whitespace alone fails the text check.

### `forms.hint`

Attach a single line of help text. Render it beside the control when no error is showing.

### `forms.fields`

Read the schema in declaration order. Use `forms.value` to read current text. Committing does not change field definitions.

### `forms.field`

Look up a field by name. An unknown field gives `none()`.

### `forms.valid`

Check every enabled control including application errors, even before a user has visited the field.

## Guide the next edit

A required field can be invalid before the user reaches it. Call `touch` when focus leaves the control, then display its message. Call `submit` to show all errors together.

```rustv playground
use std forms as f;

fn main() -> result<unit> {
    let blank = f.create([f.required(f.input("name","Name","",24))])?;
    let errors = f.issues(blank);
    print(f"{errors[0].name} visible {is_some(f.message(blank,"name"))}");
    let visited = f.touch(blank,"name")?;
    print(option_unwrap_or(f.message(visited,"name"),"ready"));
    let draft = f.edit(visited,"name","Rose")?;
    let taken = f.reject(draft,"name","Already booked.")?;
    print(option_unwrap_or(f.local_issue(taken,"name")?,"Name fits the field."));
    let visible = f.submit(taken);
    print(option_unwrap_or(f.message(visible,"name"),"ready"));
    let fixed = f.edit(visible,"name","Iris")?;
    print(f"{f.value(fixed,"name")?} ready {f.valid(fixed)}");
    ok(())
}
```

```text
name visible false
Required.
Name fits the field.
Already booked.
Iris ready true
```

### `forms.issues`

Collect one error per invalid enabled field in declaration order. Built-in checks run before application rules. Use the first name to move focus.

### `forms.local_issue`

Check the current value against its field definition, including untouched or disabled fields. A valid value gives `none()` even when a rule involving another field or a server reply prevents submission. An unknown name returns an error. Use `forms.message` to decide which error to show.

### `forms.message`

Return a message only for a visited, enabled field with an error. Unknown names have no message.

### `forms.touch`

Mark one enabled field as visited. Unknown or disabled names give an error.

### `forms.edit`

Replace the draft text of an enabled field. Preserve invalid values until corrected. A value change clears all application errors because a rule can depend on several fields. Reapply those rules before saving.

### `forms.reject`

Attach a nonblank custom message and mark that field as visited. Use this for cross-field checks or an external response.

### `forms.submit`

Mark every enabled field as visited, preserving drafts and application messages. Check `valid` or extract `pairs` before accepting the result.

### `forms.value`

Get draft text for a known field, including disabled or invalid values. Unknown names give an error.

## Read a complete submission

Binding starts a full submission. Missing active fields start empty and missing checkboxes start unchecked. An applicant who omitted the number of guests must supply it again. Use individual edits for partial updates.

```rustv playground
use std forms as f;

fn main() -> result<unit> {
    let booking = f.create([
        f.integer("guests","Guests",1,1,8),
        f.toggle("sound","Speakers",true),
        f.input("note","Private note","setup",20)
    ])?;
    let public = f.enable(booking,"note",false)?;
    let form = f.bind(public,[("guests","3")])?;
    let guests = f.number(form,"guests")?;
    let sound = f.checked(form,"sound")?;
    let values = f.pairs(form)?;
    print(f"{guests} guests, sound {sound}");
    print(f"note enabled {f.enabled(form,"note")}, {list_len(values)} pair");
    ok(())
}
```

```text
3 guests, sound false
note enabled false, 1 pair
```

### `forms.enable`

Enable or disable a known control. A state change clears its visited flag and all custom errors. Disabled controls keep their drafts and skip validation and submission.

### `forms.enabled`

Return true for a known active field.

### `forms.bind`

Apply a complete list of pairs and show all validation messages. Unknown, disabled or duplicate names are errors. Invalid values remain visible in the returned form. Apply application rules after binding.

### `forms.number`

Read an integer or slider after checking its syntax, range and step. Check the full form for application errors.

### `forms.checked`

Decode a checkbox draft. The only valid strings are `"1"` and `"0"`. A required unchecked box reads as false and fails submission.

### `forms.pairs`

Produce validated pairs in field order, skipping disabled controls and unchecked boxes. A validation error stops export. Encode each string for the transport you are using.

## Save a new reset point

Commit a valid draft after a successful save. A later reset restores those values even if the schema started with different defaults.

```rustv playground
use std forms as f;

fn main() -> result<unit> {
    let form = f.create([f.input("city","City","Oslo",40)])?;
    let draft = f.edit(form,"city","Dakar")?;
    print(f"changed {f.changes(draft)[0]}");
    let saved = f.commit(draft)?;
    let again = f.reset(f.edit(saved,"city","Kyoto")?);
    print(f"{f.value(again,"city")?} dirty {f.dirty(again)}");
    ok(())
}
```

```text
changed city
Dakar dirty false
```

### `forms.changes`

List all field names whose drafts differ from their saved values in declaration order. This includes disabled drafts.

### `forms.commit`

Require a valid form and remember all current values as the new reset point. Clear visits and custom messages.

### `forms.reset`

Restore the last saved values, initially the schema defaults. Keep enabled states. Clear visits and custom messages.

### `forms.dirty`

Compare draft and saved values. Moving focus or changing a message alone leaves the result unchanged.

## Validate related fields and ignore late replies

Use one review per open form. Check the date range before asking a server about availability. Keep the latest returned review whenever the draft changes. Replies can arrive in either order.

```rustv playground
use std forms as f;

fn main() -> result<unit> {
    let room = f.create([
        f.required(f.date("in", "Arrival", "2028-02-28")),
        f.required(f.date("out", "Departure", "2028-03-01"))
    ])?;
    let range = f.Rule("in", f.Relation::Before, "out", "Leave after arrival");
    let first = f.review(f.apply_rules(room, [range])?);
    let old = option_ok_or(f.ticket(first), "invalid range")?;
    let edited = f.edit(room, "in", "2028-02-29")?;
    let draft = f.apply_rules(edited, [range])?;
    let next = f.recheck(first, draft)?;
    let now = option_ok_or(f.ticket(next), "invalid edit")?;
    let saved = f.resolve(next, now, [])?;
    let last = f.resolve(saved, old, [f.Issue("in", "Full")])?;
    if f.approved(last, draft) {
        print(f.value(f.reviewed(last), "in")?);
    }
    ok(())
}
```

```text
2028-02-29
```

### `forms.Issue`

Pair a field name with a validation message for `forms.resolve`. The constructor stores both strings verbatim. The receiving review checks each pair before updating the form.

### `forms.Rule`

Give the first field, relation, second field and a message for the second field. `Equal` and `Different` compare exact draft text, including empty strings. `Before` means strictly less and `AtMost` allows equality. These last two compare pairs of dates or pairs of unsigned numeric fields, including sliders. Empty optional dates skip the ordered comparison.

### `forms.apply_rules`

Apply up to 4,096 rules after a change. Both names must exist and differ. A disabled field or an existing error skips that comparison. The first failed rule for each destination wins. Invalid field combinations or messages fail the operation. Use a fresh draft to change the rule set. A value change clears earlier application errors.

### `forms.review`

Start an independent sequence. Only locally valid forms can request review. Keep sequences for different editors separate.

### `forms.recheck`

Replace the snapshot after each edit or retry, even if a value returns to its earlier spelling. This invalidates the previous ticket. An exhausted sequence returns an error.

### `forms.ticket`

Return the local sequence number while a request is outstanding. Carry it with the request and use the same editor when delivering the reply. Authorize the operation on the server independently.

### `forms.resolve`

Complete a pending ticket once. An older or duplicate reply has no effect. An empty list approves the draft. Otherwise supply at most one issue per enabled field with a nonblank single-line message of at most 4,096 UTF-8 bytes. An invalid reply fails as a whole. Escape messages before inserting them into HTML.

### `forms.reviewed`

Read the form with any returned issues. Use `ui.replace` to refresh an existing panel.

### `forms.approved`

Return true only for a successful completed review and the same form snapshot, including visited and enabled fields. Recheck after changing the form. Validate again in the transaction that writes the booking.

## Design a reusable form

[Form Studio](../toolchain.md#build-a-form-visually) uses this model to save a layout independently of the code that handles a successful submission.

Save the form definition separately from the values a visitor types. Start each
request with the same design. A change to a label or the field order does not
require editing the request handler.

```rustv playground
use std forms as f;

fn main() -> result<unit> {
    let rooms = f.choice("room","Room","hall",[("hall","Hall"),("deck","Deck")]);
    let draft = f.design("Book a room","Reserve",[
        rooms,f.required(f.date("from","Arrival","")),
        f.required(f.date("to","Check out",""))
    ],[])?;
    let dates = f.Rule("from",f.Relation::Before,"to","Choose a later day");
    let checked = f.with_rules(draft,[dates])?;
    let first = f.move_field(checked,"room",2)?;
    let more = f.insert_field(first,0,f.input("guest","Guest","",48))?;
    let final_plan = f.replace_field(more,"to",f.required(f.date("until","Departure","")))?;
    let stored = f.encode_design(final_plan)?;
    let opened = f.decode_design(stored)?;
    let (title,caption) = f.headings(opened);
    print(title + " / " + caption);
    print(f.rules(opened)[0].second);
    let form = f.instantiate(f.remove_field(opened,"room")?);
    print(f.fields(form)[0].name);
    let attempt = f.bind_design(opened,[("guest","Mika"),("room","deck"),
        ("from","2032-05-08"),("until","2032-05-07")])?;
    print(option_unwrap_or(f.message(attempt,"until"),"Ready"));
    ok(())
}
```

```text
Book a room / Reserve
until
guest
Choose a later day
```

### `forms.design`

Validate a title, submit label, ordered field definitions and cross-field rules.
Each heading must fit on a single nonblank line of at most 4,096 UTF-8 bytes.
The [design](../api-types.md#formsdesign) can start with no fields. A required
control may have an empty initial value. Rules must refer to compatible fields
even when the initial form already has an error.

### `forms.headings`

Return the title and submit label in a pair.

### `forms.instantiate`

Make a fresh form with the design's defaults. Use `forms.fields` to inspect the
ordered schema. Edits, visits, rejected values and disabled controls stay in the
draft. To change a default, replace its field in the design.

### `forms.rules`

Return the cross-field rules in evaluation order. If two fail for the same
destination, the first applicable message takes precedence.

### `forms.with_rules`

Replace the complete rule list. Validate the field names, kinds and messages
before returning the new design. To remove all rules, pass `[]`.

### `forms.insert_field`

Insert a field before the zero-based position. The field count appends a field.
Reject a larger position, a duplicate name or more than 4,096 fields.

### `forms.move_field`

Move the named field to its final zero-based index. The destination must be
smaller than the field count. Other fields keep their relative order.

### `forms.replace_field`

Change a definition in place in the order. A rename updates both source and
destination names in all the rules. Changing a date to a checkbox, for example,
fails if an ordering rule still refers to it. Update any application logic
that refers to the old key separately.

### `forms.remove_field`

Return the design without the named field. Removing a field referenced by any
rule fails. Remove or redirect those rules first with `forms.with_rules`.

### `forms.bind_design`

Bind a complete list of name-value pairs to a fresh form and apply the stored
rules. Unknown or repeated names return errors. Missing values, invalid dates
and rule violations stay on the returned draft. Check `forms.valid` or use
`forms.pairs` before acting on the submission.

### `forms.encode_design`

Write a UTF-8 definition. The header holds the version,
field and rule counts, title and submit label. Each field row includes its
choice count and precedes its choice rows. Rules follow the fields. A single
page keeps the original version-one format. A paged design uses version
two, adds a break count at the end of the header and appends one `page`
row per break with its zero-based field index. Rows use tabs
between columns and LF after each row. String columns use [RustV string
literals](source.md#read-and-generate-literals), so a newline inside a memo occupies two
escaped characters. Keep defaults suitable for distribution. Anyone with
the file can read them.

### `forms.decode_design`

Read a version-one or version-two definition with LF or CRLF line endings. Both directions
limit the file to 1 MiB and 65,536 rows. A design can contain up to 4,096
fields and 4,096 rules, with at most 4,096 choices per field. The reader
checks all counts, rejects unknown kinds, relations and trailing rows, and
checks the field defaults, rule references and page boundaries. It treats strings as data.

## Split a form into steps

Put the break before the first field on the next page. Use the same
[design](#design-a-reusable-form) on desktop and web. This booking asks
for a name before showing the dates. The first date can be empty until
the second page.

```rustv playground
use std forms as f;

fn main() -> result<unit> {
    let booking = f.design("Visit","Confirm",[
        f.required(f.input("guest","Name","",48)),
        f.required(f.date("start","Arrival","")),
        f.required(f.date("end","Departure",""))
    ],[f.Rule("start",f.Relation::Before,"end","Pick a later day")])?;
    let plan = f.with_page_breaks(booking,[1])?;
    let position = f.page_breaks(plan)[0];
    print(f.fields(f.instantiate(plan))[position].label);
    let draft = f.edit(f.instantiate(plan),"guest","Aiko")?;
    let next = f.advance_page(plan,draft,0,false)?;
    let (begin,limit) = f.page_range(plan,next.page)?;
    print(f"Step {next.page + 1} of {f.page_count(plan)}");
    if f.page_for(plan,"end")? == next.page {
        print(f.fields(next.data)[limit - 1].label);
    }
    print(int_text(limit - begin) + " dates");
    let posted = f.bind_page(plan,[("@page","1"),("@keep.guest","Aiko"),
        ("start","2032-05-08"),("end","2032-05-09")])?;
    if posted.complete { print(f.value(posted.data,"guest")?); }
    ok(())
}
```

```text
Arrival
Step 2 of 2
Departure
2 dates
Aiko
```

### `forms.with_page_breaks`

Replace the entire list of page starts after the first. Positions count from
zero. For six fields, `[2,5]` puts two on the first page, three on the next
and one on the last. Each position must exceed the previous one and precede
the field count. The first page always starts at zero. Pass `[]` to join all
the pages.

### `forms.page_breaks`

Read those positions in order. Inserting before an existing field puts the
new field on the same page. Appending extends the final page. Moving a
field preserves page sizes and can change which fields appear together.
Removing the last field of a page removes that page. Replacing or renaming a
field keeps its page.

### `forms.page_count`

Count the pages, including the first. An empty design has one page.

### `forms.page_range`

Return the first index and exclusive end of a zero-based page. Use the pair
as the bounds of a loop over `forms.fields`. An unknown page returns an error.

### `forms.page_for`

Look up a field by key and return its zero-based page. Unknown keys return
an error.

### `forms.advance_page`

Pass the design, current form, zero-based page and a Back flag. Keep the
returned [step](../api-types.md#formspagestep) as your new state. With
`true`, return to the preceding page, retaining even invalid edits. Going
back from the first page is an error. With `false`, check the enabled
fields on this page against their field definitions. At the last step,
check all enabled fields and apply the design's rules. A failure selects
the page containing the first invalid field in declaration order.

Use `step.invalid` to focus the field, `step.data` to display messages and
`step.page` for the next render. Only act on a booking when `step.complete`
is true. A different field schema or out-of-range page returns an error.
The [desktop view](ui.md#open-a-saved-form) handles these transitions for you.

### `forms.bind_page`

Read a decoded POST from [`html.form_page`](html.md#publish-a-form).
Pass the original ordered name-value pairs so duplicate fields can be
detected. A single-page form submits the field names directly. With
multiple pages, `@page` holds the current zero-based decimal index and
`@keep.key` carries each field outside the current page. Only the Back
button sends `@back=1`. An omitted visible checkbox becomes unchecked.
Unknown, repeated or misplaced fields and missing retained values return
an error. Invalid field values stay in the returned draft for correction.

All posted values, including the page index and hidden inputs, come from
the browser. Recheck permissions, prices and availability in the application.
Use server-side state with `forms.advance_page` when answers are sensitive
or the order of steps is significant.

## Recover unfinished edits

Keep a draft per record. In this example the original title changes in
two windows. The first window restores its undo history, compares both
titles, then keeps its own title and the other window's new print count.
Try changing `true` to `false` in the decision.

```rustv playground
use std forms as f;

fn main() -> result<unit> {
    let base = f.create([f.input("title","Print","Tide",24),
        f.integer("copies","Copies",1,1,99)])?;
    let blank = f.start_draft(base,"orders/7/v1",8)?;
    let named = f.draft_edit(blank,"title","Ferry")?;
    let editing = f.draft_edit(named,"copies","")?;
    let saved_text = f.encode_draft(f.undo(editing))?;

    let other = f.edit(base,"title","Harbour")?;
    let latest = f.commit(f.edit(other,"copies","4")?)?;
    let recovered = f.restore_draft(latest,"orders/7/v1",saved_text)?;
    let (past,future) = f.history_size(recovered);
    print(f"Undo {past}, redo {future}");
    let retry = f.draft_form(f.redo(recovered));
    print(if f.valid(retry) { "Ready" } else { "Finish the number" });

    let issues = f.draft_conflicts(recovered,latest)?;
    for item in issues { print(item.local + " or " + item.current); }
    let choices = [for item in issues { (item,true) }];
    let merged = f.merge_draft(recovered,latest,choices)?;
    let order = f.commit(merged)?;
    print(f.value(order,"title")? + " x " + f.value(order,"copies")?);
    ok(())
}
```

```text
Undo 1, redo 1
Finish the number
Ferry or Harbour
Ferry x 4
```

[Print Studio](../../examples/lantern/print_studio.rv) connects these calls
to a panel and a [versioned local save](storage.md#save-only-if-the-record-is-current).
The journal is plain text. It can include earlier values that someone
deleted. Keep secrets out of forms that persist history. Use a different
scope for each record and change it for incompatible schema revisions.

### `forms.start_draft`

Begin with the pristine result of `create`, `reset` or `commit`. The scope
is a single line of 1 to 256 UTF-8 bytes. Use a history limit from 1 to
256 edits. A scope helps catch mistakes when reopening records. Check
permission to edit the record separately.

### `forms.draft_edit`

Set an enabled field by name. Invalid inputs remain editable. The raw value
can use up to 1 MiB. Repeating the normalized value preserves redo. A
different value drops the redo steps. Past the limit, the oldest change
remains in the form and can no longer be undone.

### `forms.draft_form`

Read a snapshot for rendering or validation. The snapshot's reset point
is the draft's baseline. Reconcile it with the latest accepted form before
using it as a submission.

### `forms.history_size`

Read the number of undo and redo steps, in that order. Disable an action
when its count reaches zero.

### `forms.undo`

Step back across one field edit. At the oldest retained value, return the
same draft.

### `forms.redo`

Apply the next undone edit. At the newest value, return the same draft.

### `forms.encode_draft`

Write the scope, cursor, changed values, their originals and up to 256
history steps. Controls that are unchanged and have no history are omitted.
The entire encoded document has a 1 MiB limit, including escapes and row
separators. A storage provider can have a smaller limit. Keep the previous
recovery copy when a write fails.

### `forms.restore_draft`

Supply the current clean form, the expected scope and the complete saved
text including its final newline. The reader checks counts and quoted
values, maps controls by name and rejects missing, duplicate, disabled
or mistyped controls. New and untouched fields come from the current
form. It preserves unfinished inputs. Validation messages, prior authorizations
and conflict decisions are never restored.

### `forms.draft_conflicts`

Compare the draft with a fresh clean form with the same schema and enabled
controls. The result lists fields in declaration order where both sides
changed the original to different values.

### `forms.merge_draft`

Pass each displayed conflict back in order with `true` for the local
value or `false` for the current saved one. An empty list is enough when
there are no conflicts. The call checks the decisions against the current
values. If they are stale, compare again. The returned form is uncommitted
and resets to the latest saved values. Reapply application rules and check
the storage version when publishing.
