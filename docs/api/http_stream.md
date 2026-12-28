# Frame HTTP requests and streamed replies

Use `std http_stream` to decode requests and responses and write replies. The codec works on bytes in the Playground. In an application, [http.serve_streams](http.md#stream-a-response) handles the network, deadlines, HEAD requests and connection cleanup.

## Read a request

This example splits a chunk boundary between two reads. Keep the decoder state between reads. The handler sees a complete request with a bounded binary body.

```rustv playground
use std http_stream as wire;
use std encoding;

fn main() -> result<unit> {
    let mut state = wire.decoder(4096)?;
    let first = b"POST /note?new HTTP/1.1\r\nHost: desk\r\nTransfer-Encoding: chunked\r\n\r\n3\r";
    for packet in [first,b"\npen\r\n0\r\nX-Count: 1\r\n\r\n"] {
        match wire.feed(state,packet) {
            ok(next) { state = next; }
            err(code) { return err(f"HTTP error {code}"); }
        }
    }
    let some(req) = wire.request(state) else { return err("short request"); };
    print(f"{req.method} {req.path} {req.query}");
    print(option_unwrap_or(wire.header(req,"Host"),""));
    print(encoding.text(req.body)?);
    let (_,count) = wire.trailers(req)[0];
    print(count);
    let get = wire.parse(b"GET / HTTP/1.1\r\nHost: desk\r\nX-Tag: a\r\nX-Tag: b\r\n\r\n",0)?;
    print(text_join(wire.headers(get,"x-tag")," / "));
    ok(())
}
```

```text
POST /note new
desk
pen
1
a / b
```

### `http_stream.decoder`

Set a body limit of 0 through 16 MiB. Zero permits only empty bodies. The request line and header section together can use 32 KiB. Individual lines can use 8 KiB before CRLF. The decoder accepts up to 100 header fields with ASCII values and field names of at most 128 bytes.

### `http_stream.feed`

Advance the decoder with a byte fragment. On failure discard the decoder and close the connection. The error is an HTTP status. Codes include 400 for malformed syntax or extra bytes, 413 for excess content or framing, 414 for a long start line, 417 for Expect, 431 for field limits, 501 for unsupported transfer codings or upgrades and 505 for another HTTP version.

Supply an origin path with optional query, or `OPTIONS *`. Exactly one Host is required. Use a DNS name, IPv4 address or bracketed IPv6 address, optionally with a port. For a nonempty body use one Content-Length or a single [chunked transfer coding](https://www.rfc-editor.org/rfc/rfc9112.html#section-7.1). Repeated lengths, simultaneous length and transfer coding, bare LF and folded lines fail. Chunk lines may include extensions. The decoder allows 65,536 data chunks, 1,024 bytes per size line and 1 MiB of chunk framing in total.

### `http_stream.request`

Return `none()` until the message is complete. A closed socket with an unfinished request is an error. The method keeps its case. The path and query retain percent escapes. Use [webapp](webapp.md) to dispatch before decoding individual path components. The body excludes transfer framing and retains any content encoding.

### `http_stream.parse`

Parse one complete message and return a text error on failure or incomplete input. A second request in the same buffer fails. Use `feed` to obtain numeric error codes.

### `http_stream.header`

Look up the first header by ASCII case-insensitive name. A present empty value returns `some("")`.

### `http_stream.headers`

Collect every matching header in arrival order. Check the count before using a field that must appear only once.

### `http_stream.trailers`

Read the separate trailing fields of a chunked body as lowercase names and trimmed values. Up to 32 fields in 32 KiB are allowed. Only `X-` fields, Digest, Content-Digest and Repr-Digest are accepted. Treat these as unverified metadata. They never replace earlier headers.

## Read a request in blocks

Use [http.serve_uploads](http.md#stream-an-upload) with a socket or run the decoder below on your own buffers. This example splits a chunk across two reads and keeps the trailer separate from the initial fields.

```rustv playground
use std bytes as buf;
use std http_stream as wire;

fn main() -> result<unit> {
    let input = wire.incoming(64000000);
    let data = b"PUT /clip HTTP/1.1\r\nHost: lab\r\nTransfer-Encoding: chunked\r\nExpect: 100-continue\r\n\r\n";
    let ok(opened) = wire.receive_request(input,data) else { return err("headers"); };
    let some(head) = opened.head else { return err("need headers"); };
    if opened.send_continue { print(head.path); }

    let ok(first) = wire.receive_request(opened.next,b"4\r\nab") else { return err("first"); };
    let ok(last) = wire.receive_request(first.next,b"cd\r\n0\r\nX-Count: 4\r\n\r\n") else { return err("last"); };
    print(f"{first.offset} + {buf.len(first.data)}");
    print(f"{last.offset} + {buf.len(last.data)}");
    let ok(req) = wire.end_request(last.next) else { return err("incomplete"); };
    for (name,value) in wire.trailers(req) { print(f"{name} {value}"); }
    ok(())
}
```

```text
/clip
0 + 2
2 + 2
x-count 4
```

### `http_stream.incoming`

Start one HTTP/1.1 request with a decoded body budget in bytes. Zero allows only an empty body. You can set a limit above 16 MiB. The cursor retains framing state and metadata. The caller owns any body bytes it decides to keep.

### `http_stream.receive_request`

Pass the previous cursor and the next bytes in wire order. Use `block.next` even when `block.data` is empty. `offset` counts decoded bytes before this block. `data` can span chunks or contain only part of one. A nonempty `head` appears on every block from the end of the headers onward. Open a sink only once. Its request has an empty body and no trailers.

A single [100-continue expectation](https://www.rfc-editor.org/rfc/rfc9110.html#section-10.1.1) is supported. `send_continue` is true only on the block that completes the headers if more input is needed and no payload has arrived. Check the method, route and headers before acknowledging. Other expectations give 417. The buffered `feed` path rejects all expectations.

On an error, discard the cursor and any provisional output. The [framing rules](#read-a-request) reject extra bytes in the same read. Treat an early EOF as failure. Close the connection after this request.

### `http_stream.end_request`

After `complete`, return the request metadata including trailers. Its body remains empty. Before completion this returns `err(400)`.

## Accept a body

A handler runs as soon as the request headers are available. It can refuse the request or return a pair of callbacks. This endpoint requires an empty body. The example tests how its sink handles an unexpected payload.

```rustv playground
use std http_stream as wire;

fn main() -> result<unit> {
    let service = wire.UploadHandler(|head| {
        if head.method != "PUT" { return err(405); }
        ok(wire.UploadSink(|part| err(413),|req| {
            wire.fixed(wire.reply(204,"text/plain",b"")?)
        }))
    });
    let req = wire.parse(b"PUT /clear HTTP/1.1\r\nHost: lab\r\n\r\n",0)?;
    let accept = service.accept;
    let ok(sink) = accept(req) else { return err("method"); };
    let write = sink.write;
    if let err(status) = write(b"unexpected") { print(int_text(status)); }
    ok(())
}
```

```text
413
```

### `http_stream.UploadHandler`

Supply `accept` to select a sink. Return `err(status)` to send a final error before the server acknowledges a pending upload.

### `http_stream.UploadSink`

Supply `write` for successive nonempty byte blocks and `finish` to produce a [reply](#mix-response-types) once framing is complete. Each sink belongs to one request. A body can be empty, so `finish` can run with no writes. Only `finish` receives the final trailers. Rejected or interrupted requests can skip `finish` entirely. Keep work provisional until the request and its contents pass all checks.

## Create a resumable upload

These helpers implement the [tus 1.0 protocol](https://tus.io/protocols/resumable-upload) with empty creation requests and deferred lengths. The `creation-with-upload`, checksum, termination, expiration and concatenation extensions are outside this implementation. See [Waypoint and Carry](../web-forms.md#resume-with-waypoint-and-carry) for a server and client that share this code.

Use the server response helpers to offer a byte limit and issue a location. Here a client asks to upload five bytes with a label. The error callback handles unsupported versions.

```rustv playground
use std http_stream as wire;
use std encoding;

fn main() -> result<unit> {
    let info = wire.tus_options(16)?;
    print(int_text(wire.reply_status(info)));
    let label = wire.tus_encode([("name",b"notes")])?;
    let head = "POST /files HTTP/1.1\r\nHost: lab\r\nTus-Resumable: 1.0.0\r\n";
    let fields = "Upload-Length: 5\r\nUpload-Metadata: "+label+"\r\n\r\n";
    let req = wire.parse(encoding.bytes(head+fields),16)?;
    let ok(method) = wire.tus_method(req) else { return err("version"); };
    print(method);
    let ok(item) = wire.tus_create(req,16) else { return err("invalid creation"); };
    let pairs = wire.tus_metadata(item.metadata)?;
    let (_,data) = pairs[0];
    print(encoding.text(data)?);
    print(int_text(wire.reply_status(wire.tus_created("/files/id")?)));
    let errors = wire.Rejections(|_,code| wire.tus_error(code));
    let reject = errors.respond;
    print(int_text(wire.reply_status(reject(req,412)?)));
    ok(())
}
```

```text
204
POST
notes
201
412
```

### `http_stream.tus_method`

Read the effective method, honoring one `X-HTTP-Method-Override`. Except for OPTIONS, require `Tus-Resumable: 1.0.0`. Apply authorization to the effective operation. A failed check returns an HTTP status such as 412 for a missing or unsupported version.

### `http_stream.tus_create`

Validate an empty POST against the maximum total file size. Supply exactly one of `Upload-Length` or `Upload-Defer-Length: 1`. A declared length of zero creates a complete file. Success returns an [Upload](../api-types.md#http_streamupload) at offset zero.

### `http_stream.tus_encode`

Build an `Upload-Metadata` field from ordered name and byte pairs. Keys are distinct, case-sensitive, printable ASCII without spaces or commas, at most 128 bytes each. Values can be empty. The encoded field holds at most 64 entries and 4096 bytes. Omit the header for an empty list.

### `http_stream.tus_metadata`

Decode the same format with canonical Base64 values. Treat every byte as untrusted. Validate file names and media types independently before any use.

### `http_stream.tus_options`

Advertise version 1.0.0, `creation`, `creation-defer-length` and the maximum total byte count in a 204 reply.

### `http_stream.tus_created`

Build the 201 receipt with a site-local Location starting with a single slash. Pass a path assigned by the server.

### `http_stream.tus_error`

Build an empty 400–599 reply with the resumable version. A 412 also advertises supported versions. Use this in [a rejection callback](http.md#store-resumable-uploads).

### `http_stream.reply_status`

Read the status code of a constructed reply before rendering it.

### `http_stream.Rejections`

Supply a callback receiving the accepted request head and a failure status. Return a fixed reply with that status. See [serve_uploads_with](http.md#store-resumable-uploads).

## Resume an upload

A PATCH has two offsets. The receiver keeps the last published one while the next one advances with each successful write. Check the final request and publish the data before sending a receipt. In this example the receiver already has two bytes.

```rustv playground
use std http_stream as wire;
use std bytes as buf;

fn main() -> result<unit> {
    let saved = wire.tus_restore(16,2,some(5),"")?;
    let head = wire.tus_head(saved)?;
    let raw = wire.start(head,true,1700000000)?;
    let resume = wire.response(raw,"HEAD",0)?.head;
    let at = wire.tus_resume(resume.status,16,|name| wire.response_headers(resume,name))?;
    let data = b"PATCH /files/id HTTP/1.1\r\nHost: local\r\nTus-Resumable: 1.0.0\r\nUpload-Offset: 2\r\nContent-Type: application/offset+octet-stream\r\nContent-Length: 3\r\n\r\nabc";
    let message = wire.parse(data,16)?;
    let ok(plan) = wire.tus_patch(at,message) else { return err("bad headers"); };
    let ok(written) = wire.tus_write(plan,buf.len(message.body)) else { return err("size"); };
    let ok(next) = wire.tus_finish(written,message) else { return err("incomplete"); };
    print(f"{saved.offset} -> {next.offset}");
    let receipt = wire.tus_patched(next)?;
    let reply = wire.response(wire.start(receipt,false,1700000000)?,"PATCH",0)?.head;
    if wire.tus_confirm(reply.status,5,|key| wire.response_headers(reply,key)) {
        print("Confirmed");
    }
    ok(())
}
```

```text
2 -> 5
Confirmed
```

### `http_stream.tus_restore`

Rebuild a snapshot from a byte limit, committed offset, optional length and metadata header. Reject inconsistent sizes and malformed metadata. `none()` means the client still owes a length.

### `http_stream.tus_patch`

Check a PATCH against the last saved state before accepting a body. A different offset returns 409, the wrong media type returns 415 and a known excess returns 413. A deferred upload may set its length exactly once. The returned [Patch](../api-types.md#http_streampatch) keeps provisional state.

### `http_stream.tus_write`

Advance a provisional patch by the number of bytes in one decoded block, checking both the request and total file sizes. Save the returned patch only after successfully storing the block. Discard it if the write fails.

### `http_stream.tus_finish`

Complete a provisional patch using the request from `end_request` or the original buffered request. Reject a short fixed-length body, different request headers or a late method override. On success, publish the new snapshot and its bytes together. Reject competing commits to the same offset.

### `http_stream.tus_head`

Report the committed offset and declared length or deferral flag, plus metadata when present. Send this 200 reply for a successful HEAD lookup. Upload replies use `Cache-Control: no-store`.

### `http_stream.tus_patched`

Build a 204 receipt carrying the new committed offset. A client can lose the receipt after the commit, so let it query HEAD again.

### `http_stream.tus_resume`

Validate a successful final HEAD status, the caller's maximum file size and a lookup returning all values for each header name. Use `|key| http.header_values(stream,key)` for a live client or `|key| wire.response_headers(head,key)` for a decoded response. Check the returned metadata and length against the local source before resuming.

### `http_stream.tus_confirm`

Pass the final PATCH status, the expected new offset and the same kind of header lookup. Only a 204 with a matching version and exactly one matching offset confirms the write. On failure, query HEAD before retrying.

## Read a response

Use [std http](http.md) for an application request. If you already own a byte stream, start a reader with the method you sent. Here a hint arrives before the final headers. The body, chunk sizes and line endings cross packet boundaries. The last packet also carries the response to a second request.

```rustv playground
use std http_stream as wire;
use std bytes as buf;
use std encoding;

fn main() -> result<unit> {
    let mut r = wire.receiver("GET",32)?;
    let mut more = b"";
    for packet in [
        b"HTTP/1.1 103 Hints\r\nLink: </logo>\r\n\r\nHTTP/1.1 200 OK\r",
        b"\nX-Tag: sun\r\nX-Tag: map\r\nTransfer-Encoding: chunked\r\n\r\n4\r\npi",
        b"ne\r\n0\r\nX-Row: 7\r\n\r\nHTTP/1.1 204 Empty\r\n\r\n"
    ] {
        let part = wire.receive(r,packet)?;
        if buf.len(part.data)>0 { print(encoding.text(part.data)?); }
        r = part.state;
        more = part.rest;
    }
    let head = option_ok_or(r.head,"missing response")?;
    print(int_text(r.interim[0].status));
    print(option_unwrap_or(wire.response_header(head,"X-Tag"),""));
    print(text_join(wire.response_headers(head,"x-tag"),", "));
    print(f"{r.received} bytes");
    let next = wire.response(more,"GET",0)?;
    print(int_text(next.head.status));
    let old = wire.receive(wire.receiver("GET",8)?,b"HTTP/1.0 200 OK\r\n\r\nsea")?;
    let last = wire.end_response(old.state)?;
    print(int_text(last.received));
    ok(())
}
```

```text
pi
ne
103
sun
sun, map
4 bytes
204
3
```

### `http_stream.receiver`

Use the original case-sensitive method and a total body budget in bytes. The reader handles HTTP/1.0 and HTTP/1.1. The method determines the [message length](https://www.rfc-editor.org/rfc/rfc9112.html#section-6.3) for HEAD and successful CONNECT. Up to 16 [interim responses](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.2) can precede the final status. A 101 switch needs HTTP/1.1, an Upgrade field and the matching Connection token.

### `http_stream.receive`

Pass any byte fragment and keep the returned `state` unchanged. Both `receive` and `end_response` reject changes to the byte count, interim or trailer count, final head presence and progress flags. Inspect the metadata on a separate copy if you need to edit it. Process `data` before reading again. The state keeps metadata and the unfinished line. Output excludes chunk framing. A fragment can contain half a character, so decode text only across complete character boundaries. Content encodings such as gzip belong to the caller.

- Inspect `head` when it appears. A successful parse includes error statuses such as 404. Publish a download only after validating the status, fields, body and trailers. The [loopback example](../web-forms.md#receive-a-file) stages it on disk.
- When `complete` becomes true, preserve `rest` for the next expected message. `reusable` signals that the response framing allows reuse. Also check the original request and connection policy. Reject unexplained trailing bytes.
- For 101 or a successful CONNECT, `switched` is true. Verify the requested upgrade or tunnel and its negotiated protocol before passing `rest` to it. A successful CONNECT ignores length and transfer fields.
- A body can use Content-Length, chunked transfer coding or connection close. Reject ambiguous framing, different length spellings, data on 205, invalid extensions and unsupported body transfer codings. HEAD and 304 metadata never cause a body read. A 204 or informational response forbids both length and transfer fields.
- Status and fields allow ASCII and require CRLF. Each line fits 8 KiB. The initial headers and all interim blocks together fit 32 KiB with at most 100 fields per block. Trailer fields have a separate 32 KiB budget and a limit of 32 fields. Only `X-` fields and the digest names accepted by [request trailers](#read-a-request) are supported. The parser does not verify digests.
- Allow up to 65,536 nonempty chunks, 1 KiB size lines and 1 MiB total chunk framing. Set socket and overall deadlines separately. On a parse error, discard the output and close the connection.

### `http_stream.end_response`

Signal an orderly end of stream. This finishes a close-delimited body, rejects premature EOF in all other unfinished states and clears `reusable`. A timeout or read error must stay a failure. If you must detect truncation, require explicit framing.

### `http_stream.response`

Parse a complete byte buffer including EOF. Return the final head, interim blocks, body and trailers. Extra bytes are an error. Use `receive` if the buffer can include another response or protocol data.

### `http_stream.response_header`

Return the first value by case-insensitive name. Pass a single interim or final head. Trailers remain separate.

### `http_stream.response_headers`

Return all matching values in wire order. Two Set-Cookie fields remain two strings.

## Write replies

A fixed reply is ready in one call to `start`. To stream, send the head first. Wait for each write to finish before preparing the next chunk. Send the final marker only after successful delivery.

```rustv playground
use std http_stream as wire;
use std bytes as buf;

fn main() -> result<unit> {
    let fixed = wire.reply(200,"text/plain",b"ready")?;
    let fields = wire.with_header(fixed,"Cache-Control","no-store")?;
    let first = wire.start(fields,false,0)?;
    if buf.ends_with(first,b"\r\n\r\nready") { print("ready"); }
    let response = wire.stream(200,"text/plain")?;
    if wire.streaming(response) {
        let header = wire.start(response,false,0)?;
        let body = buf.concat(wire.chunk(b"yes")?,wire.finish());
        if buf.ends_with(header,b"chunked\r\n\r\n") && body == b"3\r\nyes\r\n0\r\n\r\n" {
            print("chunked");
        }
    }
    if wire.streaming(wire.events()?) { print("events"); }
    ok(())
}
```

```text
ready
chunked
events
```

### `http_stream.reply`

Build a final response with a status from 200 through 599, a media type and up to 16 MiB of bytes. Statuses 204, 205 and 304 require an empty body.

### `http_stream.stream`

Start a chunked response. Choose a final status that allows a body and supply the media type.

### `http_stream.events`

Prepare a 200 response with UTF-8 `text/event-stream` and `Cache-Control: no-cache`. Produce [sse.block](sse.md#send-a-sequence) bytes for each event. Return a fixed 204 reply to stop browser reconnection.

### `http_stream.streaming`

Report whether a reply expects chunks. The server also checks the request method before running a producer.

### `http_stream.with_header`

Append a field in order. Supply an ASCII token as the name and a printable ASCII value, optionally with horizontal tabs. Up to 96 custom fields fit within a 32 KiB header budget. The codec controls Date, Content-Type, framing and connection headers.

### `http_stream.start`

Encode the start line, Date from Unix seconds in UTC, Connection close, media type, custom fields and framing. A fixed response includes its body. Pass `true` for [HEAD](https://www.rfc-editor.org/rfc/rfc9110.html#section-9.3.2) and send only this result, including for a streamed reply.

### `http_stream.chunk`

Frame 1 byte through 1 MiB of binary data with a hexadecimal size and CRLF. Use this only when writing the wire bytes yourself. The server frames producer output for you.

### `http_stream.finish`

Return the terminal zero chunk and blank line. An interrupted response must end without this marker.

## Set connection limits

A service pairs two callbacks. The first decides the status and headers for a completed request. The second supplies raw body chunks for that same request.

```rustv playground
use std http_stream as wire;

fn main() -> result<unit> {
    let limits = wire.Limits(4,0,5000,5000,30000);
    let counts = wire.Summary(1,1,0,0,0);
    let service = wire.Service(|req| wire.events(),|req,index| {
        if index == 0 { return ok(some(b"data: hello\n\n")); }
        ok(none())
    });
    let request = wire.parse(b"GET / HTTP/1.1\r\nHost: lab\r\n\r\n",limits.max_body)?;
    let respond = service.respond;
    let produce = service.produce;
    if wire.streaming(respond(request)?) && is_some(produce(request,0)?) {
        print(f"{counts.completed} complete");
    }
    ok(())
}
```

```text
1 complete
```

### `http_stream.Limits`

Supply a worker count from 1 to 128, the request body budget in bytes, then milliseconds for the whole request read, each write and the entire exchange. Buffered services allow budgets up to 16 MiB. [http.serve_uploads](http.md#stream-an-upload) can accept larger budgets. Each timeout must be between 1 and 86,400,000. Choose the body limit and concurrency together to bound memory.

### `http_stream.Service`

Pass a response callback and a chunk producer. Both can capture application state. The producer receives a zero-based index. Return `ok(some(data))` for a nonempty chunk, `ok(none())` on completion or an error to stop midstream. A producer can block on a channel, wait for the next measurement or read from a file. Concurrent requests can interleave calls. Make shared resources safe for concurrent access.

### `http_stream.Summary`

Construct or compare the counts returned by the server. Each accepted connection ends as completed, rejected during parsing, reading or upload validation, failed during handling or delivery, or cancelled on shutdown. An application response such as 404 counts as completed if successfully sent.

## Resume a download

Select a range from a recording with a strong entity tag. The first frame includes the HTTP headers. The second carries the selected bytes. Change the tag after `If-Range` and the same request will fetch the entire recording.

```rustv playground
use std http_stream as wire;
use std bytes as buf;

fn main() -> result<unit> {
    let req = wire.parse(b"GET /song HTTP/1.1\r\nHost: radio\r\nRange: bytes=4-\r\nIf-Range: \"v3\"\r\n\r\n",0)?;
    let track = b"beatwave";
    let info = wire.Resource("application/octet-stream",8,"\"v3\"",some(15),true);
    let source = wire.Reader(|offset,n| ok(track[offset..offset+n]));
    let selection = wire.download(req,info,20,source)?;
    let reply = wire.field(selection,"Cache-Control","max-age=60")?;
    let mut frame = wire.begin(reply,false,20)?;
    print(buf.utf8_lossy(frame.data[..12]));
    while let some(block) = wire.next(frame)? {
        print(buf.utf8_lossy(block.data));
        frame = block;
    }
    ok(())
}
```

```text
HTTP/1.1 206
wave
```

### `http_stream.Resource`

Describe one representation. Supply its media type, byte length, a quoted strong ASCII entity tag, optional modification time in whole Unix seconds and a `unique_second` flag. Use a new tag whenever the bytes change. Set the flag only when you know the representation never changes twice in one second. If that guarantee is unavailable, set it to `false`. Tag-based resumption still works.

### `http_stream.Reader`

Pass a function of byte offset and byte count. Return exactly the requested bytes or an error. One read requests at most 65,536 bytes. Keep the selected data stable across reads. On the full SDK, [http.file_content](http.md#serve-a-file) checks a file stamp throughout the transfer.

### `http_stream.download`

Choose a response for an existing resource. Pass the request, metadata, current Unix seconds and reader. A future modification time or an invalid validator returns an error. GET and HEAD are supported. Other methods receive 405 with an Allow field.

Apply [HTTP preconditions in order](https://www.rfc-editor.org/rfc/rfc9110.html#section-13.2.2). `If-Match` uses strong comparison and takes precedence over `If-Unmodified-Since`. `If-None-Match` uses weak comparison and takes precedence over `If-Modified-Since`. The reader stays idle for HEAD, 304, 412 and 416. Date conditions use Gregorian calendar dates from 1970 to 9999. Repeated or invalid date conditions are ignored. A date in `If-Range` must match exactly and requires `unique_second`. An invalid, repeated, weak or stale `If-Range` selects the whole representation.

For GET, a satisfiable byte range produces 206 with inclusive endpoints on the wire. Suffixes and open ends are supported. An entirely unsatisfiable set for a nonempty resource produces 416 with the full length in `Content-Range`. Malformed, repeated or unsupported ranges, more than 16 entries and empty representations use the full response. Adjacent and overlapping intervals merge before any data is read.

A single interval streams in bounded blocks with no aggregate limit. For [multipart byte ranges](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.3.7.2), read up to 4 MiB of selected bytes before sending headers. Each part carries its own media type and byte interval. The sender checks each candidate separator against the data. If all eight candidates occur in the data or the total is larger, the server sends a full response.

### `http_stream.field`

Add an application header to prepared content. The same checks as `http_stream.with_header` apply. A second ETag, Last-Modified, Accept-Ranges or Content-Range is rejected.

### `http_stream.begin`

Generate the first wire frame from prepared content, a HEAD flag and a Date timestamp in Unix seconds. A fixed reply includes its entire body. A streamed or ranged transfer includes just its headers. Set the flag for a HEAD request to suppress all data. Downloads remember their own HEAD request too.

### `http_stream.next`

After each successful write, pass its frame to obtain the next one. Stop on `none()`. A chunked reply sends its final zero chunk on normal completion. If a read or producer fails, close the connection without adding bytes. [http.serve_content](http.md#serve-a-file) drives this loop for you.

## Mix response types

A handler chooses a complete reply for each request. Capture local variables once inside a producer. A different request can use a different producer or return a fixed reply.

```rustv playground
use std http_stream as wire;
use std bytes as buf;

fn main() -> result<unit> {
    let app = wire.Handler(|req| {
        if req.path == "/ping" { return wire.fixed(wire.reply(200,"text/plain",b"OK")?); }
        let produce = wire.Producer(|i| {
            if i == 0 { return ok(some(b"first")); }
            if i == 1 { return ok(some(b"last")); }
            ok(none())
        });
        wire.chunks(wire.stream(200,"text/plain")?,produce)
    });
    for line in [b"GET /ping HTTP/1.1\r\nHost: radio\r\n\r\n",b"GET /live HTTP/1.1\r\nHost: radio\r\n\r\n"] {
        let req = wire.parse(line,0)?;
        let mut frame = wire.begin(app.respond(req)?,false,0)?;
        let mut count = 1;
        while let some(part) = wire.next(frame)? {
            if buf.len(part.data) > 0 { count += 1; }
            frame = part;
        }
        print(f"{req.path} {count}");
    }
    ok(())
}
```

```text
/ping 1
/live 4
```

### `http_stream.Handler`

Supply a function from a request to `result<http_stream.Content>`. One server can mix file transfers, fixed messages and chunk producers. Each successful call prepares the content of a single response.

### `http_stream.Producer`

Supply a function from the zero-based chunk index to `result<option<bytes>>`. Return a nonempty chunk of at most 1 MiB, `none()` at the end, or an error to stop the transfer.

### `http_stream.fixed`

Prepare a nonstreaming reply. Passing a streaming reply is an error.

### `http_stream.chunks`

Pair a streaming reply with a producer. Passing a fixed reply is an error. The producer runs only for requests that need the body.

## Follow a live publisher

Use `subscribe` with [SSE history](sse.md#keep-a-bounded-history) to
give each client its own position. This example resumes at event 2,
compares the first chunk with the expected wire bytes, then checks that
the server finishes the stream. [Harbor Watch](../web-forms.md#follow-a-live-tide-gauge)
uses the same callback with a running publisher.

```rustv playground
use std http_stream as wire;
use std sse;

fn main() -> result<unit> {
    let empty = sse.history("pier",12,4096)?;
    let one = sse.publish(empty,"tide","low")?;
    let both = sse.publish(one,"tide","rising")?;
    let request = wire.parse(b"GET /events HTTP/1.1\r\nHost: pier\r\nLast-Event-ID: pier:1\r\n\r\n",0)?;
    let stream = wire.Subscription(|cursor,i| {
        if i == 0 && cursor == "pier:1" { return ok(some(both)); }
        ok(none())
    });
    let headers = wire.begin(wire.subscribe(request,4,stream)?,false,0)?;
    let frame = option_ok_or(wire.next(headers)?,"no event")?;
    let expected = sse.block("tide","rising",some("pier:2"))?;
    if frame.data == wire.chunk(expected)? { print("resumed"); }
    let end = option_ok_or(wire.next(frame)?,"no end")?;
    if end.data == wire.finish() { print("finished"); }
    ok(())
}
```

```text
resumed
finished
```

### `http_stream.Subscription`

Pass a callback taking the current cursor and a zero-based read index.
The first cursor comes from `Last-Event-ID`, or the empty string for a
new viewer. Return `ok(some(history))` to send a page, `ok(none())` to
finish the response or `err(message)` to stop on failure. The server
requests another snapshot only after a successful write. The read index
includes heartbeats and resets.

If the subscriber has caught up, wait for new data or use a timer before
the next read. An unchanged snapshot sends a keepalive comment without
moving the cursor. A callback that always returns immediately can flood
an idle connection.

### `http_stream.subscribe`

Pass a parsed request, a page size of 1 to 16,384 events and a
subscription. Attach the returned [Content](../api-types.md#http_streamcontent)
to a [handler](#mix-response-types). The server writes a chunked UTF-8
event stream with `Cache-Control: no-cache`. Each page ends between
events and contains at most 1 MiB. Expired or foreign positions send
a [reset](sse.md#keep-a-bounded-history) before resuming. The server
returns 400 for repeated or malformed cursor fields and 405 for methods
other than GET and HEAD. A HEAD request never calls the publisher.

Closing a successful stream allows a browser to reconnect. To end a
subscription permanently, answer a subsequent request with a fixed
204 reply. For the native server, choose a total deadline covering the
whole stream and bound the work in each callback.
