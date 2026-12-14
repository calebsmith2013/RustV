# Connect with TCP, UDP and WebSockets

Use `std net` in native programs. Each example below runs both ends on your machine. The address `127.0.0.1:0` asks the operating system for a free loopback port. Copies of a socket share one connection. Closing a handle wakes operations waiting on other copies.

## Send a byte over TCP

Resolve a host, open a connection and send a one-byte signal. A TCP read returns whatever is ready up to its limit. A larger message can span several reads. To exchange whole messages, [use a length prefix](#exchange-complete-messages).

```rustv
use std net;

fn main() -> result<unit> {
    let room = net.tcp_listen("127.0.0.1:0")?;
    let addresses = net.resolve("127.0.0.1", room.port, 5000)?;
    let client = net.tcp_connect(addresses[0], 5000)?;
    let some(server) = net.tcp_accept(room, 5000)? else { return err("No client"); };
    net.listener_close(room);

    net.tcp_write(client, b"!", 5000)?;
    net.tcp_finish(client, 5000)?;
    if let some(signal) = net.tcp_read(server, 1, 5000)? {
        if signal == b"!" { print("Ready"); }
    }
    net.tcp_close(server);
    net.tcp_close(client);
    return ok(());
}
```

### `net.resolve`

Resolve a host and port using the system resolver. Returns unique socket addresses in resolver order. Pass a host name or a numeric IP without a scheme or port. The port must fit in 0 through 65535. The last argument sets a millisecond timeout.

### `net.tcp_listen`

Bind a numeric address such as `127.0.0.1:0` or `[::1]:0`. Read `address` and `port` from the returned listener to learn where it is listening.

### `net.tcp_connect`

Connect to an address such as `localhost:9000`. The timeout includes address lookup. On timeout this returns an error.

### `net.tcp_accept`

Wait for one incoming connection. Returns `ok(none())` on timeout. Both the accepted connection and the client expose their local `address` and remote `peer`.

### `net.listener_close`

Stop accepting connections on all copies of a listener. Existing connections stay open.

### `net.tcp_read`

Wait for up to `limit` bytes. The limit must be 1 byte through 16 MiB. A timeout returns `ok(none())`. An orderly end of stream returns `ok(some(b""))`. Copies compete for the next bytes. Reads and writes can proceed concurrently.

### `net.tcp_write`

Write all bytes within the timeout. Concurrent writers take turns. A failed or timed-out write closes the connection because a prefix may already have been transmitted.

### `net.tcp_finish`

Finish writing and keep reading the peer's response. This sends an end-of-stream signal once buffered bytes have been delivered.

### `net.tcp_close`

Drop both halves of the connection. Other copies become unusable. Repeated calls are safe.

## Exchange datagrams

Each UDP datagram retains its boundary and the sender's address. Try sending two short messages to the same socket. They can arrive out of order or be lost, so the receiver always has a time limit.

```rustv
use std encoding;
use std net;

fn main() -> result<unit> {
    let sender = net.udp_bind("127.0.0.1:0")?;
    let inbox = net.udp_bind("127.0.0.1:0")?;
    net.udp_send(sender, inbox.address, b"Hello", 5000)?;
    let some(packet) = net.udp_receive(inbox, 5000)? else { return err("No packet"); };
    if packet.peer == sender.address { print(encoding.text(packet.data)?); }
    net.udp_close(sender);
    net.udp_close(inbox);
    return ok(());
}
```

### `net.udp_bind`

Bind a datagram socket to a numeric address and port. Use port zero for an automatically assigned port.

### `net.udp_send`

Send one datagram to a numeric socket address. Use `net.resolve` for a host name. The maximum payload is 65,507 bytes. A timeout returns an error. A successful send only confirms local acceptance.

### `net.udp_receive`

Receive one datagram including its `peer` address and `data`. An empty datagram is a valid message. A timeout returns `ok(none())`.

### `net.udp_close`

Close a shared datagram socket and wake waiting receivers.

## Exchange WebSocket messages

Start a local server in a task. The client sends text and the server answers with a binary message. Use a `wss://` endpoint for a TLS connection to a remote server. This local example accepts plain WebSocket connections without origin checks or authentication. Keep it on loopback.

```rustv
use std encoding;
use std net;
use std task;

fn reply(net.Listener room) -> result<unit> {
    let some(peer) = net.ws_accept(room, 5000)? else { return err("No connection"); };
    let some(request) = net.ws_receive(peer, 5000)? else { return err("No request"); };
    if request.kind != "text" { return err("Expected a greeting"); }
    net.ws_binary(peer, encoding.bytes(f"Hello, {request.text}"), 5000)?;
    let goodbye = net.ws_receive(peer, 5000)?;
    return ok(());
}

fn main() -> result<unit> {
    let room = net.tcp_listen("127.0.0.1:0")?;
    let jobs = task.group();
    task.submit(jobs, room, reply);
    let client = net.ws_connect(f"ws://{room.address}/hello", 5000)?;
    net.ws_text(client, "Ari", 5000)?;
    let some(answer) = net.ws_receive(client, 5000)? else { return err("No reply"); };
    print(encoding.text(answer.data)?);
    net.ws_close(client, 5000)?;
    if let some(result) = task.next(jobs)? { result?; }
    net.listener_close(room);
    return ok(());
}
```

### `net.ws_connect`

Open a `ws://` or `wss://` URL. The timeout covers name resolution, connection and handshake. TLS uses the WebPKI root certificates bundled with the SDK. URL credentials and fragments return errors.

### `net.ws_accept`

Accept one plain WebSocket on a TCP listener. The timeout covers both accepting the connection and completing the handshake. Expiration returns `ok(none())`. A malformed handshake returns an error.

### `net.ws_text`

Send one UTF-8 text message of up to 4 MiB. A failed or timed-out write closes the socket.

### `net.ws_binary`

Send one binary message of up to 4 MiB. This can carry any byte sequence, including a zero-length payload.

### `net.ws_receive`

Receive one [`net.Message`](../api-types.md#netmessage) with kind `text`, `binary` or `close`. Messages are limited to 4 MiB. Ping and pong frames are handled internally. A timeout returns `ok(none())`. A close message ends the connection.

### `net.ws_close`

Send a close frame and release the shared socket. The timeout bounds the send. The call does not wait for a reply.

## Exchange complete messages

Use the same length prefix at both ends. This loopback example sends a short message, then reads an exact number of bytes for the reply.

```rustv
use std net;
use std encoding;

fn main() -> result<unit> {
    let room = net.tcp_listen("127.0.0.1:0")?;
    let client = net.tcp_connect(room.address, 5000)?;
    let some(server) = net.tcp_accept(room, 5000)? else { return err("No player"); };
    net.tcp_send_frame(client, b"Ready", 5000)?;
    if let some(message) = net.tcp_receive_frame(server, 64, 5000)? {
        print(encoding.text(message)?);
    }
    net.tcp_write(server, b"OK", 5000)?;
    if let some(reply) = net.tcp_read_exact(client, 2, 5000)? {
        print(encoding.text(reply)?);
    }
    net.tcp_close(client);
    net.tcp_close(server);
    net.listener_close(room);
    return ok(());
}
```

### `net.tcp_send_frame`

Write a four-byte unsigned big-endian byte count followed by one payload of up to 16 MiB. Empty payloads are valid. Concurrent calls on the same connection serialize both writes together. A failed or timed-out write closes the stream because the peer may have received a partial message.

### `net.tcp_receive_frame`

Wait up to `milliseconds` for a complete message. Return `none()` on timeout and keep all partial bytes for a retry. End of stream or a payload over `limit` returns an error. The limit can be at most 16 MiB and excludes the header. An oversized header remains queued. Retry with a larger limit if appropriate, or close the connection.

### `net.tcp_read_exact`

Wait up to `milliseconds` for exactly `count` bytes, at most 16 MiB. A timeout returns `none()` and keeps partial bytes on the connection. A premature end is an error. Raw reads see buffered bytes first, including any unconsumed message header.
