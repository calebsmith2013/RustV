# SPDX-License-Identifier: GPL-3.0-only
"""Check std packet against an independent codec and the Linux network stack.

The Python model packs headers with struct, computes the RFC 1071 checksum
over real pseudo-header bytes, prints addresses with ipaddress and repeats
the RFC 791 fragmentation rule. Random frames, some corrupted, must parse to
the same fields, rebuild to the same bytes and summarize to the same line.
Random pcap files and fragmentations must match as well.

When the test runs as root with unshare, ip and /dev/net/tun, it also opens
a TAP link in a private network namespace and exchanges frames built by
RustV with Linux: ARP, UDP over IPv4 and IPv6, ICMP and ICMPv6 echo, a SYN
to a closed TCP port and fragments in both directions. Linux must deliver or
answer every valid frame and drop the ones with a damaged checksum, and
RustV must accept every reply. All replies come from the kernel itself, not
from user sockets, which some sandboxes forbid to send.
"""
from pathlib import Path
import ipaddress
import os
import random
import shutil
import struct
import subprocess
import sys
import tempfile

CLIENT = r'''
use std packet;
use std bytes;
use std encoding;
use std io;

fn hx(bytes value) -> text { if bytes.len(value) == 0 { "-" } else { encoding.hex(value) } }

fn data(text value) -> result<bytes> { if value == "-" { ok(b"") } else { encoding.unhex(value) } }

fn addr(text value) -> result<bytes> {
    match packet.address(value) { some(octets) { ok(octets) } none() { err(f"bad address {value}") } }
}

fn hw(text value) -> result<bytes> {
    match packet.mac(value) { some(octets) { ok(octets) } none() { err(f"bad MAC address {value}") } }
}

fn transport(int protocol, bytes payload, bytes source, bytes destination) -> result<(text, bytes)> {
    let six = bytes.len(source) == 16;
    if protocol == 17 {
        let ok(d) = packet.udp(payload, source, destination) else { return err("udp:error"); };
        return ok((f"udp,{d.source_port},{d.destination_port},{hx(d.payload)}", packet.udp_datagram(d, source, destination)?));
    }
    if protocol == 6 {
        let ok(s) = packet.tcp(payload, source, destination) else { return err("tcp:error"); };
        let line = f"tcp,{s.source_port},{s.destination_port},{s.sequence},{s.acknowledgment},{s.flags},{s.window},{s.urgent},{hx(s.options)},{hx(s.payload)}";
        return ok((line, packet.tcp_segment(s, source, destination)?));
    }
    if protocol == 1 && !six {
        let ok(m) = packet.icmp(payload) else { return err("icmp:error"); };
        return ok((f"icmp,{m.kind},{m.code},{m.rest},{hx(m.payload)}", packet.icmp_message(m)?));
    }
    if protocol == 58 && six {
        let ok(m) = packet.icmpv6(payload, source, destination) else { return err("icmp6:error"); };
        return ok((f"icmp6,{m.kind},{m.code},{m.rest},{hx(m.payload)}", packet.icmpv6_message(m, source, destination)?));
    }
    ok((f"other,{hx(payload)}", payload))
}

fn network(int kind, bytes payload) -> result<(text, bytes)> {
    if kind == 0x0806 {
        let ok(m) = packet.arp(payload) else { return err("arp:error"); };
        let line = f"arp,{m.operation},{packet.mac_text(m.sender_mac)},{packet.address_text(m.sender_ip)},{packet.mac_text(m.target_mac)},{packet.address_text(m.target_ip)}";
        return ok((line, packet.arp_packet(m)?));
    }
    if kind == 0x0800 {
        let ok(p) = packet.ipv4(payload) else { return err("ip4:error"); };
        let head = f"ip4,{p.dscp},{p.ecn},{p.identification},{p.dont_fragment},{p.more_fragments},{p.fragment_offset},{p.ttl},{p.protocol},{packet.address_text(p.source)},{packet.address_text(p.destination)},{hx(p.options)}";
        if p.more_fragments || p.fragment_offset != 0 { return ok((f"{head}|frag,{hx(p.payload)}", packet.ipv4_packet(p)?)); }
        let (body, inner) = match transport(p.protocol, p.payload, p.source, p.destination) {
            ok(pair) { pair }
            err(problem) { return err(f"{head}|{problem}"); }
        };
        let mut again = p;
        again.payload = inner;
        return ok((f"{head}|{body}", packet.ipv4_packet(again)?));
    }
    if kind == 0x86dd {
        let ok(p) = packet.ipv6(payload) else { return err("ip6:error"); };
        let head = f"ip6,{p.traffic_class},{p.flow_label},{p.next_header},{p.hop_limit},{packet.address_text(p.source)},{packet.address_text(p.destination)}";
        let (body, inner) = match transport(p.next_header, p.payload, p.source, p.destination) {
            ok(pair) { pair }
            err(problem) { return err(f"{head}|{problem}"); }
        };
        let mut again = p;
        again.payload = inner;
        return ok((f"{head}|{body}", packet.ipv6_packet(again)?));
    }
    ok((f"other,{hx(payload)}", payload))
}

fn row(bytes frame) -> text {
    let ok(outer) = packet.ethernet(frame) else { return "eth:error"; };
    let vlan = match outer.vlan { some(tag) { f"{tag}" } none() { "-" } };
    let head = f"eth,{packet.mac_text(outer.destination)},{packet.mac_text(outer.source)},{vlan},{outer.ethertype}";
    let (body, inner) = match network(outer.ethertype, outer.payload) {
        ok(pair) { pair }
        err(problem) { return f"{head}|{problem}|-|-"; }
    };
    let mut rebuilt = outer;
    rebuilt.payload = inner;
    let ok(again) = packet.ethernet_frame(rebuilt) else { return f"{head}|{body}|rebuild:error|-"; };
    f"{head}|{body}|{encoding.hex(again)}|{packet.summary(frame)}"
}

fn fragments(int mtu, bytes data) -> text {
    let ok(whole) = packet.ipv4(data) else { return "ip4:error"; };
    let ok(pieces) = packet.fragment(whole, mtu) else { return "fragment:error"; };
    let mut out = list<text>();
    for piece in pieces {
        let ok(built) = packet.ipv4_packet(piece) else { return "build:error"; };
        push(out, encoding.hex(built));
    }
    let backwards = [for i in 0..list_len(pieces) { pieces[list_len(pieces) - 1 - i] }];
    let ok(joined) = packet.reassemble(backwards) else { return "reassemble:error"; };
    let ok(again) = packet.ipv4_packet(joined) else { return "build:error"; };
    f"{text_join(out, ",")}|{encoding.hex(again)}"
}

fn capture(bytes file) -> text {
    let ok(c) = packet.pcap(file) else { return "pcap:error"; };
    let records = [for r in c.records { f"{r.seconds},{r.fraction},{r.original_length},{hx(r.data)}" }];
    let again = match packet.pcap_file(c) { ok(out) { encoding.hex(out) } err(problem) { "write:error" } };
    f"{c.link_type},{c.snap_length},{c.nanoseconds}|{text_join(records, ";")}|{again}"
}

fn wrap(bytes from, bytes to, bytes source, bytes destination, int protocol, bytes inner, int hops) -> result<bytes> {
    if bytes.len(source) == 16 {
        let mut p = packet.make_ipv6(protocol, source, destination, inner);
        p.hop_limit = hops;
        return packet.ethernet_frame(packet.Ethernet(to, from, none(), 0x86dd, packet.ipv6_packet(p)?));
    }
    let mut p = packet.make_ipv4(protocol, source, destination, inner);
    p.ttl = hops;
    packet.ethernet_frame(packet.Ethernet(to, from, none(), 0x0800, packet.ipv4_packet(p)?))
}

fn command(text line) -> result<text> {
    let w = text_split(line, " ");
    let name = w[0];
    if name == "f" { return ok(row(data(w[1])?)); }
    if name == "g" { return ok(fragments(parse_int(w[1])?, data(w[2])?)); }
    if name == "p" { return ok(capture(data(w[1])?)); }
    if name == "arp" {
        let message = packet.Arp(parse_int(w[3])?, hw(w[4])?, addr(w[5])?, hw(w[6])?, addr(w[7])?);
        return ok(encoding.hex(packet.ethernet_frame(packet.Ethernet(hw(w[2])?, hw(w[1])?, none(), 0x0806, packet.arp_packet(message)?))?));
    }
    let from = hw(w[1])?;
    let to = hw(w[2])?;
    let source = addr(w[3])?;
    let destination = addr(w[4])?;
    if name == "udp" {
        let inner = packet.udp_datagram(packet.Udp(parse_int(w[5])?, parse_int(w[6])?, data(w[7])?), source, destination)?;
        return ok(encoding.hex(wrap(from, to, source, destination, 17, inner, 64)?));
    }
    if name == "tcp" {
        let mut segment = packet.make_tcp(parse_int(w[5])?, parse_int(w[6])?, parse_int(w[7])?, parse_int(w[8])?, parse_int(w[9])?, data(w[11])?);
        segment.options = data(w[10])?;
        let inner = packet.tcp_segment(segment, source, destination)?;
        return ok(encoding.hex(wrap(from, to, source, destination, 6, inner, 64)?));
    }
    if name == "icmp" {
        let message = packet.Icmp(parse_int(w[5])?, parse_int(w[6])?, parse_int(w[7])?, data(w[8])?);
        if bytes.len(source) == 16 {
            let inner = packet.icmpv6_message(message, source, destination)?;
            return ok(encoding.hex(wrap(from, to, source, destination, 58, inner, 255)?));
        }
        return ok(encoding.hex(wrap(from, to, source, destination, 1, packet.icmp_message(message)?, 64)?));
    }
    err(f"unknown command {name}")
}

// "frag MTU FRAME" splits the IPv4 packet in an Ethernet frame into frames
// of fragments, and "reasm FRAME..." joins fragments and describes the
// result. "pcap FRAME..." writes the frames into a capture file.
fn link_command(text line) -> result<text> {
    let w = text_split(line, " ");
    if w[0] == "frag" {
        let outer = packet.ethernet(data(w[2])?)?;
        let mut whole = packet.ipv4(outer.payload)?;
        whole.dont_fragment = false;
        whole.identification = 4242;
        let mut frames = list<text>();
        for piece in packet.fragment(whole, parse_int(w[1])?)? {
            let mut frame = outer;
            frame.payload = packet.ipv4_packet(piece)?;
            push(frames, encoding.hex(packet.ethernet_frame(frame)?));
        }
        return ok(text_join(frames, " "));
    }
    if w[0] == "reasm" {
        let mut outer = packet.ethernet(data(w[1])?)?;
        let mut pieces = list<packet.Ipv4>();
        for i in 1..list_len(w) { push(pieces, packet.ipv4(packet.ethernet(data(w[i])?)?.payload)?); }
        outer.payload = packet.ipv4_packet(packet.reassemble(pieces)?)?;
        return ok(row(packet.ethernet_frame(outer)?));
    }
    if w[0] == "pcap" {
        let records = [for i in 1..list_len(w) { packet.Record(i, 0, bytes.len(data(w[i])?), data(w[i])?) }];
        return ok(encoding.hex(packet.pcap_file(packet.Capture(1, 65535, false, records))?));
    }
    command(line)
}

fn main() -> result<unit> {
    loop {
        let some(line) = io.read_line()? else { break; };
        match link_command(line) {
            ok(out) { print(out); }
            err(problem) { print(f"error: {problem}"); }
        }
    }
    ok(())
}
'''


