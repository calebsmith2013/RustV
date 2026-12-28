# Read and write server-sent events

Use `std sse` for UTF-8 [event streams](https://html.spec.whatwg.org/multipage/server-sent-events.html#event-stream-interpretation). The decoder accepts arbitrary byte fragments. For a network client see [HTTP event streams](http.md#read-an-event-stream).

## Send a sequence

A blank line ends an event. A message can have several lines of data. The decoder joins them with a newline. An empty kind means the default `message` event.

```rustv playground
use std sse;

fn main() -> result<unit> {
    let start = sse.decoder(1024,"")?;
    let packet = sse.encode([sse.Event("reading","blue\n7","a1")])?;
    let batch = sse.feed(start,packet)?;
    let event = batch.events[0];
    print(f"{event.kind} {event.id}");
    print(event.data);
    let more = sse.feed(batch.next,sse.block("","ready",none())?)?;
    let last = more.events[0];
    print(f"{last.kind} {last.data} {last.id}");
    ok(())
}
```

```text
reading a1
blue
7
message ready a1
```

### `sse.Event`

Construct an event from its kind, data and ID. The encoder writes an explicit ID for each event, including an empty ID to reset it.

### `sse.encode`

Concatenate up to 16,384 complete events into at most 4 MiB of UTF-8. Each encoded event fits in 1 MiB and at most 4,096 nonblank lines.

### `sse.block`

Encode a single event. Pass `none()` for the ID to inherit the previous one or `some("")` to clear it. Data line breaks normalize to LF. Event kinds and IDs must each fit on one line. IDs can contain up to 8,192 bytes and exclude NUL.

### `sse.decoder`

Start a decoder with an event byte limit from 1 through 1,048,576. Supply the last committed ID for a resumed connection. An empty string starts fresh. The initial ID must fit the byte limit.

### `sse.feed`

Read up to 4 MiB and return `next` with zero or more `events`. Carry `next` into the following call. A single leading UTF-8 byte order mark is ignored. CR, LF and CRLF delimit lines, including across chunks. Invalid UTF-8 uses the replacement character. The event limit counts the wire bytes between line endings, including comments and unknown fields. Each event can contain at most 4,096 nonblank lines. A read can return up to 16,384 events with a combined 16 MiB of kind, ID and data text.

## Resume an interrupted connection

Keep the most recent completed ID. If a connection ends in the middle of a message, drop its partial state before starting the next response.

```rustv playground
use std sse;

fn main() -> result<unit> {
    let state = sse.decoder(512,"a1")?;
    let alive = sse.feed(state,sse.comment("heartbeat")?)?;
    let wait = sse.feed(alive.next,sse.retry(1500)?)?;
    let first = sse.feed(wait.next,b"id: a2\r\ndata: green\r")?;
    let rest = sse.feed(first.next,b"\n\r\nid: a3\ndata: incom")?;
    let resume = sse.restart(rest.next);
    print(rest.events[0].data);
    print(sse.last_id(resume));
    print(int_text(option_unwrap_or(sse.retry_ms(resume),0)));
    ok(())
}
```

```text
green
a2
1500
```

### `sse.last_id`

Read the ID committed by the last blank line. A block with just an ID can update it without dispatching any data. An ID field containing NUL is ignored.

### `sse.restart`

Discard the unfinished block and reset the initial byte order mark and line handling. Carry over the committed ID and latest valid retry interval.

### `sse.comment`

Encode a single-line comment followed by a blank line. It can act as a heartbeat between events.

### `sse.retry`

Encode a retry delay from 0 to 2,147,483,647 milliseconds.

### `sse.retry_ms`

Read the optional delay from a completed `retry` line. Empty, non-decimal and out-of-range values are ignored. Choose a reconnect policy in the caller. The decoder performs no waiting or I/O.

## Keep a bounded history

A publisher assigns a sequence number to each complete event. A reader
holds the last ID it processed. Here the first event falls out of a
two-event history. A returning reader receives a reset, then resumes at
the oldest remaining event.

```rustv playground
use std sse;

fn main() -> result<unit> {
    let mut log = sse.history("pier",2,1024)?;
    for value in ["low","rising","high"] {
        log = sse.publish(log,"tide",value)?;
    }
    let window = sse.retention(log);
    print(f"{window.events} events through {window.latest}");
    let old = "pier:0";
    if !sse.valid_cursor(old) { return err("invalid cursor"); }
    let gap = sse.replay(log,old,2)?;
    if gap.reset { print("reset at "+gap.cursor); }
    let page = sse.replay(log,gap.cursor,2)?;
    let batch = sse.feed(sse.decoder(1024,gap.cursor)?,page.data)?;
    for event in batch.events { print(event.id+" "+event.data); }
    ok(())
}
```

```text
2 events through pier:3
reset at pier:1
pier:2 rising
pier:3 high
```

### `sse.history`

Choose a publisher name of 1 to 64 ASCII letters, digits, hyphens or
underscores. Use a different name for each independent history, including
after a restart. For example, [Harbor Watch](../../examples/web/harbor.rv)
uses `uuid.simple(uuid.v4())` at startup. Set a count of 1 to 16,384 events
and a byte budget from 1 byte to 16 MiB. The budget counts encoded frames,
including field names, line endings and IDs. Keeping older snapshots
alive retains their storage too.

### `sse.publish`

Return an updated history. The first ID is the publisher name followed
by `:1`. After [encoding](#send-a-sequence), drop whole events from the
oldest end until both limits hold. A single event that cannot fit fails.
The kind `reset` is reserved. An invalid event or exhausted sequence
leaves the previous history available and consumes no ID.

### `sse.retention`

Report the event count, encoded bytes, latest ID and the cursor
immediately before the oldest event. Both cursors end in `:0` on a new
history. Passing `before` to `sse.replay` includes the oldest retained
event. Passing `latest` returns an empty page immediately. Reuse the cursor with a newer snapshot to read further events.

### `sse.valid_cursor`

Accept the empty initial cursor or a publisher name, one colon and a
canonical unsigned decimal `int`. Zero is valid. A sign, leading zero
on a longer number, extra field or overflow is invalid. This checks
syntax only. The [general decoder](#send-a-sequence) also supports
other event IDs.

### `sse.replay`

Request 1 to 16,384 events **after** the supplied cursor. An empty
cursor starts with the oldest retained event. The returned
[Replay](../api-types.md#ssereplay) holds at most 1 MiB and ends at an
event boundary. Use `more` to decide whether another page is ready.
An idle read returns empty bytes and preserves the cursor.

A cursor from a different publisher, from the future or older than
`before` returns one `reset` frame. Its ID is `before`, its data is
`history changed` and its ordinary event count is zero. Discard any
partial view and replay from that ID. If every change matters, reload
a complete application snapshot before applying further updates.
Malformed cursors return an error.

A browser can reconnect using its last dispatched ID with
[http_stream.subscribe](http_stream.md#follow-a-live-publisher).
