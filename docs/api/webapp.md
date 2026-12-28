# Route requests and decode form data

Use `std webapp` to handle request data without opening a socket. The same code runs in a native server, a synchronous module and a browser. The [HTTP server](http.md#dispatch-a-request) connects this module to actual connections. [HTML](html.md) renders the same [forms](forms.md) as a Lantern panel.

## Match a path and build a link

A literal segment wins over a named capture, which wins over a tail. Given both `/post/new` and `/post/:id`, a request for `/post/new` always asks for the literal route, even when its method differs. Register routes once and reuse the table.

```rustv playground
use std webapp as w;

fn main() -> result<unit> {
    let routes = w.router([
        w.Route("read","GET","/post/:id"),
        w.Route("write","POST","/post/:id"),
        w.Route("new","GET","/post/new"),
        w.Route("assets","GET","/files/*path")
    ])?;
    let path = "/post/winter%20sun";
    print(text_join(w.segments(path)?," / "));
    let hit = w.dispatch(routes,"HEAD",path)?;
    print(hit.name + " " + w.parameter(hit,"id")?);
    print(w.build_path(routes,hit.name,hit.params)?);
    print(text_join(hit.allowed,", "));
    let files = w.dispatch(routes,"GET","/files/red/fox.png")?;
    print(w.parameter(files,"path")?);
    ok(())
}
```

```text
post / winter sun
read winter sun
/post/winter%20sun
GET, HEAD, OPTIONS, POST
red/fox.png
```

### `webapp.Route`

Declare a name, method and pattern. Names and captures start with an ASCII letter or underscore, followed by letters, digits, underscores or hyphens, up to 128 bytes. A method contains 1 to 32 uppercase ASCII letters, digits or hyphens.

### `webapp.router`

Check up to 4,096 declarations. Start each pattern with `/`. Write `:name` for one segment and a final `*name` for zero or more segments. Percent-encode literal leading colons or stars. Repeated route names, repeated captures and indistinguishable patterns for a method are errors. An exact end takes priority over an empty tail.

### `webapp.segments`

Split an absolute path before decoding each segment once. The root gives an empty list. Reject queries, fragments, empty segments, dot segments, encoded separators, backslashes, ASCII controls, malformed escapes and invalid UTF-8. The encoded path can contain up to 8,192 bytes and 128 segments. A plus sign stays a plus sign.

### `webapp.dispatch`

Look up a method and path without its query string. An invalid path or method is an error. Otherwise inspect `status`. A successful match has `Found`, a route name and decoded parameters. The other outcomes are `NotFound`, `MethodNotAllowed` and `Options`. A GET route supplies a HEAD fallback. Explicit HEAD and OPTIONS routes win over these defaults. The sorted `allowed` list includes the defaults.

### `webapp.parameter`

Return a decoded capture or an error for an unknown name. A tail joins decoded segments with slashes.

### `webapp.build_path`

Generate an escaped path from a name and parameter map. Supply exactly the expected keys. A slash can separate tail segments. Building a path reserved for a different route returns an error.

## Keep repeated query values

Query strings omit the leading question mark. Each pair preserves its position, including repeated keys. The [form encoding rules](https://url.spec.whatwg.org/#urlencoded-parsing) use a plus for a space. This decoder also rejects malformed escapes and invalid UTF-8.

```rustv playground
use std webapp as w;
use std forms as f;

fn main() -> result<unit> {
    let pairs = w.query("tag=sun&tag=sea&title=A+%2B+B")?;
    print(text_join(w.values(pairs,"tag")," / "));
    print(option_unwrap_or(w.single(pairs,"title")?,""));
    print(w.encode_query(pairs)?);
    let order = f.create([f.input("name","Name","",40), f.toggle("rush","Rush",true)])?;
    let sent = w.bind_form(order,"name=Jo+Lee")?;
    print(w.encode_form(sent)?);
    ok(())
}
```

```text
sun / sea
A + B
tag=sun&tag=sea&title=A+%2B+B
name=Jo+Lee
```

### `webapp.query`

Decode up to 1 MiB and 4,096 pairs. Ignore empty entries between ampersands. A key without an equals sign has an empty value.

### `webapp.values`

Collect every value associated with a key in order.

### `webapp.single`

Return `none()` when absent and `some(value)` for one occurrence. A duplicate gives an error.

### `webapp.encode_query`

Encode ordered pairs for a query or a UTF-8 URL-encoded form body. Apply the same size and count limits as `query`.

### `webapp.bind_form`

Decode a body and [bind](forms.md#read-a-complete-submission) the fields. Reject unknown, duplicate or disabled fields. A well-formed submission can still need corrections. Check `forms.valid` before committing.

### `webapp.encode_form`

Encode a valid form in declaration order, omitting disabled fields and unchecked boxes.

## Choose a representation

Use media ranges to choose a format, then check whether a client already has that representation or only needs part of it.

Header readers accept up to 8,192 bytes, including surrounding whitespace. Only spaces and horizontal tabs count as optional whitespace. Remove the line ending before passing a field value. Whitespace inside a quoted media parameter is part of its value.

```rustv playground
use std webapp as w;

fn main() -> result<unit> {
    let offers = ["text/html","application/json"];
    let chosen = w.negotiate("text/*;q=0.3, application/json",offers)?;
    print(option_unwrap_or(chosen,"unavailable"));
    let coding = w.negotiate_encoding(some("gzip, identity;q=0.2"),["identity","gzip"])?;
    print(option_unwrap_or(coding,"unavailable"));
    print(w.content_type("TEXT/plain; charset=UTF-8")?);
    let part = w.byte_range("bytes=-3",10);
    print(f"{part.start}..{part.end}");
    print(if w.etag_matches("W/\"a\"","\"a\"",false) { "cached" } else { "send" });
    ok(())
}
```

```text
application/json
gzip
text/plain
7..10
cached
```

### `webapp.content_type`

Read a concrete media type and subtype, lowercased. The optional charset must be UTF-8. Other parameters are outside this text reader.

### `webapp.negotiate`

Select a server offer using an Accept header. Use concrete types, `type/*` or `*/*` with optional `q` weights from zero to one with at most three fractional digits. Match media parameters such as `format=flowed` on the offer. Quoted values can contain separators. Charset comparisons ignore case. The [most specific matching range](https://www.rfc-editor.org/rfc/rfc9110.html#section-12.5.1) sets an offer's weight. Break ties between offers in server order. An empty header accepts all. Zero weights exclude offers. Return `none()` if none qualify. Accept up to 256 ranges and 256 offers.

### `webapp.byte_range`

Parse a [single byte range](https://www.rfc-editor.org/rfc/rfc9110.html#section-14.1.2) against a representation length. The result uses an exclusive `end`. A valid range outside a nonempty representation is `Unsatisfiable`. Serve the entire representation for empty data, multiple ranges, unknown units or malformed syntax.

### `webapp.etag_matches`

Compare a list of entity tags with a single quoted tag. Set `strong` to reject matches involving weak tags. A wildcard matches an existing representation. Invalid input gives `false`.

## Choose a content coding

Check an absent field, an empty value, a preference and a request that excludes every offer.

```rustv playground
use std webapp as w;

fn main() -> result<unit> {
    let available = ["gzip", "br", "identity"];
    for header in [none(), some(""), some("br, gzip;q=0.2"), some("*;q=0")] {
        let choice = w.negotiate_encoding(header,available)?;
        print(option_unwrap_or(choice,"declined"));
    }
    ok(())
}
```

```text
gzip
identity
br
declined
```

### `webapp.negotiate_encoding`

Choose a representation from an [Accept-Encoding field](https://www.rfc-editor.org/rfc/rfc9110.html#section-12.5.3).
List the available codings in server preference order. Include `identity`
when the original bytes are available. The result preserves the spelling
of the selected offer.

An absent field (`none()`) permits any coding. An empty field permits only
the original bytes. An explicit weight takes precedence over `*`. Zero
excludes an offer. An implicit `identity` is the fallback unless `*;q=0`
excludes it. The highest positive weight wins, with ties in server order.
A valid request with no acceptable offer returns `ok(none())`.

Names are ASCII tokens of up to 128 bytes. Comparisons ignore case and
recognize `x-gzip` and `x-compress` as aliases. The field can contain up
to 8,192 bytes and 256 comma-separated items including empty ones. List
at most 256 distinct offers. An invalid weight, conflicting duplicate,
wildcard offer or malformed name returns an error.

The [HTTP server](http.md#serve-precompressed-content) can select the
bytes and handle conditional requests for you.

## Share a typed endpoint with a client

Describe a request once, build a client request and pass it through the same decoder that the server uses. [The HTTP helpers](http.md#connect-a-service) handle the network boundary in the full SDK.

```rustv playground
use std webapp as w;

fn main() -> result<unit> {
    let route = w.Route("reserve", "POST", "/rooms/:id");
    let api = w.service([w.Endpoint(route, [
        w.Param("id", w.Location::Path, w.Format::Unsigned, true, 1, 100),
        w.Param("notify", w.Location::Query, w.Format::Boolean, false, 0, 1),
        w.Param("name", w.Location::Form, w.Format::String, true, 1, 50)
    ], 512)])?;
    let args = w.Arguments(map["name" => "Lee + Kay"], map["id" => 7],
        map["notify" => true]);
    let sent = w.client(api, "reserve", args)?;
    print(sent.path + "?" + sent.query);
    print(sent.body);
    let found = w.dispatch(w.routes(api), sent.method, sent.path)?;
    let read = w.receive(api, sent)?;
    if read != w.Call(found.name, args) { return err("round trip"); }
    let bad = w.Request("POST", sent.path, "notify=true&notify=false", sent.media, sent.body);
    if is_err(w.receive(api, bad)) && is_err(w.client(api, "reserve", w.arguments())) {
        print("rejected");
    }
    let spec = w.openapi(api, "Rooms", "1")?;
    if text_contains(spec, "/rooms/{id}") { print("documented"); }
    ok(())
}
```

```text
/rooms/7?notify=true
name=Lee+%2B+Kay
rejected
documented
```

### `webapp.Param`

Declare a name, location (`Path`, `Query`, `Form` or `Json`), format, required flag and inclusive limits. `String` limits count Unicode scalars up to 262,144. Use a positive minimum for a path string. `Unsigned` uses canonical unsigned decimal, including zero when permitted. `Boolean` requires bounds `0` and `1` and accepts only `true` or `false`.

### `webapp.Endpoint`

Pair a named route with up to 64 distinct parameters and a body limit in bytes. Set the limit to zero for a bodyless endpoint. POST, PUT and PATCH accept either URL-encoded form fields with a limit of 1 to 1,048,576 bytes or [JSON fields](#validate-json-requests-and-responses) with a limit of 2 to 1,048,576 bytes. Each may accompany path and query fields.

### `webapp.service`

Compile 1 to 256 endpoints with up to 2,048 parameter declarations in total. Each capture needs one required path parameter. Methods sharing a path template must use the same capture names. Use GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS or TRACE. For wildcard tails or custom methods use `webapp.router` directly.

### `webapp.routes`

Get the checked router for `dispatch`. This preserves automatic HEAD fallback, OPTIONS and the allowed method list for handling unmatched requests.

### `webapp.Arguments`

Supply three maps keyed by parameter name, in the order strings, unsigned numbers and flags. Omit absent optional fields. Each key belongs in one map only.

### `webapp.arguments`

Create three empty maps ready for `put`.

### `webapp.client`

Construct a request by endpoint name without opening a socket. Validate the supplied types, values and encoded lengths. Escape individual path components and encode query and form pairs in declaration order. A path reserved by a literal route is an error.

### `webapp.Request`

Keep the method, absolute path, raw query without `?`, content type and raw UTF-8 body separate. Use empty strings for missing fields.

### `webapp.receive`

Dispatch the request and bind its validated values. Query strings accept up to 8,192 bytes. Reject repeated names after decoding, misplaced or unknown keys, malformed escapes, invalid media types, control characters and out-of-range values. An absent optional body may omit the content type. Reject a media type on a bodyless endpoint.

### `webapp.Call`

Pair the resolved operation name with its typed arguments. Constructing a value directly skips validation. Use `receive` for incoming requests.

### `webapp.openapi`

Generate a compact [OpenAPI 3.1.1](https://spec.openapis.org/oas/v3.1.1.html) JSON description of the declared requests and replies. Provide a title and version up to 512 and 128 bytes respectively. The `x-rustv-max-bytes` extension records each form or JSON byte budget. The service still enforces wire rules such as canonical decimal spelling and duplicate rejection. Endpoints without declared responses use a default response description. Supply authentication and deployment information separately.

## Validate JSON requests and responses

The same service can describe an object on the way in and a different
object for each response status. This example keeps the entire exchange
in memory. [Print Quote](../../examples/web/print_quote.rv) uses the
[HTTP helpers](http.md#connect-a-service) over a real local connection.

```rustv playground
use std webapp as w;

fn main() -> result<unit> {
    let copies = w.Param("copies", w.Location::Json, w.Format::Unsigned, true, 1, 1000);
    let cents = w.Param("cents", w.Location::Json, w.Format::Unsigned, true, 1, 50000);
    let reason = w.Param("reason", w.Location::Json, w.Format::String, true, 1, 80);
    let post = w.Endpoint(w.Route("quote", "POST", "/quote"), [copies], 64);
    let api = w.responses(w.service([post])?, "quote", [
        w.Response(200, "Price", [cents], 64),
        w.Response(422, "Unavailable", [reason], 128)
    ])?;
    let mut order = w.arguments();
    put(order.numbers, "copies", 6);
    let request = w.client(api, "quote", order)?;
    print(request.body);

    let call = w.receive(api, request)?;
    let quantity = option_ok_or(map_get(call.args.numbers, "copies"), "copies")?;
    let mut price = w.arguments();
    put(price.numbers, "cents", quantity * 50);
    let message = w.reply(api, call.name, 200, price)?;
    let media = w.service_media([("Content-Type", message.media)])?;
    let data = w.decode_reply(api, "quote", w.Reply(200, media, message.body))?;
    let amount = option_ok_or(map_get(data.numbers, "cents"), "cents")?;
    print(f"{amount} cents");
    let wrong = w.Reply(422, message.media, message.body);
    if is_err(w.decode_reply(api, "quote", wrong)) { print("wrong fields"); }
    ok(())
}
```

```text
{"copies":6}
300 cents
wrong fields
```

Use `Location::Json` for top-level string, unsigned integer and Boolean
members. JSON strings and field names support Unicode escapes. Duplicate
decoded keys, unknown fields, nested values, arrays, nulls and controls in
strings fail validation. Numbers must be unquoted canonical decimal
integers within the declared bounds. They retain all 64 bits. A Boolean
is a literal `true` or `false`. Use [document schemas](#send-nested-records-and-lists) for nested records
or arrays. Use the [JSON module](json.md) directly for other shapes.

A request containing only optional JSON fields can omit the body and
media type together. The client emits `{}` in this case. An explicit
`application/json` body for these fields must be an object. Body limits include
braces, escaped strings, separators and whitespace.

### `webapp.Response`

Declare a final status from 200 through 599, a nonblank description of
at most 512 UTF-8 bytes, a list of up to 64 distinct JSON fields and a
wire size limit of 2 through 1,048,576 bytes. For an empty reply supply
`[]` and `0`. HEAD endpoints and statuses 204, 205 and 304 require the empty
form.

### `webapp.responses`

Attach an endpoint's complete list of 1 to 16 distinct response statuses
once and use the returned service. The service allows up to 512 status
declarations and 2,048 reply fields, separate from the request limits.

### `webapp.reply`

Check the arguments for a declared endpoint and final status. Return a
flat JSON reply in field declaration order, a checked document or an empty reply. Empty replies
require an empty argument set. Extra and mistyped arguments fail.

### `webapp.Reply`

Keep the status, media type and UTF-8 response body together. Use empty
strings for the media type and body of an empty reply. Constructing this
record directly skips validation.

### `webapp.service_media`

Read a list of header name and value pairs, keeping repetitions intact.
Return the normalized media type or `""` if absent. Reject repeated or
empty content types, repeated content encodings and any encoding other
than identity. The body decoder checks the resulting media type.

### `webapp.decode_reply`

Select the exact status for the named endpoint and validate the media
type, wire length and response data. Inspect the status to distinguish
a declared error response from a success response. An unexpected status
is an error. Enforce an independent transport limit before buffering data.

## Send nested records and lists

A delivery can contain several items. The client encodes a RustV record,
and the receiving program checks the whole document before decoding it.
A successful reply contains a list of item numbers. This example runs
without a network connection. The same declarations work with the
[HTTP service helpers](http.md#connect-a-service).

```rustv playground
use std webapp as w;
use std json;

json strict struct Item(int code, text label);
json strict struct Delivery(list<Item> items);

fn main() -> result<unit> {
    let code = w.json_scalar(w.Format::Unsigned,1,~0)?;
    let label = w.json_scalar(w.Format::String,1,48)?;
    let item = w.json_object([w.Member("code",true,code),w.Member("label",true,label)])?;
    let delivery = w.json_object([w.Member("items",true,w.json_array(item,1,8)?)])?;
    let body = w.Document("delivery",delivery,4096,26);
    let codes = w.Document("saved",w.json_array(code,1,8)?,200,9);

    let route = w.Route("save","POST","/deliveries");
    let base = w.service([w.Endpoint(route,[],0)])?;
    let declared = w.responses(base,"save",[w.Response(201,"Created",[],0)])?;
    let incoming = w.request_document(declared,"save",body)?;
    let api = w.response_document(incoming,"save",201,codes)?;

    let items = [Item(17,"Paper"),Item(23,"Ink")];
    let raw = json.encode_record(Delivery(items))?;
    w.validate_document(body,raw)?;
    let mut input = w.arguments();
    put(input.strings,"delivery",raw);
    let call = w.receive(api,w.client(api,"save",input)?)?;
    let data = option_ok_or(map_get(call.args.strings,"delivery"),"missing delivery")?;
    let received = json.decode::<Delivery>(data)?;
    print(received.items[1].label);

    let mut output = w.arguments();
    let ids = [for row in received.items { row.code }];
    put(output.strings,"saved",json.encode_record(ids)?);
    let reply = w.reply(api,call.name,201,output)?;
    let answer = w.decode_reply(api,"save",reply)?;
    print(option_ok_or(map_get(answer.strings,"saved"),"missing reply")?);
    ok(())
}
```

```text
Ink
[17,23]
```

### `webapp.json_scalar`

Make a [schema](../api-types.md#webappschema) for a string, unsigned
integer or Boolean. The lower and upper bounds are inclusive. Strings
use Unicode scalar counts up to 262,144 and follow the single-line
rules of `Param`. Use 0 and 1 as Boolean bounds. An unsigned integer
must use canonical decimal digits. The entire range through
18446744073709551615 is exact. Nulls and floating-point numbers are
outside these schemas.

### `webapp.json_array`

Give every element the same schema and specify a minimum and maximum
length from 0 to 65,535. An array can be the root, a member of a record
or an element of another array. A schema has at most 16 levels and 256
nodes, counting the root and one copy of each element schema.

### `webapp.Member`

Pair a name and a required flag with a child schema. Names use the same
identifier rules as service parameters. An optional member may be absent.
If present, it must satisfy its schema.

### `webapp.json_object`

Declare a closed object with up to 64 distinct members. Ordering is free.
The reader checks names after decoding escapes and rejects extra fields
and duplicates. An empty member list accepts only an empty object.

### `webapp.Document`

Choose a name for the argument, the root schema, a maximum encoded size
in UTF-8 bytes and a maximum count of JSON values. Allow up to 1,048,576
bytes and 65,536 values. Include whitespace and escape sequences in the
byte limit. Count each scalar, array and object once. Keys cost bytes
only. Eight items in the example use 26 values, including the delivery
object, the list, eight item objects and sixteen scalar fields.

### `webapp.validate_document`

Check one complete JSON text against a document. This is useful when
reading a local file or checking input before transport. Clients and
handlers perform the check automatically. Both enforce the budgets and
keep the original text, including spacing and integer spelling. Read
bounded data at the transport boundary before calling these functions.

### `webapp.request_document`

Attach one required JSON document to a POST, PUT or PATCH endpoint.
Start with a zero body limit and only path and query declarations.
Choose an argument name distinct from these parameters. Put the encoded
body in `args.strings` under this name. Pass the service returned by
the function to both the client and the handler.

### `webapp.response_document`

Declare a status with empty fields and a zero limit in `webapp.responses`,
then attach a document to that status. HEAD, 204, 205 and 304 responses
must stay empty. For other statuses, supply exactly one string argument
containing the encoded reply. A service can include up to 2,048 document
schema nodes across requests and responses. OpenAPI shows the nested
properties, array limits, required fields and the extra limits
`x-rustv-max-bytes` and `x-rustv-max-values`.

## Resume a shared document

A room keeps one ordered history and a separate read position for each
connection. Try [the palette lesson](../index.html#play/room-pages) to
see how acknowledgment affects the next page. The room works offline.
For a networked version, see [Shared Notes](../web-forms.md#reconnect-a-second-editor).

```rustv playground
use std webapp as w;

fn main() -> result<unit> {
    let empty = w.room("Paint_1", w.RoomLimits(2, 8, 4, 256))?;
    let start = w.RoomCursor("Paint_1", 0);
    let (ready, reader) = w.room_join(empty, "tablet", none())?;
    let mut state = ready;
    for color in ["red", "gold", "blue"] {
        let update = w.room_publish(state, color)?;
        if update != w.RoomUpdate(update.state, update.cursor, list<w.RoomReader>()) {
            return err("a reader fell behind");
        }
        state = update.state;
    }

    let first = w.room_read(state, reader, 2)?;
    print(text_join(first.page.messages, " "));
    state = w.room_ack(state, first)?;
    let rest = w.room_read(state, reader, 3)?;
    print(text_join(rest.page.messages, " "));

    state = w.room_leave(state, reader)?;
    let end = w.RoomCursor("Paint_1", 3);
    if w.room_state(state) != w.RoomState(start, end, 3, 11, 0) {
        return err("unexpected message or byte count");
    }
    let replay = w.room_replay(state, start, 3)?;
    if replay != w.RoomPage(start, end, ["red", "gold", "blue"], false) {
        return err("palette changed during replay");
    }
    ok(())
}
```

```text
red gold
blue
```

### `webapp.RoomLimits`

The four fields count live readers, retained messages, pending edits
per reader and total retained payload bytes. For example,
`RoomLimits(8, 100, 20, 65536)` allows eight readers and keeps up
to a hundred edits within 64 KiB. A reader can lag by twenty edits.

### `webapp.room`

Start a new history at sequence zero. Give each generation a distinct
stream name, including after a restart. Stream and reader names take
1 to 128 ASCII characters. Start with a letter or underscore. Later
characters can also be digits or hyphens.

Use `RoomLimits(readers, messages, pending, bytes_limit)` to bound
the room. Choose 1 to 4,096 connected readers, 1 to 16,384 retained
messages, 1 to `messages` pending messages per reader and 1 byte to
16 MiB of retained UTF-8 text. The byte limit covers payloads only.
Keep one owner of the room and replace its state after each update.
Authorize clients in your server before they join or publish.

### `webapp.RoomState`

This summary contains `before`, `latest`, `messages`, `bytes_used` and
`readers`. In an empty history the cursors coincide at sequence zero.

### `webapp.room_state`

Read the number of retained `messages`, their `bytes_used` and the
number of active `readers`. The `before` cursor points immediately
before the first retained message. Save `latest` with a matching
application snapshot so a reader can restore the document and
continue from the right edit.

### `webapp.RoomCursor`

A cursor pairs a stream name with the last applied sequence. Use the
cursor issued by the room for each saved version. A cursor carries
no authorization or document data.

### `webapp.room_join`

Pass `none()` for future messages only, or `some(cursor)` to resume
after a saved edit. Keep both the new state and the connection's
`RoomReader`. An active name cannot join again. If the retained
backlog exceeds `pending`, read earlier pages with `room_replay`
before joining.

### `webapp.RoomUpdate`

After a publish, use `state` for the next operation and `cursor` for the
newly accepted message. Each handle in `dropped` names a connection
already removed from the new state.

### `webapp.room_publish`

Append one complete message up to 1 MiB and within the room's byte
budget. The result contains the updated `state`, the new `cursor`
and the readers it `dropped`. Publishing retires a reader if its
unacknowledged messages exceed `pending` or the oldest unread
message was evicted. Close the matching connections. Other readers
can continue.

### `webapp.room_read`

Request 1 to 16,384 messages for a live reader. The delivery's
`page` starts after the last acknowledged edit. Keep the delivery
on the server. If a write fails, the next read starts at the same
edit while the reader remains active.

### `webapp.room_ack`

Apply a delivery after the client confirms it processed the page.
Check the client's stream and sequence against `page.cursor` first.
This call checks the connection, starting position and messages
against the current history. Keep the returned state. Advancing a
reader invalidates older deliveries that start before its new position.

### `webapp.RoomPage`

A page contains messages after `after` through `cursor`, inclusive of
the ending edit. The `more` flag describes the history at read time.
New messages can arrive even if the flag was false.

### `webapp.room_replay`

Request 1 to 16,384 messages after a `RoomCursor(stream, sequence)`
without subscribing. The page includes the original `after`, a list
of complete `messages`, the next `cursor` and a `more` flag. An
empty page keeps the same cursor. If the cursor names another stream,
predates `before` or exceeds `latest`, restore a fresh snapshot.

### `webapp.room_leave`

Remove a live reader while retaining the history. Rejoining under
the same name issues a new handle. A delayed close from the earlier
connection fails and leaves the new reader in place. The caller owns
the [WebSocket](net.md#exchange-websocket-messages).
