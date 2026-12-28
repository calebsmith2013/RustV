# Harbor dashboard

Serve a live tide gauge on a loopback address chosen by the operating system.

```sh
rustv test
rustv run
```

Open the printed address in two browser tabs. Pause one feed, leave
the other open and resume. Both use the same sampled history. The server
can replay recent events or send a replacement snapshot when the saved
cursor is too old. Stop the server with Ctrl+C.

Edit `reading` to change the simulated data, `chart` for the HTML and
`respond` for the routes. The test checks reconnection without opening a
port. This example keeps its history in memory until the server stops.
