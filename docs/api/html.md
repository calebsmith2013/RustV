# Compose HTML pages and forms

Use `std html` to assemble a page from text, checked elements, local links and [form fields](forms.md). A `Markup` fragment keeps already escaped children separate from user input. Render the finished fragment once, or pass it to [http.html_reply](http.md#dispatch-a-request).

## Combine text with markup

Build the heading and link separately. The enclosing fragment preserves both tags and the literal characters inside them.

```rustv playground
use std html as h;

fn main() -> result<unit> {
    let name = h.plain("Sue & Cal");
    let title = h.element("h1",[("class","title")],[name])?;
    let story = h.block("p","2 < 3")?;
    let next = h.link("/posts?page=2&sort=day","More")?;
    let fragment = h.join([title,story,next]);
    print(h.render(fragment));
    print(h.escape("<em>"));
    ok(())
}
```

```text
<h1 class="title">Sue &amp; Cal</h1><p>2 &lt; 3</p><a href="/posts?page=2&amp;sort=day">More</a>
&lt;em&gt;
```

### `html.plain`

Make a text node. Passing a string that contains tags or entities displays them literally.

### `html.escape`

Return escaped text for HTML text nodes and quoted attribute values. Escape both quotes, angle brackets and ampersands. Replace a null with an encoded replacement character. JavaScript, CSS and URL contexts have different rules.

### `html.element`

Build a structural or text element such as `main`, `article`, `p`, `h1`, `em`, `ul` or `table`. Use lowercase tag names. Attribute names are case insensitive. Supported names are `id`, `class`, `role`, `title`, `lang`, `dir`, `scope`, `datetime`, `tabindex`, `aria-*` and `data-*`. Unsupported or repeated attributes return an error. Choose the structure and attributes in your program and supply user content as text. The builder leaves nesting and document-wide ID uniqueness to the caller.

### `html.block`

Wrap plain text in one supported element without attributes.

### `html.join`

Concatenate fragments in order without separators.

### `html.render`

Return the fragment's serialized HTML as text.

### `html.link`

Link to a local path and display a plain caption. All URLs in this module use an absolute [site path](webapp.md#match-a-path-and-build-a-link), an optional encoded query, and no fragment. Escape spaces with `%20`. The builder rejects network paths beginning with `//` and external origins.

## Publish a form

Give the form an ID and a local action path. Submitting the empty field marks it invalid and connects the error to the control.

```rustv playground
use std forms as f;
use std html as h;

fn main() -> result<unit> {
    let model = f.create([f.required(f.input("title","Title","",30))])?;
    let editor = h.form(f.submit(model),"book","/save","Save")?;
    let cover = h.image("/cover.png","A pine forest",300,400)?;
    let doc = h.page("en","Notebook",[cover,editor],some("/base.css"))?;
    let ready = text_contains(h.render(doc),"aria-invalid");
    print(f"correction requested {ready}");
    let field = h.field(model,"title","draft")?;
    print(h.render(field));
    let basic = f.design("Notebook","Save",[
        f.input("title","Title","",30),f.memo("notes","Notes","",600)
    ],[])?;
    let plan = f.with_page_breaks(basic,[1])?;
    let step = h.form_page(plan,f.instantiate(plan),0,"notes","/save")?;
    let first = text_contains(h.render(step),"Step 1 of 2");
    print(f"first page {first}");
    ok(())
}
```

```text
correction requested true
<div class="field"><label for="draft-field-title">Title <span aria-hidden="true">*</span></label><input type="text" id="draft-field-title" name="title" required value=""></div>
first page true
```

### `html.page`

Return a complete UTF-8 document with a language tag, escaped title, device-width viewport, optional local stylesheet and the supplied body fragments.

### `html.image`

Embed a local image with alternative text and positive width and height.

### `html.field`

Build a labeled input, textarea, number, range, checkbox, date or select control. A prefix and the field name connect labels, hints and errors to their controls. Each control reflects the draft, required state and enabled state. Invalid dates and numbers use a text box during correction, even before showing the error. A well-formed date or number keeps its picker or numeric control when another field or a server reply causes the error. Numeric ranges above the Web's safe integer limit also use a text box to preserve the exact decimal value.

### `html.form`

Generate a URL-encoded POST form with the specified ID, local action and submit caption. Fields appear in declaration order. Choose different IDs for multiple forms on a page. Use [http.form](http.md#dispatch-a-request) to validate the submitted data on the server.

### `html.form_page`

Render one [step of a form](forms.md#split-a-form-into-steps). Pass the
design, its current draft, a zero-based page, a form ID and a local POST
path. Use `forms.instantiate(plan)` and page zero to begin. All controls
must be enabled and the schema must match the design.

A single page gives the same output as `html.form`. Multiple pages show
the step number, render the current controls and keep every other draft
value in an escaped hidden input. Enter activates Continue or the final
submit action. Back allows an incomplete draft. Decode the submitted pairs
with [`forms.bind_page`](forms.md#split-a-form-into-steps) and render the returned
page and data until the submission completes. Anyone using the browser
can read or change hidden values. Keep private data on the server.

## Upload files and plot readings

Use a file control inside a multipart form. Parse the submitted bytes with [multipart](multipart.md) and draw a small chart from the validated data.

```rustv playground
use std html as h;

fn main() -> result<unit> {
    let choose = h.file_input("pick","files","Readings",[".csv","text/csv"],true,true)?;
    let form = h.upload_form("upload","/plot",[choose],"Compare")?;
    let chart = h.sparkline("Wind & rain",[1f64,3f64,2f64],120,42)?;
    if text_contains(h.render(form),"multipart/form-data") { print("file form"); }
    if text_contains(h.render(chart),"Wind &amp; rain") { print("labelled chart"); }
    ok(())
}
```

```text
file form
labelled chart
```

### `html.file_input`

Make a labelled file picker. The two flags enable multiple selection and make a selection required. Supply up to 64 distinct file extensions or media types, or pass `list<text>()` to omit the filter. Always validate the files on the server.

### `html.upload_form`

Compose a local multipart POST form from an ID, an action, control fragments and a submit label. Combine file controls with `html.field`. Nested forms fail.

### `html.sparkline`

Draw a line and the area beneath it in inline SVG. Supply a nonempty accessible label, 2 to 4,096 finite samples and width and height from 12 through 16,384. The chart uses the current text color. Samples are equally spaced. A constant series runs along the center line.

## Show progress as data arrives

Send the opening part of a page, then render each fragment as it becomes available. Close the document with the second part. For HTTP delivery, each piece can be a chunk from [http.serve_streams](http.md#stream-a-response).

```rustv playground
use std html as h;

fn main() -> result<unit> {
    let (start,end) = h.page_parts("en","Lab & garden",none())?;
    let progress = h.progress("Samples",some(3),8)?;
    let gauge = h.meter("Celsius",15f64,-10f64,40f64)?;
    let whole = start+h.render(progress)+h.render(gauge)+end;
    let page = h.page("en","Lab & garden",[progress,gauge],none())?;
    if whole == h.render(page) { print("same page"); }
    ok(())
}
```

```text
same page
```

### `html.page_parts`

Return a document prefix through the opening body tag and a suffix that closes the body and HTML. The language, title and optional local stylesheet use the same checks and escaping as `html.page`. Send rendered markup or escaped text between them.

### `html.progress`

Label a progress bar with the number of completed items and a maximum from 1 through 9,007,199,254,740,991. Omit the count with `none()` for work with unknown progress. A value above the maximum fails.

### `html.meter`

Label a gauge with a finite value, minimum and maximum. The minimum must be less than the maximum. Values at either boundary are allowed. The numeric text is also available as a fallback.

## Play a recording

Use native browser controls for audio and video. Give both players a visible caption or heading on the page and an accessible name. Provide a separate download link so a listener can keep the file. These examples generate markup without fetching the media.

```rustv playground
use std html as h;

fn main() -> result<unit> {
    let sound = h.audio("/mix.wav","Rain & wind")?;
    let track = h.Captions("en","English","/notes.vtt",true);
    let video = h.video("/walk.webm","River walk",640,360,some("/cover.png"),[track])?;
    let keep = h.download("/mix.wav","Save WAV")?;
    print(h.render(sound));
    print(h.render(video));
    print(h.render(keep));
    ok(())
}
```

```text
<audio src="/mix.wav" controls preload="metadata" aria-label="Rain &amp; wind"><a href="/mix.wav">Rain &amp; wind</a></audio>
<video src="/walk.webm" controls preload="metadata" aria-label="River walk" playsinline width="640" height="360" poster="/cover.png"><track kind="captions" src="/notes.vtt" srclang="en" label="English" default><a href="/walk.webm">River walk</a></video>
<a href="/mix.wav" download>Save WAV</a>
```

### `html.audio`

Build an [audio player](https://html.spec.whatwg.org/multipage/media.html#the-audio-element) with controls, a metadata preload hint and a fallback link. Use a site-local address and a nonblank label. The browser chooses when to load the media. Playback starts under user control.

### `html.video`

Build a video player with controls, inline playback, positive width and height, an optional poster image and up to 64 WebVTT caption tracks. Pass an empty list for a silent clip with no captions. Use local paths for the media, poster and tracks. Supply a nonblank accessible label.

### `html.Captions`

Describe a [caption track](https://html.spec.whatwg.org/multipage/media.html#the-track-element) with its language tag, nonblank label, local WebVTT URL and default selection. Choose at most one default. The language and trimmed label must be unique together. Language comparisons ignore ASCII case.

The helper accepts language codes of two to eight ASCII letters, optionally followed by hyphen-separated subtags of one to eight ASCII letters or digits. The entire tag may use up to 128 bytes. Choose a registered language yourself and serve captions as `text/vtt`.

### `html.download`

Make a local link with a [download hint](https://html.spec.whatwg.org/multipage/links.html#attr-hyperlink-download) and a nonblank caption. The browser and server determine the saved file name.

## Draw a waveform

Measure one vertical bar per group of samples. Use the same scale for each recording so quiet and loud passages can be compared. This example checks the two waveform bars inside the SVG.

```rustv playground
use std html;
use std pcm;
use std text;

fn main() -> result<unit> {
    let music = [1.0,-1.0,0.0,0.0,0.5,0.5,-0.5,0.5];
    let levels = pcm.levels(music,2,2)?;
    let svg = html.waveform("Two beats",levels,240,48)?;
    let bars = text.find(html.render(svg),"M2 0V2000M6 500V1500");
    if is_some(bars) { print("Two bars"); }
    ok(())
}
```

```text
Two bars
```

### `html.waveform`

Render 1 to 4,096 [PCM level columns](pcm.md#measure-short-peaks) in an SVG with a nonblank accessible label, a center line and one vertical min/max stroke per column. Set the width and height to 12 through 16,384. The graph uses `currentColor` and fills the supplied dimensions. The visible range runs from −1 to +1. Larger peaks remain in the measurement and are clipped only in the picture.
