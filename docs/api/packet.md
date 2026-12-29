# Build and read network packets

Import `use std packet;` to build and parse the frames a small network stack exchanges: Ethernet II with an optional 802.1Q VLAN tag, ARP for IPv4, IPv4 with options and fragments, IPv6, ICMP, ICMPv6, UDP and TCP. Parsers check lengths and checksums, and builders fill them in, so a kernel driver or a test harness only handles the fields it cares about. `pcap` and `pcap_file` read and write classic capture files that Wireshark and tcpdump open. The [module is written in RustV](../../core/packet/packet.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly. It does not open sockets; use [`std net`](net.md) for that.

MAC addresses are 6-byte `bytes` and IP addresses are 4 or 16 bytes. `mac` and `address` parse their text forms and return `none()` for invalid text. Every multi-byte field is an `int` in host order, and the builders reject values that do not fit their field.

| Layer | Record | Parse | Build |
| --- | --- | --- | --- |
| Ethernet II, 802.1Q | `packet.Ethernet` | `ethernet(frame)` | `ethernet_frame(Ethernet)` |
| ARP for IPv4 | `packet.Arp` | `arp(data)` | `arp_packet(Arp)` |
| IPv4 | `packet.Ipv4` | `ipv4(data)` | `ipv4_packet(Ipv4)`, `make_ipv4`, `fragment`, `reassemble` |
| IPv6 | `packet.Ipv6` | `ipv6(data)` | `ipv6_packet(Ipv6)`, `make_ipv6` |
| UDP | `packet.Udp` | `udp(data, source, destination)` | `udp_datagram(Udp, source, destination)` |
| TCP | `packet.Tcp`, `packet.TcpOption` | `tcp(data, source, destination)`, `tcp_options` | `tcp_segment(Tcp, source, destination)`, `make_tcp`, `tcp_option_bytes` |
| ICMP, ICMPv6 | `packet.Icmp` | `icmp(data)`, `icmpv6(data, source, destination)` | `icmp_message(Icmp)`, `icmpv6_message(Icmp, source, destination)` |
| pcap capture | `packet.Capture`, `packet.Record` | `pcap(file)` | `pcap_file(Capture)` |

UDP, TCP and ICMPv6 checksums cover a pseudo-header with the IP addresses, so their functions take the source and destination addresses and choose IPv4 or IPv6 by their length.

## Send and receive a datagram

Build from the inside out: the UDP datagram, the IPv4 packet that carries it and the Ethernet frame. Parse from the outside in. `summary` describes a frame on one line in the style of `tcpdump -n`.

```rustv
use std packet;
use std bytes;
use std encoding;

fn main() -> result<unit> {
    let mine = option_ok_or(packet.mac("02:00:00:00:00:02"), "bad MAC address")?;
    let router = option_ok_or(packet.mac("02:00:00:00:00:01"), "bad MAC address")?;
    let source = option_ok_or(packet.address("10.9.0.2"), "bad IP address")?;
    let destination = option_ok_or(packet.address("10.9.0.1"), "bad IP address")?;

    let datagram = packet.udp_datagram(packet.Udp(40000, 7, b"hello"), source, destination)?;
    let ip = packet.ipv4_packet(packet.make_ipv4(17, source, destination, datagram))?;
    let frame = packet.ethernet_frame(packet.Ethernet(router, mine, none(), 0x0800, ip))?;
    print(f"{bytes.len(frame)} bytes: {packet.summary(frame)}");
    print(encoding.hex(frame[14..47]));

    let outer = packet.ethernet(frame)?;
    let header = packet.ipv4(outer.payload)?;
    let expected = packet.Ipv4(0, 0, 0, true, false, 0, 64, 17, source, destination, b"", datagram);
    print(f"expected header: {header == expected}, checksum: {packet.checksum(ip[..20])}");
    let back = packet.udp(header.payload, header.source, header.destination)?;
    print(f"{packet.mac_text(outer.source)} {packet.address_text(header.source)}:{back.source_port} ttl {header.ttl}: {encoding.text(back.payload)?}");

    let mut damaged = frame;
    damaged[44] = damaged[44] ^ 1;
    let inner = packet.ipv4(packet.ethernet(damaged)?.payload)?;
    if let err(problem) = packet.udp(inner.payload, inner.source, inner.destination) { print(problem); }
    print(packet.summary(damaged));
    ok(())
}
```

```text
60 bytes: IP 10.9.0.2.40000 > 10.9.0.1.7: UDP, length 5
4500002100004000401126b80a0900020a0900019c400007000d0ba668656c6c6f
expected header: true, checksum: 0
02:00:00:00:00:02 10.9.0.2:40000 ttl 64: hello
UDP checksum does not match
IP 10.9.0.2 > 10.9.0.1: UDP checksum does not match
```

`ethernet_frame` pads short frames with zeros to the 60-byte Ethernet minimum, and `ipv4` ignores bytes after the IPv4 total length, so the padding never reaches the datagram.

### `packet.Ethernet`

An Ethernet II frame without its frame check sequence: `bytes destination`, `bytes source`, `option<int> vlan`, `int ethertype` and `bytes payload`. `vlan` holds the whole 16-bit 802.1Q tag control field (priority, drop eligibility and VLAN ID) when the frame is tagged. Common EtherTypes are `0x0800` for IPv4, `0x0806` for ARP and `0x86dd` for IPv6.

### `packet.Ipv4`

An IPv4 packet: `int dscp`, `int ecn`, `int identification`, `bool dont_fragment`, `bool more_fragments`, `int fragment_offset` in bytes, `int ttl`, `int protocol`, `bytes source`, `bytes destination`, `bytes options` and `bytes payload`. Protocol numbers include 1 for ICMP, 6 for TCP and 17 for UDP. The header length, total length and checksum are computed when the packet is built.

### `packet.Udp`

A UDP datagram: `int source_port`, `int destination_port` and `bytes payload`.

### `packet.checksum`

`checksum(bytes data) -> int` returns the 16-bit Internet checksum of RFC 1071: the one's complement of the one's complement sum of the big-endian 16-bit words, with an odd final byte padded by a zero. A header that already contains its checksum sums to 0.

### `packet.mac`

`mac(text value) -> option<bytes>` parses six two-digit hexadecimal groups separated by `:` or `-`, in either case.

### `packet.mac_text`

`mac_text(bytes address) -> text` writes lowercase hexadecimal octets separated by colons, as in `02:00:5e:10:00:0a`.

### `packet.address`

`address(text value) -> option<bytes>` parses a dotted IPv4 address into 4 bytes or an IPv6 address into 16 bytes, with the rules of [`url.ip`](url.md).

### `packet.address_text`

`address_text(bytes value) -> text` writes 4 bytes in dotted form and 16 bytes in the canonical IPv6 form of RFC 5952, such as `2001:db8::1`. Other lengths are written as hexadecimal.

### `packet.ethernet`

`ethernet(bytes frame) -> result<packet.Ethernet>` reads the addresses, an optional 802.1Q tag and the EtherType. It fails for frames shorter than the header and for IEEE 802.3 frames, whose type field is a length below `0x0600`. The payload keeps any padding.

### `packet.ethernet_frame`

`ethernet_frame(packet.Ethernet frame) -> result<bytes>` writes the frame and pads it with zeros to 60 bytes. It fails unless both addresses are 6 bytes and the EtherType is from `0x0600` through `0xffff`; set `vlan` rather than writing EtherType `0x8100` yourself.

### `packet.make_ipv4`

`make_ipv4(int protocol, bytes source, bytes destination, bytes payload) -> packet.Ipv4` fills in the usual values: TTL 64, identification 0, the don't-fragment flag set and no options.

### `packet.ipv4`

`ipv4(bytes packet) -> result<packet.Ipv4>` checks the version, the header length, the total length and the header checksum. Bytes after the total length, such as Ethernet padding, are ignored, and the reserved flag bit is not kept.

### `packet.ipv4_packet`

`ipv4_packet(packet.Ipv4 packet) -> result<bytes>` writes the header with its lengths and checksum, followed by the payload. Options must be a multiple of 4 bytes, at most 40, and the fragment offset a multiple of 8.

### `packet.udp`

`udp(bytes segment, bytes source, bytes destination) -> result<packet.Udp>` checks the UDP length and the checksum over the pseudo-header. A checksum of 0 means none over IPv4 and is rejected over IPv6. Bytes after the UDP length are ignored.

### `packet.udp_datagram`

`udp_datagram(packet.Udp datagram, bytes source, bytes destination) -> result<bytes>` writes the datagram with its length and checksum, sending a computed checksum of 0 as `0xffff`.

### `packet.summary`

`summary(bytes frame) -> text` describes a frame on one line in the style of `tcpdump -n`, with absolute TCP sequence numbers and TCP flags written as `S`, `F`, `R`, `P`, `U`, `E`, `W` and `.` for ACK. An 802.1Q tag adds a `vlan N,` prefix, a non-first IPv4 fragment is shown as `fragment id N, offset N, length N`, and a header that fails to parse is shown with its error.

## Answer ARP and ping

A network stack has to answer two requests before anything else works: an ARP request asking which MAC address owns its IPv4 address, and an ICMP echo request.

```rustv
use std packet;

// The reply to an ARP request for `me` or an ICMP echo request sent to it.
fn reply(bytes frame, bytes mac, bytes me) -> result<option<bytes>> {
    let outer = packet.ethernet(frame)?;
    if outer.ethertype == 0x0806 {
        let request = packet.arp(outer.payload)?;
        if request.operation != 1 || request.target_ip != me { return ok(none()); }
        let answer = packet.arp_packet(packet.Arp(2, mac, me, request.sender_mac, request.sender_ip))?;
        return ok(some(packet.ethernet_frame(packet.Ethernet(request.sender_mac, mac, none(), 0x0806, answer))?));
    }
    if outer.ethertype != 0x0800 { return ok(none()); }
    let header = packet.ipv4(outer.payload)?;
    if header.protocol != 1 || header.destination != me { return ok(none()); }
    let ping = packet.icmp(header.payload)?;
    if ping.kind != 8 { return ok(none()); }
    let pong = packet.icmp_message(packet.Icmp(0, 0, ping.rest, ping.payload))?;
    let back = packet.ipv4_packet(packet.make_ipv4(1, me, header.source, pong))?;
    ok(some(packet.ethernet_frame(packet.Ethernet(outer.source, mac, none(), 0x0800, back))?))
}

fn main() -> result<unit> {
    let mac = option_ok_or(packet.mac("02:00:00:00:00:01"), "bad MAC address")?;
    let me = option_ok_or(packet.address("10.9.0.1"), "bad IP address")?;
    let peer_mac = option_ok_or(packet.mac("02:00:00:00:00:02"), "bad MAC address")?;
    let peer = option_ok_or(packet.address("10.9.0.2"), "bad IP address")?;

    let who_has = packet.arp_packet(packet.Arp(1, peer_mac, peer, hex"000000000000", me))?;
    let asked = packet.ethernet_frame(packet.Ethernet(hex"ffffffffffff", peer_mac, none(), 0x0806, who_has))?;
    let ping = packet.icmp_message(packet.Icmp(8, 0, (7 << 16) | 1, b"are you there?"))?;
    let pinged = packet.ethernet_frame(packet.Ethernet(mac, peer_mac, none(), 0x0800,
        packet.ipv4_packet(packet.make_ipv4(1, peer, me, ping))?))?;
    for frame in [asked, pinged] {
        print(packet.summary(frame));
        if let some(answer) = reply(frame, mac, me)? { print(f"  {packet.summary(answer)}"); }
    }
    let from = option_ok_or(packet.address("fd00::2"), "bad IPv6 address")?;
    let to = option_ok_or(packet.address("fd00::1"), "bad IPv6 address")?;
    let echo = packet.Icmp(128, 0, (7 << 16) | 2, b"are you there?");
    let message = packet.icmpv6_message(echo, from, to)?;
    print(f"IPv6 echo verified: {packet.icmpv6(message, from, to)? == echo}");
    ok(())
}
```

```text
ARP, Request who-has 10.9.0.1 tell 10.9.0.2, length 46
  ARP, Reply 10.9.0.1 is-at 02:00:00:00:00:01, length 46
IP 10.9.0.2 > 10.9.0.1: ICMP echo request, id 7, seq 1, length 22
  IP 10.9.0.1 > 10.9.0.2: ICMP echo reply, id 7, seq 1, length 22
IPv6 echo verified: true
```

The ARP length is the Ethernet payload, including the padding that makes the frame 60 bytes.

### `packet.Arp`

An ARP message for IPv4 over Ethernet: `int operation` (1 for a request, 2 for a reply), `bytes sender_mac`, `bytes sender_ip`, `bytes target_mac` and `bytes target_ip`.

### `packet.arp`

`arp(bytes packet) -> result<packet.Arp>` reads a 28-byte ARP message and fails for other hardware or protocol types. Later bytes are ignored.

### `packet.arp_packet`

`arp_packet(packet.Arp message) -> result<bytes>` writes the 28-byte message. It fails unless the MAC addresses are 6 bytes and the IP addresses are 4 bytes.

### `packet.Icmp`

An ICMP or ICMPv6 message: `int kind`, `int code`, the 32-bit `int rest` of the header and `bytes payload`. For echo requests (`kind` 8, or 128 in ICMPv6) and replies (0, or 129), `rest` holds the identifier in its high 16 bits and the sequence number in its low 16 bits.

### `packet.icmp`

`icmp(bytes message) -> result<packet.Icmp>` checks the length and the checksum of an ICMP message for IPv4.

### `packet.icmp_message`

`icmp_message(packet.Icmp message) -> result<bytes>` writes an ICMP message with its checksum.

### `packet.icmpv6`

`icmpv6(bytes message, bytes source, bytes destination) -> result<packet.Icmp>` checks an ICMPv6 message against the IPv6 pseudo-header of its 16-byte addresses.

### `packet.icmpv6_message`

`icmpv6_message(packet.Icmp message, bytes source, bytes destination) -> result<bytes>` writes an ICMPv6 message with its checksum. Neighbor discovery messages also need a hop limit of 255 in their IPv6 header.

## Split and capture fragments

A packet longer than the link MTU travels as fragments unless its don't-fragment flag is set. `fragment` splits it and `reassemble` joins the pieces in any order. `pcap_file` records frames for Wireshark.

```rustv
use std packet;
use std bytes;

fn main() -> result<unit> {
    let mac = option_ok_or(packet.mac("02:00:00:00:00:01"), "bad MAC address")?;
    let peer_mac = option_ok_or(packet.mac("02:00:00:00:00:02"), "bad MAC address")?;
    let source = option_ok_or(packet.address("10.9.0.2"), "bad IP address")?;
    let destination = option_ok_or(packet.address("10.9.0.1"), "bad IP address")?;
    let data = option_unwrap_or(bytes.from_octets([for i in 0..3000 { i % 256 }]), b"");
    let datagram = packet.udp_datagram(packet.Udp(40000, 9, data), source, destination)?;
    let mut big = packet.make_ipv4(17, source, destination, datagram);
    big.identification = 4242;
    if let err(problem) = packet.fragment(big, 1500) { print(problem); }

    big.dont_fragment = false;
    let pieces = packet.fragment(big, 1500)?;
    for piece in pieces {
        print(f"offset {piece.fragment_offset}: {bytes.len(piece.payload)} bytes, more fragments {piece.more_fragments}");
    }
    print(f"reassembled: {packet.reassemble([pieces[2], pieces[0], pieces[1]])? == big}");
    if let err(problem) = packet.reassemble([pieces[0], pieces[2]]) { print(problem); }

    let frames = [for piece in pieces {
        packet.ethernet_frame(packet.Ethernet(mac, peer_mac, none(), 0x0800, packet.ipv4_packet(piece)?))?
    }];
    let records = [for i in 0..list_len(frames) { packet.Record(1700000000, 250 * i, bytes.len(frames[i]), frames[i]) }];
    let file = packet.pcap_file(packet.Capture(1, 65535, false, records))?;
    print(f"capture: {bytes.len(file)} bytes");
    for record in packet.pcap(file)?.records {
        print(f"{record.seconds} +{record.fraction}us {packet.summary(record.data)}");
    }
    ok(())
}
```

```text
the packet is longer than the 1500-byte MTU and must not be fragmented
offset 0: 1480 bytes, more fragments true
offset 1480: 1480 bytes, more fragments true
offset 2960: 48 bytes, more fragments false
reassembled: true
the fragment at byte 1480 is missing
capture: 3182 bytes
1700000000 +0us IP 10.9.0.2 > 10.9.0.1: fragment id 4242, offset 0, length 1480
1700000000 +250us IP 10.9.0.2 > 10.9.0.1: fragment id 4242, offset 1480, length 1480
1700000000 +500us IP 10.9.0.2 > 10.9.0.1: fragment id 4242, offset 2960, length 48
```

### `packet.fragment`

`fragment(packet.Ipv4 packet, int mtu) -> result<list<packet.Ipv4>>` returns the packet itself when it fits in `mtu` bytes. Otherwise it splits the payload as RFC 791 describes: every fragment except the last carries a multiple of 8 bytes, and the last uses all the room left, as Linux does. The first fragment keeps every option and later ones keep only the options whose copy flag is set. A fragment can be split again. It fails when the don't-fragment flag is set, when the MTU is below the IPv4 minimum of 68 bytes, when an option has a bad length or when a fragment followed by more fragments does not carry a positive multiple of 8 bytes.

### `packet.reassemble`

`reassemble(list<packet.Ipv4> fragments) -> result<packet.Ipv4>` joins the fragments of one packet in any order and keeps the header at offset zero. Fragments with the same offset, payload and more-fragments flag count once. It fails when the fragments have different identifications, protocols or addresses, when one is missing, when two otherwise overlap, when a fragment followed by more fragments does not carry a positive multiple of 8 bytes or when the result is longer than 65,535 bytes.

### `packet.Capture`

A capture file: `int link_type` (1 for Ethernet, 101 for raw IP), `int snap_length`, `bool nanoseconds` and `list<packet.Record> records`.

### `packet.Record`

One captured frame: `int seconds` since 1970, `int fraction` in microseconds or nanoseconds, the `int original_length` on the wire and the captured `bytes data`.

### `packet.pcap`

`pcap(bytes file) -> result<packet.Capture>` reads a classic pcap file in either byte order with microsecond or nanosecond timestamps. It fails for pcapng files, other versions and truncated records.

### `packet.pcap_file`

`pcap_file(packet.Capture capture) -> result<bytes>` writes a little-endian pcap 2.4 file. It fails when a record is longer than the snap length or than its original length, or when a fraction is a whole second or more.

## Inspect a TCP handshake

Build a SYN and a SYN-ACK in memory without opening a connection. TCP options follow the fixed header. `tcp_option_bytes` writes them with the end-of-list padding, and `tcp_options` reads them back.

```rustv
use std packet;
use std encoding;

fn main() -> result<unit> {
    let client = option_ok_or(packet.address("fd00::2"), "bad IP address")?;
    let server = option_ok_or(packet.address("fd00::1"), "bad IP address")?;
    let options = packet.tcp_option_bytes([packet.TcpOption(2, hex"05a0"), packet.TcpOption(4, hex""),
        packet.TcpOption(1, hex""), packet.TcpOption(3, hex"07")])?;
    print(encoding.hex(options));
    let syn = packet.Tcp(40000, 443, 1000, 0, 2, 65535, 0, options, b"");
    let segment = packet.tcp_segment(syn, client, server)?;
    let ip = packet.ipv6_packet(packet.make_ipv6(6, client, server, segment))?;
    let frame = packet.ethernet_frame(packet.Ethernet(hex"020000000001", hex"020000000002", some(100), 0x86dd, ip))?;
    print(packet.summary(frame));

    let header = packet.ipv6(packet.ethernet(frame)?.payload)?;
    let back = packet.tcp(header.payload, header.source, header.destination)?;
    for option in packet.tcp_options(back.options)? {
        if option.kind == 2 { print(f"maximum segment size {(option.data[0] << 8) | option.data[1]}"); }
        if option.kind == 3 { print(f"window scale {option.data[0]}"); }
        if option.kind == 4 { print("selective acknowledgments permitted"); }
    }
    let reply = packet.make_tcp(443, 40000, 77000, back.sequence + 1, 0x12, b"");
    let answer = packet.ipv6_packet(packet.Ipv6(0, 0, 6, 64, server, client, packet.tcp_segment(reply, server, client)?))?;
    print(packet.summary(packet.ethernet_frame(packet.Ethernet(hex"020000000002", hex"020000000001", none(), 0x86dd, answer))?));
    ok(())
}
```

```text
020405a00402010303070000
vlan 100, IP6 fd00::2.40000 > fd00::1.443: Flags [S], seq 1000, win 65535, length 0
maximum segment size 1440
selective acknowledgments permitted
window scale 7
IP6 fd00::1.443 > fd00::2.40000: Flags [S.], seq 77000, ack 1001, win 65535, length 0
```

### `packet.Tcp`

A TCP segment: `int source_port`, `int destination_port`, `int sequence`, `int acknowledgment`, `int flags`, `int window`, `int urgent`, `bytes options` and `bytes payload`. `flags` holds the 12 bits after the data offset: FIN 1, SYN 2, RST 4, PSH 8, ACK 16, URG 32, ECE 64, CWR 128 and AE 256.

### `packet.TcpOption`

One TCP option: `int kind` and its `bytes data` without the kind and length bytes. Common kinds are 1 for no-operation, 2 for the maximum segment size, 3 for the window scale, 4 for selective acknowledgments permitted and 8 for timestamps.

### `packet.make_tcp`

`make_tcp(int source_port, int destination_port, int sequence, int acknowledgment, int flags, bytes payload) -> packet.Tcp` uses a window of 65535, no urgent pointer and no options.

### `packet.tcp`

`tcp(bytes segment, bytes source, bytes destination) -> result<packet.Tcp>` checks the data offset and the checksum over the pseudo-header. The whole of `segment` is the TCP segment, so pass the payload of the IP packet.

### `packet.tcp_segment`

`tcp_segment(packet.Tcp segment, bytes source, bytes destination) -> result<bytes>` writes the segment with its data offset and checksum. Options are padded with zeros to a multiple of 4 bytes and may not exceed 40.

### `packet.tcp_options`

`tcp_options(bytes options) -> result<list<packet.TcpOption>>` reads options up to the end-of-list option, keeping no-operation options so the list writes back to the same bytes. It fails for an option whose length runs past the end.

### `packet.tcp_option_bytes`

`tcp_option_bytes(list<packet.TcpOption> options) -> result<bytes>` writes the options and pads them with zeros to a multiple of 4 bytes. It fails for kind 0, data on a no-operation option or more than 40 bytes in all.

### `packet.Ipv6`

An IPv6 packet: `int traffic_class`, `int flow_label`, `int next_header`, `int hop_limit`, `bytes source`, `bytes destination` and `bytes payload`. Extension headers stay in the payload, and `next_header` names the first of them. ICMPv6 is 58.

### `packet.make_ipv6`

`make_ipv6(int next_header, bytes source, bytes destination, bytes payload) -> packet.Ipv6` uses a hop limit of 64 and a traffic class and flow label of 0.

### `packet.ipv6`

`ipv6(bytes packet) -> result<packet.Ipv6>` checks the version and the payload length and ignores later bytes.

### `packet.ipv6_packet`

`ipv6_packet(packet.Ipv6 packet) -> result<bytes>` writes the 40-byte header and the payload. It fails unless both addresses are 16 bytes, the flow label fits in 20 bits and the payload is at most 65,535 bytes.
