# Build a local CSV dashboard

Fieldbook turns one or more CSV files into charts and a table of summary statistics per file. The app serves HTML, CSS and inline SVG from a RustV program. It runs on the full SDK and needs no external services or browser scripts.

![Fieldbook with temperature, humidity and soil moisture plots above a file picker](assets/fieldbook.png)

## Try a file

Run the example from a source checkout and open the printed loopback URL. In an extracted SDK use `./rustv` in place of `build/rustv1`.

```sh
build/rustv1 run examples/web/fieldbook.rv
```

Choose **Sample CSV** or save these lines as `probe.csv` in UTF-8.

```text
label,value
06:00,13.5
09:00,18.0
12:00,22.5
15:00,21
18:00,17.5
```

Name the collection, select the file and choose **Plot readings**. The large number is the last reading, 17.50. The graph spaces the readings in file order. For this sample the mean is 18.50 and the median is 18.00. Labels identify samples and do not affect spacing. Each chart scales independently.

Select up to four files at a time. Give each a header with `label` and `value` columns, 2 to 4,096 rows and a total file size up to 128 KiB. Files are read into memory for one request. Resetting the workspace fetches the original day of sample readings. Stop the server with Ctrl+C.

## Follow one request

Open `examples/web/fieldbook.rv` and follow these functions in order.