class Bad(Exception):
    """A header the model rejects."""


class Layer(Exception):
    """The described layers up to and including the one that failed."""


def csum(data):
    if len(data) % 2:
        data += b"\0"
    total = sum(struct.unpack(f"!{len(data) // 2}H", data))
    while total > 0xffff:
        total = (total & 0xffff) + (total >> 16)
    return ~total & 0xffff


def pseudo(src, dst, protocol, length):
    if len(src) == 4:
        return src + dst + struct.pack("!BBH", 0, protocol, length)
    return src + dst + struct.pack("!I3xB", length, protocol)


def mac_text(octets):
    return ":".join(f"{b:02x}" for b in octets)


def addr_text(octets):
    return str(ipaddress.ip_address(octets))


def hx(octets):
    return octets.hex() or "-"


def build_eth(dst, src, vlan, kind, payload):
    frame = dst + src + (struct.pack("!HH", 0x8100, vlan) if vlan is not None else b"") + struct.pack("!H", kind) + payload
    return frame + bytes(max(0, 60 - len(frame)))


def build_arp(op, sha, spa, tha, tpa):
    return bytes.fromhex("000108000604") + struct.pack("!H", op) + sha + spa + tha + tpa


def build_ipv4(f):
    ihl = 5 + len(f["options"]) // 4
    word = (f["df"] << 14) | (f["mf"] << 13) | (f["offset"] // 8)
    head = struct.pack("!BBHHHBBH4s4s", 0x40 | ihl, f["dscp"] << 2 | f["ecn"], ihl * 4 + len(f["payload"]), f["id"], word,
                       f["ttl"], f["protocol"], 0, f["src"], f["dst"]) + f["options"]
    return head[:10] + struct.pack("!H", csum(head)) + head[12:] + f["payload"]


def build_ipv6(tc, flow, nh, hop, src, dst, payload):
    return struct.pack("!IHBB", 6 << 28 | tc << 20 | flow, len(payload), nh, hop) + src + dst + payload


def build_udp(sport, dport, payload, src, dst, omit=False):
    length = 8 + len(payload)
    head = struct.pack("!HHH", sport, dport, length)
    value = 0 if omit else (csum(pseudo(src, dst, 17, length) + head + b"\0\0" + payload) or 0xffff)
    return head + struct.pack("!H", value) + payload


def build_tcp(t, src, dst):
    options = t["options"] + bytes(-len(t["options"]) % 4)
    offset = 20 + len(options)
    head = struct.pack("!HHIIHHHH", t["sport"], t["dport"], t["seq"], t["ack"], (offset // 4) << 12 | t["flags"],
                       t["window"], 0, t["urgent"]) + options
    value = csum(pseudo(src, dst, 6, offset + len(t["payload"])) + head + t["payload"])
    return head[:16] + struct.pack("!H", value) + head[18:] + t["payload"]


def build_icmp(kind, code, rest, payload, src=None, dst=None):
    head = struct.pack("!BBHI", kind, code, 0, rest)
    before = pseudo(src, dst, 58, 8 + len(payload)) if src is not None else b""
    return head[:2] + struct.pack("!H", csum(before + head + payload)) + head[4:] + payload


def parse_eth(frame):
    if len(frame) < 14:
        raise Bad
    tagged = struct.unpack("!H", frame[12:14])[0] == 0x8100
    if tagged and len(frame) < 18:
        raise Bad
    start = 18 if tagged else 14
    kind = struct.unpack("!H", frame[start - 2:start])[0]
    if kind < 0x600:
        raise Bad
    vlan = struct.unpack("!H", frame[14:16])[0] if tagged else None
    return frame[0:6], frame[6:12], vlan, kind, frame[start:]


def parse_arp(data):
    if len(data) < 28 or data[:6] != bytes.fromhex("000108000604"):
        raise Bad
    return struct.unpack("!H", data[6:8])[0], data[8:14], data[14:18], data[18:24], data[24:28]


def parse_ipv4(data):
    if len(data) < 20 or data[0] >> 4 != 4:
        raise Bad
    ihl = (data[0] & 15) * 4
    total = struct.unpack("!H", data[2:4])[0]
    if ihl < 20 or total < ihl or total > len(data) or csum(data[:ihl]) != 0:
        raise Bad
    ident, word, ttl, protocol = struct.unpack("!HHBB", data[4:10])
    return {"dscp": data[1] >> 2, "ecn": data[1] & 3, "id": ident, "df": bool(word & 0x4000), "mf": bool(word & 0x2000),
            "offset": (word & 0x1fff) * 8, "ttl": ttl, "protocol": protocol, "src": data[12:16], "dst": data[16:20],
            "options": data[20:ihl], "payload": data[ihl:total]}


def parse_ipv6(data):
    if len(data) < 40 or data[0] >> 4 != 6:
        raise Bad
    word, length, nh, hop = struct.unpack("!IHBB", data[:8])
    if 40 + length > len(data):
        raise Bad
    return (word >> 20) & 0xff, word & 0xfffff, nh, hop, data[8:24], data[24:40], data[40:40 + length]


def parse_udp(seg, src, dst):
    if len(seg) < 8:
        raise Bad
    sport, dport, length, stored = struct.unpack("!HHHH", seg[:8])
    if length < 8 or length > len(seg):
        raise Bad
    if stored == 0:
        if len(src) == 16:
            raise Bad
    elif csum(pseudo(src, dst, 17, length) + seg[:length]) != 0:
        raise Bad
    return sport, dport, seg[8:length]


def parse_tcp(seg, src, dst):
    if len(seg) < 20:
        raise Bad
    offset = (seg[12] >> 4) * 4
    if offset < 20 or offset > len(seg) or csum(pseudo(src, dst, 6, len(seg)) + seg) != 0:
        raise Bad
    sport, dport, seq, ack, word, window, _, urgent = struct.unpack("!HHIIHHHH", seg[:20])
    return {"sport": sport, "dport": dport, "seq": seq, "ack": ack, "flags": word & 0xfff, "window": window,
            "urgent": urgent, "options": seg[20:offset], "payload": seg[offset:]}


def parse_icmp(message, src=None, dst=None):
    before = pseudo(src, dst, 58, len(message)) if src is not None else b""
    if len(message) < 8 or csum(before + message) != 0:
        raise Bad
    kind, code, _, rest = struct.unpack("!BBHI", message[:8])
    return kind, code, rest, message[8:]


def transport(protocol, payload, src, dst):
    six = len(src) == 16
    try:
        if protocol == 17:
            sport, dport, data = parse_udp(payload, src, dst)
            return f"udp,{sport},{dport},{hx(data)}", build_udp(sport, dport, data, src, dst)
        if protocol == 6:
            t = parse_tcp(payload, src, dst)
            line = (f"tcp,{t['sport']},{t['dport']},{t['seq']},{t['ack']},{t['flags']},{t['window']},{t['urgent']},"
                    f"{hx(t['options'])},{hx(t['payload'])}")
            return line, build_tcp(t, src, dst)
        if protocol == 1 and not six:
            kind, code, rest, data = parse_icmp(payload)
            return f"icmp,{kind},{code},{rest},{hx(data)}", build_icmp(kind, code, rest, data)
        if protocol == 58 and six:
            kind, code, rest, data = parse_icmp(payload, src, dst)
            return f"icmp6,{kind},{code},{rest},{hx(data)}", build_icmp(kind, code, rest, data, src, dst)
    except Bad:
        raise Layer({17: "udp", 6: "tcp", 1: "icmp", 58: "icmp6"}[protocol] + ":error")
    return f"other,{hx(payload)}", payload


def network(kind, payload):
    if kind == 0x0806:
        try:
            op, sha, spa, tha, tpa = parse_arp(payload)
        except Bad:
            raise Layer("arp:error")
        return (f"arp,{op},{mac_text(sha)},{addr_text(spa)},{mac_text(tha)},{addr_text(tpa)}",
                build_arp(op, sha, spa, tha, tpa))
    if kind == 0x0800:
        try:
            p = parse_ipv4(payload)
        except Bad:
            raise Layer("ip4:error")
        head = (f"ip4,{p['dscp']},{p['ecn']},{p['id']},{str(p['df']).lower()},{str(p['mf']).lower()},{p['offset']},"
                f"{p['ttl']},{p['protocol']},{addr_text(p['src'])},{addr_text(p['dst'])},{hx(p['options'])}")
        if p["mf"] or p["offset"]:
            return f"{head}|frag,{hx(p['payload'])}", build_ipv4(p)
        try:
            body, inner = transport(p["protocol"], p["payload"], p["src"], p["dst"])
        except Layer as problem:
            raise Layer(f"{head}|{problem}")
        return f"{head}|{body}", build_ipv4(dict(p, payload=inner))
    if kind == 0x86dd:
        try:
            tc, flow, nh, hop, src, dst, data = parse_ipv6(payload)
        except Bad:
            raise Layer("ip6:error")
        head = f"ip6,{tc},{flow},{nh},{hop},{addr_text(src)},{addr_text(dst)}"
        try:
            body, inner = transport(nh, data, src, dst)
        except Layer as problem:
            raise Layer(f"{head}|{problem}")
        return f"{head}|{body}", build_ipv6(tc, flow, nh, hop, src, dst, inner)
    return f"other,{hx(payload)}", payload


FLAGS = [(1, "F"), (2, "S"), (4, "R"), (8, "P"), (16, "."), (32, "U"), (64, "E"), (128, "W"), (256, "e")]


def transport_line(family, src, dst, protocol, payload):
    a, b = addr_text(src), addr_text(dst)
    six = len(src) == 16
    if protocol == 17:
        sport, dport, data = parse_udp(payload, src, dst)
        return f"{family} {a}.{sport} > {b}.{dport}: UDP, length {len(data)}"
    if protocol == 6:
        t = parse_tcp(payload, src, dst)
        size = len(t["payload"])
        flags = "".join(name for bit, name in FLAGS if t["flags"] & bit) or "none"
        line = f"{family} {a}.{t['sport']} > {b}.{t['dport']}: Flags [{flags}], seq {t['seq']}"
        if size:
            line += f":{(t['seq'] + size) & 0xffffffff}"
        if t["flags"] & 16:
            line += f", ack {t['ack']}"
        return f"{line}, win {t['window']}, length {size}"
    if (protocol == 1 and not six) or (protocol == 58 and six):
        kind, code, rest, _ = parse_icmp(payload, src, dst) if six else parse_icmp(payload)
        label = "ICMP6, " if six else "ICMP "
        request, reply = (128, 129) if six else (8, 0)
        if kind in (request, reply):
            what = "request" if kind == request else "reply"
            return f"{family} {a} > {b}: {label}echo {what}, id {rest >> 16}, seq {rest & 0xffff}, length {len(payload)}"
        return f"{family} {a} > {b}: {label}type {kind}, code {code}, length {len(payload)}"
    return f"{family} {a} > {b}: protocol {protocol}, length {len(payload)}"


def summary(frame):
    _, _, vlan, kind, payload = parse_eth(frame)
    prefix = f"vlan {vlan & 0xfff}, " if vlan is not None else ""
    if kind == 0x0806:
        op, sha, spa, _, tpa = parse_arp(payload)
        if op == 1:
            return f"{prefix}ARP, Request who-has {addr_text(tpa)} tell {addr_text(spa)}, length {len(payload)}"
        if op == 2:
            return f"{prefix}ARP, Reply {addr_text(spa)} is-at {mac_text(sha)}, length {len(payload)}"
        return f"{prefix}ARP, operation {op}, length {len(payload)}"
    if kind == 0x0800:
        p = parse_ipv4(payload)
        if p["mf"] or p["offset"]:
            return (f"{prefix}IP {addr_text(p['src'])} > {addr_text(p['dst'])}: fragment id {p['id']}, "
                    f"offset {p['offset']}, length {len(p['payload'])}")
        return prefix + transport_line("IP", p["src"], p["dst"], p["protocol"], p["payload"])
    if kind == 0x86dd:
        _, _, nh, _, src, dst, data = parse_ipv6(payload)
        return prefix + transport_line("IP6", src, dst, nh, data)
    return f"{prefix}ethertype 0x{kind:04x}, length {len(payload)}"


def row(frame):
    try:
        dst, src, vlan, kind, payload = parse_eth(frame)
    except Bad:
        return "eth:error"
    head = f"eth,{mac_text(dst)},{mac_text(src)},{'-' if vlan is None else vlan},{kind}"
    try:
        body, inner = network(kind, payload)
    except Layer as problem:
        return f"{head}|{problem}|-|-"
    if kind == 0x8100:
        return f"{head}|{body}|rebuild:error|-"
    return f"{head}|{body}|{build_eth(dst, src, vlan, kind, inner).hex()}|{summary(frame)}"


def random_address(rng, six):
    if not six:
        return bytes(rng.randrange(256) for _ in range(4))
    words = [rng.choice([0x2001, 0xfd00, 0xfe80, rng.randrange(1, 0x10000)])]
    words += [0 if rng.random() < 0.4 else rng.randrange(0x10000) for _ in range(7)]
    return struct.pack("!8H", *words)


def random_bytes(rng, limit):
    return bytes(rng.randrange(256) for _ in range(rng.randrange(limit)))


def random_options(rng):
    choices = [b"", b"\x01\x01\x01\x01", b"\x83\x04\x00\x01", b"\x07\x03\x04\x00", b"\x94\x04\x00\x00", b"\x83\x03\x04\x01"]
    options = b"".join(rng.choice(choices) for _ in range(rng.randrange(3)))
    return options + bytes(-len(options) % 4)


def random_frame(rng):
    six = rng.random() < 0.4
    src, dst = random_address(rng, six), random_address(rng, six)
    payload = random_bytes(rng, 120)
    protocol = rng.choice([6, 17, 58 if six else 1, rng.randrange(256)])
    if protocol == 17:
        inner = build_udp(rng.randrange(65536), rng.randrange(65536), payload, src, dst, omit=not six and rng.random() < 0.1)
    elif protocol == 6:
        t = {"sport": rng.randrange(65536), "dport": rng.randrange(65536), "seq": rng.randrange(1 << 32),
             "ack": rng.randrange(1 << 32), "flags": rng.randrange(4096), "window": rng.randrange(65536),
             "urgent": rng.randrange(65536), "options": random_bytes(rng, 41), "payload": payload}
        if len(t["options"]) + -len(t["options"]) % 4 > 40:
            t["options"] = t["options"][:36]
        inner = build_tcp(t, src, dst)
    elif protocol in (1, 58):
        kind, code, rest = rng.choice([8, 0, 128, 129, 3, 135, 136, rng.randrange(256)]), rng.randrange(4), rng.randrange(1 << 32)
        inner = build_icmp(kind, code, rest, payload, src, dst) if six else build_icmp(kind, code, rest, payload)
    else:
        inner = payload
    choice = rng.random()
    if choice < 0.08:
        kind = 0x0806
        body = build_arp(rng.choice([1, 2, 3]), bytes(rng.randrange(256) for _ in range(6)), random_address(rng, False),
                         bytes(rng.randrange(256) for _ in range(6)), random_address(rng, False))
    elif choice < 0.12:
        kind, body = rng.choice([0x88b5, 0x0842, 0x88cc]), payload
    elif six:
        kind = 0x86dd
        body = build_ipv6(rng.randrange(256), rng.randrange(1 << 20), protocol, rng.randrange(256), src, dst, inner)
    else:
        kind = 0x0800
        fields = {"dscp": rng.randrange(64), "ecn": rng.randrange(4), "id": rng.randrange(65536), "df": rng.random() < 0.5,
                  "mf": rng.random() < 0.05, "offset": 8 * rng.randrange(8192) if rng.random() < 0.05 else 0,
                  "ttl": rng.randrange(256), "protocol": protocol, "src": src, "dst": dst,
                  "options": random_options(rng), "payload": inner}
        body = build_ipv4(fields)
    vlan = rng.randrange(65536) if rng.random() < 0.15 else None
    frame = build_eth(bytes(rng.randrange(256) for _ in range(6)), bytes(rng.randrange(256) for _ in range(6)), vlan, kind, body)
    damage = rng.random()
    if damage < 0.15:
        at = rng.randrange(len(frame))
        frame = frame[:at] + bytes([frame[at] ^ (1 << rng.randrange(8))]) + frame[at + 1:]
    elif damage < 0.2:
        frame = frame[:rng.randrange(len(frame))]
    elif damage < 0.25:
        frame += random_bytes(rng, 20)
    return frame


def copied_options(options):
    out, at = b"", 0
    while at < len(options):
        kind = options[at]
        if kind == 0:
            break
        if kind == 1:
            at += 1
            continue
        if at + 1 >= len(options) or options[at + 1] < 2 or at + options[at + 1] > len(options):
            raise Bad
        if kind & 0x80:
            out += options[at:at + options[at + 1]]
        at += options[at + 1]
    return out + bytes(-len(out) % 4)


def fragment(p, mtu):
    if mtu < 68:
        raise Bad
    if 20 + len(p["options"]) + len(p["payload"]) <= mtu:
        return [p]
    if p["df"]:
        raise Bad
    later, out, at = copied_options(p["options"]), [], 0
    while at < len(p["payload"]):
        options = p["options"] if at == 0 else later
        room = mtu - 20 - len(options)
        end = len(p["payload"])
        if end - at > room:
            end = at + room // 8 * 8
        out.append(dict(p, options=options, offset=p["offset"] + at, mf=end < len(p["payload"]) or p["mf"],
                        payload=p["payload"][at:end]))
        at = end
    return out


def fragment_case(rng):
    payload = random_bytes(rng, 5000)
    p = {"dscp": 0, "ecn": 0, "id": rng.randrange(65536), "df": rng.random() < 0.1, "mf": False, "offset": 0,
         "ttl": 64, "protocol": 17, "src": random_address(rng, False), "dst": random_address(rng, False),
         "options": random_options(rng), "payload": payload}
    mtu = rng.choice([rng.randrange(60, 68), rng.randrange(68, 1600), 576, 1500])
    try:
        pieces = fragment(p, mtu)
    except Bad:
        return mtu, build_ipv4(p), "fragment:error"
    return mtu, build_ipv4(p), ",".join(build_ipv4(piece).hex() for piece in pieces) + "|" + build_ipv4(p).hex()


def write_pcap(link, snap, nano, records, little=True):
    order = "<" if little else ">"
    out = struct.pack(order + "IHHiIII", 0xa1b23c4d if nano else 0xa1b2c3d4, 2, 4, 0, 0, snap, link)
    for seconds, fraction, original, data in records:
        out += struct.pack(order + "IIII", seconds, fraction, len(data), original) + data
    return out


def pcap_case(rng):
    nano, little = rng.random() < 0.5, rng.random() < 0.5
    unit = 10 ** 9 if nano else 10 ** 6
    snap, link = rng.randrange(1, 300), rng.choice([1, 101, 113, 228, rng.randrange(1 << 32)])
    records = []
    for _ in range(rng.randrange(5)):
        data = random_bytes(rng, snap + (20 if rng.random() < 0.1 else 1))
        fraction = rng.randrange(unit) if rng.random() < 0.95 else rng.randrange(unit, 1 << 32)
        original = len(data) + rng.randrange(1000) if rng.random() < 0.95 else rng.randrange(len(data) + 1)
        records.append((rng.randrange(1 << 32), fraction, original, data))
    file = write_pcap(link, snap, nano, records, little)
    damage = rng.random()
    if damage < 0.05:
        # Cut inside the header or inside the last record, never at a boundary.
        return file[:-rng.randrange(1, 16)] if records else file[:rng.randrange(24)], None
    if damage < 0.08:
        return bytes.fromhex("0a0d0d0a") + file[4:], None
    if damage < 0.1:
        return file[:4] + struct.pack("<H" if little else ">H", 3) + file[6:], None
    valid = all(f < unit and len(d) <= snap and len(d) <= o < (1 << 32) for _, f, o, d in records)
    again = write_pcap(link, snap, nano, records).hex() if valid else "write:error"
    shown = ";".join(f"{s},{f},{o},{hx(d)}" for s, f, o, d in records)
    return file, f"{link},{snap},{str(nano).lower()}|{shown}|{again}"


class Client:
    def __init__(self, program):
        self.process = subprocess.Popen([program], stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8")

    def ask(self, line):
        self.process.stdin.write(line + "\n")
        self.process.stdin.flush()
        answer = self.process.stdout.readline().rstrip("\n")
        assert not answer.startswith("error:"), (line[:80], answer)
        return answer

    def close(self):
        self.process.stdin.close()
        self.process.wait(timeout=30)


def compare(program, name):
    rng = random.Random(791)
    frames = [random_frame(rng) for _ in range(1500)]
    fragments = [fragment_case(rng) for _ in range(300)]
    pcaps = [pcap_case(rng) for _ in range(300)]
    lines = [f"f {hx(frame)}" for frame in frames]
    lines += [f"g {mtu} {packet.hex()}" for mtu, packet, _ in fragments]
    lines += [f"p {hx(file)}" for file, _ in pcaps]
    output = subprocess.check_output([program], input="".join(line + "\n" for line in lines), encoding="utf-8",
                                     timeout=600).splitlines()
    assert len(output) == len(lines), (name, len(output), len(lines))
    errors = 0
    for frame, line in zip(frames, output):
        expected = row(frame)
        errors += ":error" in expected
        assert line == expected, (name, frame.hex(), line, expected)
    for (mtu, packet, expected), line in zip(fragments, output[len(frames):]):
        assert line == expected, (name, mtu, packet.hex()[:80], line[:200], expected[:200])
    for (file, expected), line in zip(pcaps, output[len(frames) + len(fragments):]):
        assert line == (expected or "pcap:error"), (name, file.hex()[:80], line[:200], expected)
    split = sum(1 for _, _, expected in fragments if expected.count(",") > 0)
    print(name, len(frames), f"frames matched ({errors} rejected),", len(fragments), f"fragmentations ({split} split),",
          len(pcaps), "pcap files", flush=True)


def run_link(program):
    """Exchange frames with Linux over a TAP link. Runs inside `unshare --net`."""
    import fcntl
    import select
    import socket
    import time

    def ip(*words):
        subprocess.run(["ip", *words], check=True)

    tap = os.open("/dev/net/tun", os.O_RDWR)
    fcntl.ioctl(tap, 0x400454ca, struct.pack("16sH", b"rv0", 0x0002 | 0x1000))
    ip("link", "set", "lo", "up")
    ip("link", "set", "rv0", "address", "02:00:00:00:00:01", "mtu", "1500")
    ip("addr", "add", "10.9.0.1/24", "dev", "rv0")
    ip("-6", "addr", "add", "fd00::1/64", "dev", "rv0", "nodad")
    ip("link", "set", "rv0", "up")
    linux, peer = "02:00:00:00:00:01", "02:00:00:00:00:02"
    client = Client(program)
    seen = []

    def send(frame_hex):
        frame = bytes.fromhex(frame_hex)
        seen.append(frame)
        os.write(tap, frame)

    def describe(frame):
        try:
            return summary(frame)
        except Bad:
            return frame.hex()

    def wait(test, what, timeout=5.0):
        end = time.monotonic() + timeout
        other = []
        while time.monotonic() < end:
            ready, _, _ = select.select([tap], [], [], max(0.0, end - time.monotonic()))
            if not ready:
                continue
            frame = os.read(tap, 65536)
            seen.append(frame)
            try:
                if test(frame):
                    line = client.ask(f"f {frame.hex()}")
                    assert line == row(frame), (what, line, row(frame))
                    return frame, line
            except Bad:
                pass
            other.append(describe(frame))
        raise AssertionError(f"Linux sent no {what}; it sent {other}")

    def ipv4_to(frame, protocol, *, fragment=False):
        _, _, _, kind, payload = parse_eth(frame)
        if kind != 0x0800:
            return None
        p = parse_ipv4(payload)
        if p["protocol"] != protocol or p["dst"] != bytes([10, 9, 0, 2]):
            return None
        return p if fragment or not (p["mf"] or p["offset"]) else None

    def ipv6_to(frame, protocol):
        _, _, _, kind, payload = parse_eth(frame)
        if kind != 0x86dd:
            return None
        packet = parse_ipv6(payload)
        return packet if packet[2] == protocol else None

    # ARP: Linux answers a request for its address.
    send(client.ask(f"arp {peer} ff:ff:ff:ff:ff:ff 1 {peer} 10.9.0.2 00:00:00:00:00:00 10.9.0.1"))
    _, line = wait(lambda f: parse_eth(f)[3] == 0x0806 and parse_arp(parse_eth(f)[4])[0] == 2, "ARP reply")
    assert f"|arp,2,{linux},10.9.0.1,{peer},10.9.0.2|" in line, line

    # UDP into Linux over IPv4 and IPv6. A copy with a damaged checksum goes
    # first and must be dropped.
    for family, here, there in ((socket.AF_INET, "10.9.0.1", "10.9.0.2"), (socket.AF_INET6, "fd00::1", "fd00::2")):
        sock = socket.socket(family, socket.SOCK_DGRAM)
        sock.bind((here, 7000))
        sock.settimeout(5)
        good = client.ask(f"udp {peer} {linux} {there} {here} 40000 7000 {b'hello from rustv'.hex()}")
        bad = bytearray(bytes.fromhex(good))
        bad[-1 if family == socket.AF_INET6 else 14 + 20 + 8] ^= 1
        assert row(bytes(bad)).endswith("udp:error|-|-"), row(bytes(bad))
        send(bytes(bad).hex())
        send(good)
        data, sender = sock.recvfrom(100)
        assert data == b"hello from rustv" and sender[:2] == (there, 40000), (data, sender)
        sock.close()

    # ICMP echo: Linux replies to a RustV request.
    send(client.ask(f"icmp {peer} {linux} 10.9.0.2 10.9.0.1 8 0 {0x4242 << 16 | 1} {b'ping payload'.hex()}"))
    _, line = wait(lambda f: ipv4_to(f, 1) is not None, "ICMP echo reply")
    assert f"|icmp,0,0,{0x4242 << 16 | 1},{b'ping payload'.hex()}|" in line, line

    # TCP to a closed port: Linux resets the valid SYN and drops the damaged
    # one sent before it, whose sequence number would show in the reset.
    syn = client.ask(f"tcp {peer} {linux} 10.9.0.2 10.9.0.1 40001 8001 5000 0 2 020405b4 -")
    bad = bytearray(bytes.fromhex(syn))
    bad[14 + 20 + 22] ^= 0x80
    assert row(bytes(bad)).endswith("tcp:error|-|-"), row(bytes(bad))
    send(bytes(bad).hex())
    send(client.ask(f"tcp {peer} {linux} 10.9.0.2 10.9.0.1 40001 8001 1000 0 2 020405b4 -"))
    _, line = wait(lambda f: ipv4_to(f, 6) is not None, "TCP reset")
    assert line.split("|")[2] == "tcp,8001,40001,0,1001,20,0,0,-,-", line

    # ICMPv6 echo: Linux counts a damaged request as a checksum error and the
    # valid one as an echo. Its reply needs neighbor discovery, and some
    # sandboxes discard IPv6 output, so the test reads the counters instead.
    def icmp6_counters():
        rows = dict(line.split() for line in open("/proc/net/snmp6"))
        return int(rows["Icmp6InCsumErrors"]), int(rows["Icmp6InEchos"])

    before = icmp6_counters()
    ping6 = client.ask(f"icmp {peer} {linux} fd00::2 fd00::1 128 0 {0x4242 << 16 | 2} {b'ping six'.hex()}")
    bad = bytearray(bytes.fromhex(ping6))
    bad[-1] ^= 0x01
    assert row(bytes(bad)).endswith("icmp6:error|-|-"), row(bytes(bad))
    send(bytes(bad).hex())
    send(ping6)
    end = time.monotonic() + 3
    while icmp6_counters() != (before[0] + 1, before[1] + 1) and time.monotonic() < end:
        time.sleep(0.05)
    assert icmp6_counters() == (before[0] + 1, before[1] + 1), (before, icmp6_counters())

    # Fragments into Linux, sent in reverse order.
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    sock.bind(("10.9.0.1", 7002))
    sock.settimeout(5)
    big = bytes(i * 7 % 256 for i in range(3000))
    pieces = client.ask("frag 1500 " + client.ask(f"udp {peer} {linux} 10.9.0.2 10.9.0.1 40002 7002 {big.hex()}")).split()
    assert len(pieces) == 3, len(pieces)
    for piece in reversed(pieces):
        send(piece)
    data, _ = sock.recvfrom(4000)
    assert data == big, len(data)

    def fragments(protocol):
        parts = []
        while not parts or parse_ipv4(parse_eth(parts[-1])[4])["mf"]:
            frame, _ = wait(lambda f: ipv4_to(f, protocol, fragment=True) is not None, "IPv4 fragment")
            parts.append(frame)
        assert len(parts) == 3, len(parts)
        return client.ask("reasm " + " ".join(f.hex() for f in parts))

    # A fragmented ping: Linux joins the request and fragments its reply.
    request = client.ask(f"icmp {peer} {linux} 10.9.0.2 10.9.0.1 8 0 {0x4242 << 16 | 3} {big.hex()}")
    for piece in client.ask(f"frag 1500 {request}").split():
        send(piece)
    line = fragments(1)
    assert line.split("|")[2] == f"icmp,0,0,{0x4242 << 16 | 3},{big.hex()}", line[:200]

    # A capture of the whole exchange reads back with the model.
    file = bytes.fromhex(client.ask("pcap " + " ".join(f.hex() for f in seen)))
    assert file == write_pcap(1, 65535, False, [(i + 1, 0, len(f), f) for i, f in enumerate(seen)])
    client.close()
    print(f"  Linux exchanged {len(seen)} frames with RustV over a TAP link: ARP, UDP over IPv4 and IPv6,"
          " a TCP reset, ICMP echo, ICMPv6 checksums and fragments in both directions")


def link_available():
    if os.name != "posix" or os.geteuid() != 0:
        return "it needs root"
    if not (shutil.which("unshare") and shutil.which("ip") and os.path.exists("/dev/net/tun")):
        return "it needs unshare, ip and /dev/net/tun"
    if subprocess.run(["unshare", "--net", "true"], capture_output=True).returncode != 0:
        return "unshare --net failed"
    return None


def main():
    from module_examples import STAGES, SUFFIX
    skip = link_available()
    with tempfile.TemporaryDirectory() as tmp:
        folder = Path(tmp).resolve()
        source = folder / "packet.rv"
        source.write_text(CLIENT, encoding="utf-8")
        for driver in STAGES:
            program = folder / (driver.name + "-packet" + SUFFIX)
            subprocess.run([driver, "build", source, "-o", program], check=True, timeout=300)
            compare(program, driver.name)
            if skip is None:
                subprocess.run(["unshare", "--net", sys.executable, __file__, "--link", program], check=True, timeout=120)
    if skip:
        print("Linux link test skipped:", skip)


if __name__ == "__main__":
    if sys.argv[1:2] == ["--link"]:
        run_link(sys.argv[2])
    else:
        main()
