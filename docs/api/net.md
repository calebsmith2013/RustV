# Connect with TCP, UDP and WebSockets

Use `std net` in native programs. Each example below runs both ends on your machine. The address `127.0.0.1:0` asks the operating system for a free loopback port. Copies of a socket share one connection. Closing a handle wakes operations waiting on other copies.

The [standalone command SDK](../toolchain.md#build-a-standalone-command-sdk)
supports name resolution, TCP, UDP and plain WebSockets (`ws://`).
Use the full SDK or the [Linux service SDK](../toolchain.md#build-a-linux-service-sdk)
for TLS upgrades, server identities and `wss://` endpoints.
Plain sockets do not encrypt traffic.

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

Numeric IPv4 and IPv6 addresses are formatted directly, even at a zero timeout. Host names use the system resolver on a worker. The timeout bounds the wait and the resolver may finish later. Results are unique socket addresses in resolver order. Pass a host name or a numeric IP without a scheme or port. The port must fit in 0 through 65535. The last argument sets a millisecond timeout.

### `net.tcp_listen`

Bind a numeric address such as `127.0.0.1:0` or `[::1]:0`. A bracketed IPv6 address can include a numeric interface scope, as in `[fe80::1%3]:8080`. Read `address` and `port` from the returned listener to learn where it is listening.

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

## Upgrade TCP to verified TLS

This example checks the ownership rule on loopback without an external service. Verify that an empty server name closes the old connection.

```rustv
use std net;

fn main() -> result<unit> {
    let room = net.tcp_listen("127.0.0.1:0")?;
    let client = net.tcp_connect(room.address, 5000)?;
    let alias = client;
    let refused = is_err(net.tcp_start_tls(client, "", none(), 5000));
    let closed = is_err(net.tcp_write(alias, b"!", 5000));
    net.listener_close(room);
    if !refused || !closed { return err("expected retired connection"); }
    print("closed");
    ok(())
}
```

```text
closed
```

### `net.tcp_start_tls`

Pass an idle TCP connection, the expected DNS name or IP address, an optional trust anchor and a timeout from 1 through 300000 milliseconds. For immediate TLS, upgrade the new connection before sending application data. For protocols with a negotiation phase, read exactly the acceptance response first. The [database drivers](../databases.md#connect-with-verified-tls) handle their own negotiation.

`none()` uses the SDK's bundled Mozilla roots, including their name constraints. Rebuild the application with an updated SDK to pick up changes to those roots. `some(ca)` replaces them with one DER-encoded CA certificate of at most 65536 bytes. The client checks the certificate chain and server name. A private key is never required.

The call consumes the plaintext connection, including its aliases, even if verification fails. Never continue on the old handle. Use the returned connection for all later TCP reads, writes and close operations. Overlapping I/O, unread data buffered by the SDK or a second upgrade can cause a failure.

## Pin one server certificate

Use a pin when you can distribute the server certificate to every client through a trusted channel. This example checks that an empty pin fails and closes the plaintext socket.

```rustv
use std net;

fn main() -> result<unit> {
    let room = net.tcp_listen("127.0.0.1:0")?;
    let client = net.tcp_connect(room.address, 5000)?;
    let refused = is_err(net.tcp_start_tls_pinned(client, "localhost", b"", 5000));
    let closed = is_err(net.tcp_write(client, b"!", 5000));
    net.listener_close(room);
    if !refused || !closed { return err("expected rejected pin"); }
    print("pin rejected");
    ok(())
}
```

```text
pin rejected
```

### `net.tcp_start_tls_pinned`

Pass an idle TCP connection, the expected DNS name or IP address, the complete DER server certificate (1 to 65536 bytes) and a timeout from 1 through 300000 milliseconds. Obtain the certificate independently of the connection being authenticated. Never learn a pin by accepting an unverified first connection.

The pin replaces the issuer chain. Each connection must present that exact certificate, match the subject alternative name, pass validity and server key usage checks and prove possession of the private key. A CA certificate cannot authorize a different leaf. Session resumption is disabled. Distribute a new pin when the certificate changes, even when the server keeps its key.

As with `net.tcp_start_tls`, all copies of the original handle are retired on success or failure. Send credentials only over the returned connection.

## Start a SQL Server connection

The example uses an invalid timeout to exercise the boundary on loopback
without credentials or an external server.

```rustv
use std net;

fn main() -> result<unit> {
    let listener = net.tcp_listen("127.0.0.1:0")?;
    let client = net.tcp_connect(listener.address, 5000)?;
    let refused = is_err(net.tcp_start_tds_tls(client, "localhost", none(), 0));
    net.listener_close(listener);
    if refused { print("invalid timeout"); }
    ok(())
}
```

```text
invalid timeout
```

### `net.tcp_start_tds_tls`

Upgrade an idle TCP connection to a SQL Server TDS 7.x connection with
full-session TLS. Supply the same server name, trust anchor and timeout
as for `net.tcp_start_tls`. The upgrade consumes every plaintext alias on
success or failure. RustV sends a PRELOGIN offer and handles the framed TLS
exchange within one deadline. The result is ready for LOGIN7 and has no
database login yet. Prefer [`mssql.connect_tls`](mssql.md#query-sql-server-directly)
for SQL queries.

## Accept TLS connections

A server loads its own identity. The client separately decides which
authorities to trust. This example accepts two local peers, writes a
message to each and reloads the identity between them. Pass the paths
to a leaf certificate and its private key, both in DER format. Keep the
files outside the source tree.

```rustv
use std fs;
use std io;
use std net;

fn serve_one(net.Listener listener, net.ServerTls identity) -> result<unit> {
    let peer = option_ok_or(net.tcp_accept(listener,30000)?,"no client")?;
    let secure = net.tcp_server_tls(peer,identity,5000)?;
    defer net.tcp_close(secure);
    net.tcp_write(secure,b"Ready\n",5000)?;
    net.tcp_finish(secure,5000)
}

fn main() -> result<unit> {
    let files = args();
    if list_len(files) != 2 { return err("supply certificate and key paths"); }
    let identity = net.server_tls([fs.read_regular_bounded(files[0],65536)?],
        fs.read_regular_bounded(files[1],65536)?)?;
    let listener = net.tcp_listen("127.0.0.1:0")?;
    defer net.listener_close(listener);
    io.write_line(listener.address)?;
    serve_one(listener,identity)?;
    net.replace_tls(identity,[fs.read_regular_bounded(files[0],65536)?],
        fs.read_regular_bounded(files[1],65536)?)?;
    serve_one(listener,identity)
}
```

### `net.server_tls`

Build a shared server identity. Supply one to eight DER certificates,
leaf first, followed by any intermediate certificates. Each certificate
can use up to 65,536 bytes and the whole chain up to 131,072 bytes.
The matching private key must be unencrypted DER, up to 65,536 bytes.
The provider accepts supported PKCS#8, PKCS#1 and SEC1 keys. Restrict
access to the key file.

The provider parses the certificates and checks the key against the
leaf. Clients still check trust, validity dates and the server name.
This configuration accepts clients without a certificate. Use
[`net.server_mtls`](#require-client-certificates) to require one.

### `net.replace_tls`

Replace the configuration for future handshakes on every copy of the
identity. A failed replacement leaves the prior configuration available.
A connection that has taken its snapshot finishes with that configuration.
See [Room Desk](../web-forms.md#run-room-desk-over-https) for a reload
command and project settings.

### `net.tcp_server_tls`

Run a server handshake on a freshly accepted connection, with a deadline
of 1 through 300000 milliseconds. This consumes the shared plaintext
handle even on failure. Use only the returned connection, including for
`net.tcp_finish` and `net.tcp_close`. Run each handshake in a bounded
worker so an idle peer cannot delay subsequent accepts.

## Require client certificates

The server can restrict incoming connections to clients certified by
one private CA. The client independently verifies the server. Use separate
issuers for these roles and grant application permissions separately.
The example takes three paths to the client's server CA, leaf and key.
It checks the destination without opening a socket. With no arguments it
prints a usage hint.

```rustv
use std fs;
use std net;

fn serve(bytes leaf, bytes key, bytes clients) -> result<net.ServerTls> {
    net.server_mtls([leaf], key, clients)
}

fn upgrade(net.Connection raw, net.ClientTls client) -> result<net.Connection> {
    net.tcp_client_tls(raw, client, 5000)
}

fn main() -> result<unit> {
    let files = args();
    if list_len(files) != 3 {
        print("Supply server-ca.der client.der client-key.der");
        return ok(());
    }
    let ca = fs.read_regular_bounded(files[0], 65536)?;
    let leaf = fs.read_regular_bounded(files[1], 65536)?;
    let key = fs.read_regular_bounded(files[2], 65536)?;
    let client = net.client_tls("sql.example.org", some(ca), [leaf], key)?;
    if net.client_matches(client, "sql.example.org", some(ca)) {
        print("Configured for sql.example.org");
    }
    ok(())
}
```

```text
Supply server-ca.der client.der client-key.der
```

### `net.client_tls`

Create a reusable [client identity](../api-types.md#netclienttls) bound to a
DNS name or IP address and one server trust policy. Use `none()` for the
bundled roots or `some(ca)` for a single DER authority of at most 65,536
bytes. The names, issuer checks and key usage still have to pass during
the handshake. Supply the client leaf first, followed by any intermediate
certificates. The chain and private key have the same format and limits as
[`net.server_tls`](#accept-tls-connections). Load a new handle to change
the client identity.

### `net.client_matches`

Compare the exact hostname and optional authority bytes with the client's
configuration. This local check performs no I/O and does not compare ports.
Changing the case of a DNS name or switching between the bundled roots and
a private authority fails the comparison.

### `net.tcp_client_tls`

Upgrade an idle plaintext connection using the bound server name. The
timeout is 1 through 300000 milliseconds. The operation consumes the
plaintext stream and its aliases even on failure. The peer may request the
client chain. Have the service enforce that requirement and check the first
application response, since a server can still reject the client after
the local TLS handshake returns.

### `net.server_mtls`

Create a shared server identity with one required client CA in DER format
of at most 65,536 bytes. A missing client certificate, an untrusted issuer
or a server-only leaf fails the handshake. Pass this handle to
`net.tcp_server_tls` or the [HTTPS server](http.md).
`net.replace_tls` preserves the client policy while replacing the server
chain and key. To change the client CA, create a new server handle.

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

For several clients, [keep a shared history](webapp.md#resume-a-shared-document)
and track each connection separately. [Shared Notes](../../examples/web/shared_notes.rv)
combines `net.ws_text` and `net.ws_receive` with acknowledgments and replay.

Start a local server in a task. The client sends text and the server answers with a binary message. Use a `wss://` endpoint for a TLS connection to a remote server. This local example accepts non-browser clients without authentication. Keep it on loopback and authenticate clients before handling privileged messages.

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

Open a `ws://` or `wss://` URL. The timeout covers name resolution, connection and handshake. TLS uses the same bundled roots as [verified TCP](#upgrade-tcp-to-verified-tls). URL credentials and fragments return errors.

### `net.ws_accept`

Accept one plain WebSocket on a TCP listener. The timeout covers both accepting the connection and completing the handshake. Expiration returns `ok(none())`. A malformed handshake returns an error. The default server rejects every request with an `Origin` header, including requests from browser pages on the same machine. Existing applications that accept browsers must use `net.ws_accept_origin` and supply their allowed origin. Upgrade headers have a 64 KiB limit and up to 124 fields. The server accepts HTTP/1.1 GET requests with an origin-form target and WebSocket version 13. It does not negotiate subprotocols or extensions.

### `net.ws_accept_origin`

Accept one browser WebSocket only when it sends exactly one `Origin` header matching `allowed_origin` byte for byte. Supply a serialized HTTP or HTTPS origin such as `https://app.example:8443`, with no path, query, fragment, user information or trailing slash. Missing, duplicate, malformed and mismatched origins receive HTTP 400. Use authentication for user identity and authorization; an origin identifies the page that opened the socket.

### `net.ws_text`

Send one UTF-8 text message of up to 4 MiB. A failed or timed-out write closes the socket.

### `net.ws_binary`

Send one binary message of up to 4 MiB. This can carry any byte sequence, including a zero-length payload.

### `net.ws_receive`

Receive one [`net.Message`](../api-types.md#netmessage) with kind `text`, `binary` or `close`. Messages are limited to 4 MiB. Ping and pong frames are handled internally. A timeout returns `ok(none())` and preserves partial frames for the next receive. Fragmented text can split a UTF-8 character across frames. The size limit applies to the complete message. A close message ends the connection.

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

## Recognize a socket failure

Read from a local peer that finishes its output. A successful empty read indicates end of stream. A timed read with no data returns `none()`. Both outcomes are distinct from an error.

```rustv
use std error;
use std net;

fn main() -> result<unit> {
    let server = net.tcp_listen("127.0.0.1:0")?;
    let client = error.into_text(net.tcp_connect_detailed(server.address, 5000))?;
    let some(peer) = net.tcp_accept(server, 5000)? else { return err("accept timed out"); };
    net.tcp_finish(peer, 5000)?;
    let data = error.into_text(net.tcp_read_detailed(client, 16, 5000))?;
    if data == some(b"") { print("peer closed"); }
    net.tcp_close(peer);
    net.tcp_close(client);
    net.listener_close(server);
    ok(())
}
```

```text
peer closed
```

### `net.tcp_connect_detailed`

Connect within the given number of milliseconds. Use [`error.kind`](error.md#identify-a-system-failure) to distinguish `connection_refused` from `timed_out`. The original system error stays available through the cause chain.

### `net.tcp_read_detailed`

Return `ok(some(bytes))` for data or end of stream and `ok(none())` for a read timeout. A locally closed connection reports `closed`. Socket read failures retain their native cause.