1. `page` creates a [multipart form](api/html.md#upload-files-and-plot-readings) with a required collection name and a file picker. The accept list helps the user choose files. A client can still send any bytes.
2. `service` [matches](api/webapp.md#match-a-path-and-build-a-link) POST `/view`, then checks the [upload](api/http.md#submit-a-file) against the per-part and count limits. The listener separately caps the entire request body, leaving room for headers and boundaries.
3. `read_files` uses [multipart.bind](api/multipart.md#bind-text-controls) to validate the title. It checks every file's contents by decoding UTF-8 and then [CSV records](api/csv.md#decode-named-columns). A filename becomes a display label and is never opened as a local path.
4. `card` checks row counts, labels and finite numbers before computing [quantiles](api/stats.md) and the mean. It renders a [sparkline](api/html.md#upload-files-and-plot-readings) and textual measurements. Change a value to `NaN` to see the validation response.
5. `page` escapes the title, filenames and labels. The reply includes `Cache-Control: no-store`. Malformed forms return 400. A readable form with unusable data returns 422.

## Resume the sample feed

The same process exposes the 24 sample temperature readings at `/events`. This is independent of the upload route. No uploaded readings appear in the feed. Copy the printed URL into `base`, including its trailing slash, and request the last two records.

```sh
curl -i -H 'Last-Event-ID: 22' "${base}events"
```

Expect IDs 23 and 24. Repeat with ID 24 for a 204 response. The server sends a complete [event batch](api/http.md#read-an-event-stream) with each request. A RustV client can also process ongoing streams with [sse.feed](api/sse.md#send-a-sequence), saving the decoder between chunks and carrying the last committed ID across reconnects.

## Try a different output

Run `build/rustv1 run examples/web/horizon_press.rv` for a print designer. Its form reuses the same [validation model](api/forms.md) with URL-encoded data. The result is available as an HTML page or as JSON according to the Accept header. Its PNG route supports conditional and byte range requests.

## Try a typed booking form

To start with a visual editor and generate a project, [design a signup form](toolchain.md#build-a-form-visually). The booking example below shows how to connect a form to named service endpoints.

[Room Desk](../examples/web/room_desk.rv) connects a browser and a typed
RustV client to one local handler. Try it in a checkout with the full SDK.

```sh
build/rustv1 run examples/web/room_desk.rv
```

The first stay ends before arrival. The second crosses leap day. Both
requests run through a real listener that stops after its second response.

```text
422 2028-02-28
200 2028-03-01
```

For the interactive version, start the server and open the printed URL.

```sh
build/rustv1 build examples/web/room_desk.rv -o build/room-desk
build/room-desk serve
```

Choose an earlier departure. The page preserves both dates and marks
the second field. Correct it, submit again and follow **Open API description**
to inspect `POST /stay`. Stop with Ctrl+C. The demo checks inputs locally
and stores no reservation.

1. `desk` declares the form's wire types, names and encoded size.
   [The client](api/webapp.md#share-a-typed-endpoint-with-a-client) uses
   exactly these declarations to build the request.
2. `handle` checks the method before [binding the request](api/http.md#connect-a-service).
   Unknown or duplicate fields give a 400 response. An unmatched route
   gets the usual 404, 405 or OPTIONS handling.
3. `validate` reuses [the same field rules](api/forms.md#validate-related-fields-and-ignore-late-replies)
   a local panel could use. `page` renders the submitted draft with a 422
   response for a date error or a 200 response for a valid stay.

## Run Room Desk over HTTPS

Use a development certificate whose subject alternative names include the
IP address `127.0.0.1`. Keep its unencrypted DER private key in a file
only you can read, outside the project. Keep the matching DER certificate
and any intermediate certificate alongside it. If your local authority
provided PEM files, you can convert them in that private directory.

```sh
umask 077
openssl x509 -in server.pem -outform DER -out server.der
openssl pkcs8 -topk8 -nocrypt -in server.key -outform DER -out key.der
```

In the project directory run `rustv env`. Set `TLS_CERT` and `TLS_KEY` to
the full paths of `server.der` and `key.der`. Set `TLS_ISSUER` to the path
of an intermediate DER certificate only if needed. Omit the root. Save
the project file, then start the binary you built above.

```sh
build/room-desk https
```

Open the printed loopback URL with a client that trusts your local
authority. For example, supply the CA certificate to curl and replace
`PORT` with the port from the terminal.

```sh
curl --cacert /path/to/ca.pem https://127.0.0.1:PORT/openapi.json
```

To rotate certificates, set the paths in `.env` to the new files. Type
`reload` in the server terminal and press Enter. A key mismatch leaves
the old identity active. A successful [replacement](api/net.md#accept-tls-connections)
affects new handshakes. Connections already using the old certificate
can finish. Type `stop` to close the listener.

The [TLS listener](api/http.md#serve-an-https-route) uses the same handler,
local address and 4,096-byte request limit as `serve`. The server does
not authenticate users and has no remote administration endpoint.

## Watch a recording arrive

Weather relay serves the same recording as a progressively rendered page, a CSV download and a resumable event feed. It sends readings from a recording at regular intervals. It does not require a connected sensor.

![Weather relay showing the latest reading, trend and completed recording](assets/relay.png)

Run the server in a terminal. Open its printed URL to watch 12 samples arrive, one every 380 milliseconds. Choose **Replay** to start over. Each new HTML fragment contains a reading, summary, chart and progress bar. The stylesheet shows the latest summary. No browser script is needed.

```sh
build/rustv1 run examples/web/relay.rv
```

Use `/?fast` to shorten the delay to 50 milliseconds. To replay your own data, stop the server and run the following command with a temperature file from the [climate logger](api/sensors.md). The CSV must use the same `label,value` columns as above. Supply 1 through 64 readings between −50 and 150 °C, with nonblank labels of at most 80 UTF-8 bytes. Input is limited to 64 KiB.

```sh
build/rustv1 run examples/web/relay.rv -- temperature.csv
```

In another terminal, use the current printed address in place of the example port. The observer prints one JSON record per reading. Run the second command with the last ID you saved to resume after that reading.

```sh
build/rustv1 run examples/web/observe.rv -- http://127.0.0.1:8000/
build/rustv1 run examples/web/observe.rv -- http://127.0.0.1:8000/ 7
```

With the sample recording the second call returns IDs 8 through 12. Passing 12 stops immediately. The observer sends Last-Event-ID to `/events`. The server checks the offset, returns 204 at the end, and otherwise emits one `reading` event per remaining row. IDs count from one within the current recording. Start from zero after changing recordings.

### Build a streaming handler

1. Bind `net.tcp_listen` on loopback and pass it to [http.serve_streams](api/http.md#stream-a-response). The example allows eight simultaneous exchanges and no request body.
2. Capture the parsed recording in both callbacks of [http_stream.Service](api/http_stream.md#set-connection-limits). The response callback selects a fixed download, a streamed page or an event feed from the path and headers.
3. Return the next fragment for each zero-based index. Use [html.page_parts](api/html.md#show-progress-as-data-arrives) around escaped markup or [sse.block](api/sse.md#send-a-sequence) around JSON. Return `ok(none())` after the last fragment. The server handles chunk boundaries and closes the connection.
4. Stop the example with Ctrl+C. In a larger application, keep the cancellation token and call `task.cancel` to stop accepting clients and interrupt active work. Wait for the summary before closing the listener.

## Follow a live tide gauge

Run [Harbor Watch](../examples/web/harbor.rv) and open its printed
loopback address in two tabs. The simulated tide advances twice per
second. Each view displays the latest 18 readings. After 30 panels the
page pauses. Choose **Resume live view** to see the current readings.
The HTML arrives in chunks and works with scripting disabled.

![Harbor Watch displaying the latest tide level, direction and 18 readings](assets/harbor.png)

```sh
build/rustv1 run examples/web/harbor.rv
```

The same server has an `/events` route. In another terminal, use the
printed port in place of 8000. Copy an ID from a `tide` event and set
`last` to that value. Run the second command while the event is recent,
then try it again after ten seconds.

```sh
curl -N http://127.0.0.1:8000/events
curl -N -H "Last-Event-ID: $last" http://127.0.0.1:8000/events
```

A recent ID continues at the next event. A stale ID gets a `reset`
followed by the retained readings. Each connection ends after 12
writes. A browser's EventSource reconnects automatically and includes
its last ID. Stop the example with Ctrl+C.

1. The sampling task calls [sse.publish](api/sse.md#keep-a-bounded-history)
   and stores an immutable snapshot in a [shared slot](api/task.md#publish-a-value-only-if-it-is-still-current).
2. Each [subscription](api/http_stream.md#follow-a-live-publisher)
   reads that slot independently after writing its previous chunk.
   A slow connection never controls the sampling clock.
3. A new publisher uses a fresh UUID. Reconnecting after a restart gives
   the same explicit reset as falling behind. In an application that
   stores changes, reload a snapshot on reset before applying more changes.

## Reconnect a second editor

[Shared Notes](../examples/web/shared_notes.rv) opens two WebSocket
connections on a temporary loopback port. Run the example and its tests
from the repository root.

```sh
rustv run examples/web/shared_notes.rv
rustv test examples/web/shared_notes.rv
```

The program prints the final version and line.

```text
Desk and tablet at revision 6
Plan a trip to 東京!
```

The tablet misses an acknowledgment. A third pending edit exceeds
the reader's limit, so the desk continues alone. The tablet reconnects,
restores a saved line and replays the missing suffix. Both readers
then apply the final exclamation mark. Try changing the first
`room_read` limit in [the palette lesson](index.html#play/room-pages)
to experiment with paging in the browser.

In a server, pair each saved document with its [room cursor](api/webapp.md#resume-a-shared-document).
If edits have already expired, supply a fresh snapshot before resuming.

## Receive a delivery in Parcel

[Parcel](../examples/web/parcel.rv) creates a new folder for each delivery. It listens on a temporary loopback port. Use a destination you control. Leave the server running while you open its printed address in your browser.

```sh
build/rustv1 run examples/web/parcel.rv -- build/inbox
```

![Parcel with a multiple-file picker and a Save delivery button](assets/parcel.png)

Choose up to 16 files and press **Save delivery**. The 64 MiB budget includes the multipart headers and boundaries, so leave a little room for them. A receipt shows the original names, assigned filenames, sizes and SHA-256 checksums. You can reload that page without submitting the files again.

Every successful delivery creates a `parcel-` directory under `build/inbox`. It contains `receipt.json`, `file-1.bin`, `file-2.bin` and so on. Parcel uses the submitted filenames only in the receipt. Two files with the same original name stay separate. The server keeps recent receipt pages in memory. The saved folders remain after Ctrl+C.

### Send a file from the terminal

In another terminal, set `INBOX` to the exact URL printed on startup. To send one file without a multipart envelope, append `/put`. A raw PUT can use all 64 MiB.

```sh
printf 'Lake survey\n' > sample.txt
curl --fail --upload-file sample.txt "$INBOX/put"
```

The server returns a JSON receipt. Retrying a completed upload creates another folder. Check the destination first if the connection closed while waiting for the reply.

### How publication works

[http.serve_uploads](api/http.md#stream-an-upload) checks the body budget, passes the headers to the application and waits for each write before reading the next block. For browser uploads, [multipart.feed](api/multipart.md#process-a-body-in-chunks) produces file pieces. Each completed file goes in a [temporary directory](api/fs.md#publish-a-complete-directory) beside the destination.

Only after the HTTP message and multipart form are complete does Parcel check the files, write the receipt and publish the whole directory with `fs.publish_dir`. If an upload ends early, the staged files are discarded. A successful save does not check whether a file is safe to open. Keep untrusted uploads separate from programs and configuration.

## Resume with Waypoint and Carry

[Waypoint](../examples/web/waypoint.rv) accepts files up to 256 MiB from local [tus 1.0](https://tus.io/protocols/resumable-upload) clients. [Carry](../examples/web/carry.rv) sends one MiB at a time. Try pausing after a single chunk and restarting both programs.

Start Waypoint in a terminal. Use a dedicated directory on a filesystem that supports publishing a directory without replacing another.

```sh
build/rustv1 run examples/web/waypoint.rv -- build/waypoint 8246
```

Copy the printed address into `STATION` in a second terminal. The random part belongs to this directory and survives restarts. Keep the address, receipts and download links private. The example listens only on loopback and rejects browser requests that carry an Origin header. It does not authenticate local clients.

Use a file larger than one MiB. This example sends the compiler executable itself. The last argument limits this run to one chunk.

```sh
STATION='http://127.0.0.1:8246/replace-with-the-printed-key/files'
build/rustv1 run examples/web/carry.rv -- "$STATION" build/rustv1 build/receipt.json 1
```

Carry creates a receipt with the assigned upload path, file length and SHA-256 digest. A successful first run pauses at byte 1048576. Stop Waypoint with Ctrl+C and start it again using the same directory. Omit the chunk count to finish the transfer.

```sh
build/rustv1 run examples/web/carry.rv -- "$STATION" build/rustv1 build/receipt.json
```

Check the starting offset. Carry asks Waypoint for the saved count, checks the receipt and seeks to that byte. Repeat the command after a lost reply. A changed file or a different station fails before new bytes are sent. If the port changed, use the newly printed station address. To send a different file, choose a fresh receipt name.

Copy the final `/content` link into `DOWNLOAD` and compare the bytes.

```sh
curl -fsS "$DOWNLOAD" -o build/copy
cmp build/rustv1 build/copy
```

### What survives a restart

[http.tus_store](api/http.md#store-resumable-uploads) assigns an ID and stores metadata in `upload.json`. A numbered directory contains one committed PATCH, with `body` and `extent.json` published together. Competing uploads to the same position cannot both publish. The first complete directory wins. GET and HEAD on the download path reject unfinished files. Completed files support ranges across chunk boundaries.

Keep the folder under application control. The server treats the supplied digest as metadata. Use an independent comparison when integrity matters. Successful and abandoned uploads consume disk space until removed. Stop the server before clearing its dedicated folder. Deleting `station.txt` changes the station identity and invalidates existing receipts.

## Receive a file

Serve a file in one terminal. In another terminal, replace the example URL with the one printed by the server.

```sh
build/rustv1 run examples/web/download.rv -- README.md
```

```sh
build/rustv1 run examples/web/receive.rv -- http://127.0.0.1:8000/download copy.md
cmp README.md copy.md
```

[Receive](../examples/web/receive.rv) accepts the loopback server's exact URL form. It asks for one response and a closed connection, reads in blocks of up to 64 KiB and passes each block to [http_stream.receive](api/http_stream.md#read-a-response). It allows 256 MiB, five seconds per read and two minutes for the read loop.

A complete download requires HTTP 200, explicit framing and no content encoding. Any unexpected bytes before the connection closes fail the transfer. [io.with_writer](api/io.md) discards the staged copy when parsing or reading fails. Stop the server with Ctrl+C.

For general HTTP clients, including HTTPS, use [std http](api/http.md). This example demonstrates the codec on a local socket.

## Pack sprites in Cutline

[Cutline](../examples/web/cutline.rv) turns a PNG into a sprite sheet. Run the local editor and open the printed loopback address. It starts with eight sea creatures drawn in RustV. Pass a file after `--` to start with your own artwork.

```sh
build/rustv1 run examples/web/cutline.rv
```

![Cutline showing the original sea creatures, the packed atlas and the download controls](assets/cutline.png)

1. Pick **Alpha islands** to separate shapes by transparency. Lower **Alpha cutoff** to include faint edges or raise **Min. area** to ignore small flecks. Turn off **Join diagonal pixels** to separate shapes touching at a corner.
2. For a strip of animation frames, choose **Regular grid** instead. Set columns, rows, outer inset and gap. Each cell must contain a whole number of pixels in each direction. **Single sprite** keeps one frame.
3. Choose **Trim empty borders** to remove transparent margins. Cutline remembers the offsets so the animation keeps its alignment. **Extrude** copies edge pixels around a frame. **Padding** leaves space between frames.
4. Press **Pack sheet**. Compare the source and output. Toggle **Balance sheet sides** to compare a compact shape with the smallest area found by the packer. Choose a frame name to download that sprite on its original canvas.

**Download RVAT** saves a self-contained [atlas](api/atlas.md). **Sheet PNG** and **JSON** give the image and coordinates separately. **Directory** saves the binary frame table for use with decoded RGBA pixels. Try the result in [Reef Roll](lantern.md#play-reef-roll).

To rebuild the original game art without opening the editor, redirect the starter export to a file.

```sh
build/rustv1 build examples/web/cutline.rv -o build/cutline
build/cutline --starter > build/reef_roll.rvat
cmp build/reef_roll.rvat examples/lantern/reef_roll.rvat
```

A PNG can use up to 4 MiB and 1,048,576 pixels, with neither side above 2,048. Keep at most 256 frames and fit the packed sheet within 2,048 × 2,048. A failed upload leaves your previous sheet available.

Cutline keeps a single project in memory. A second tab can display an older revision. If a save reports a conflict, reopen the printed address. Download the files you want before repacking or stopping the server with Ctrl+C.

## Compare a recording in Listening Room

Run [Listening Room](../examples/web/listening_room.rv) with the full SDK and open the printed loopback address. The app serves ordinary HTML, CSS, inline SVG and browser audio controls. It starts with a file picker. You can also supply your own WAV on the command line.

```sh
build/rustv1 run examples/web/listening_room.rv
# Or start with a local file
build/rustv1 run examples/web/listening_room.rv -- recording.wav
```

![Listening Room with a local recording picker and an empty studio](assets/listening-room.png)

Choose a mono or stereo **16-bit PCM WAV** at 8–96 kHz. The source file can be up to 8 MiB and contain at most 2,097,152 samples across all channels. At 48 kHz in stereo that's about 21.8 seconds. Choose **Compare filters** to see the original spectrum, a 350 Hz low-pass version and a 1.3 kHz high-pass version. Each filter runs separately per channel. All three players share one gain, reduced if a peak would clip. Choose **Save WAV** on any version to keep it.

The RustV handler checks the printed host and the form's origin. It ignores the uploaded filename and reads the file through a temporary path. A bad upload leaves the previous session available. Only the latest successful comparison stays in memory. It is shared by everyone who can reach this local process. A new comparison can make a previous page's player links expire. Stop the server with Ctrl+C.

The [media helpers](api/html.md#play-a-recording) supply controls and [waveforms](api/html.md#draw-a-waveform). Each comparison gets a new version ID. Each WAV uses its versioned path as its ETag. The [download handler](api/http_stream.md#resume-a-download) responds to range and conditional requests, so the players can seek without a browser script.
