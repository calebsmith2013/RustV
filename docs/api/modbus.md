# Read sensors and simulate devices with Modbus

Use `std modbus` to work with the [Modbus application protocol](https://www.modbus.org/file/secure/modbusprotocolspecification.pdf). A protocol data unit (PDU) starts with the function byte. Use the same PDU on a serial line with RTU framing or a TCP stream with a transaction identifier. You can run every example here with no board or network. [Panel Meter](../boards.md#follow-the-station-on-a-desktop) demonstrates a loopback exchange and reads captured RTU replies.

## Sample a register bank

Registers store unsigned 16-bit words. Coils and discrete inputs store one bit each. All addresses here start at zero. A device manual may label holding register zero as `40001`. Check the device's table and numbering convention first.

```rustv playground
use std modbus as m;
use std encoding;

fn main() -> result<unit> {
    let bank = m.Bank([0,1],[1],[1200,23],[113,910]);
    let q = m.read(m.Table::Inputs,0,2)?;
    let bytes_out = m.request(q)?;
    let change = m.apply(bank,bytes_out)?;
    let sample = m.parse_reply(q,change.response)?;
    print(encoding.hex(bytes_out));
    print(f"A0 {sample.values[0]}  A1 {sample.values[1]}");
    ok(())
}
```

```text
0400000002
A0 113  A1 910
```

### `modbus.Bank`

Build a device from four lists in order of coils, discrete inputs, holding registers and input registers. An empty table exposes no addresses. Keep each list within 65,536 entries.

### `modbus.read`

Read 1 to 2,000 coils or discrete inputs, or 1 to 125 holding or input registers. Functions 1 through 4 select those four tables in order. The last address must fit in 16 bits.

### `modbus.request`

Encode a query as a PDU. Words use the high byte first. Packed bits start at the least significant bit of each byte and use zero padding.

### `modbus.apply`

Simulate one request against a bank. Save `next` to keep a successful write. A protocol exception preserves the previous state. An invalid envelope or invalid value in a selected source cell can fail the call.

### `modbus.parse_reply`

Validate the response against the original query. A well-formed device exception returns a reply with `exception` set and no values. A mismatched echo, byte count, function or bit padding fails the call.

## Change several values together

A combined operation writes before reading. Here addresses 1 and 2 overlap the read, so the reply includes the new values. Each step uses the bank returned by the previous one.

```rustv playground
use std modbus as m;

fn main() -> result<unit> {
    let mut bank = m.Bank([0,0,0],[],[19,20,21],[]);
    let single = m.write_one(m.Table::Coils,0,1)?;
    let pair = m.write_many(m.Table::Coils,1,[1,0])?;
    let low = m.mask(0,0xfff0,5)?;
    for q in [single,pair,low] {
        bank = m.apply(bank,m.request(q)?)?.next;
    }
    let both = m.read_write(0,3,1,[31,32])?;
    let done = m.apply(bank,m.request(both)?)?;
    let read = m.parse_reply(both,done.response)?;
    print(f"Coils {bank.coils[0]} {bank.coils[1]} {bank.coils[2]}");
    for word in read.values { print(int_text(word)); }
    ok(())
}
```

```text
Coils 1 1 0
21
31
32
```

### `modbus.write_one`

Set a coil to 0 or 1 with function 5, or set one holding register with function 6. The reply must echo the whole request.

### `modbus.write_many`

Set 1 to 1,968 coils with function 15 or 1 to 123 holding registers with function 16. The reply echoes the start and count.

### `modbus.mask`

With function 22, keep the bits selected by the first mask and take the remaining bits from the second. Both masks and the destination address must fit in 16 bits.

### `modbus.read_write`

With function 23, write 1 to 121 holding registers at the target and read 1 to 125 starting at the first address. Both ranges must fit before the bank commits any change.

## Answer a request

A custom device can inspect each query and supply readings directly. Exception 1 indicates an unsupported function, 2 an invalid address and 3 an invalid value.

```rustv playground
use std modbus as m;
use std encoding;

fn sample(bytes data) -> result<bytes> {
    let ok(q) = m.parse_request(data) else { return err("invalid request"); };
    if q.code != 4 { return m.exception(q.code,1); }
    if q.first != 0 || q.count != 1 { return m.exception(q.code,2); }
    m.reply(q,[910])
}

fn main() -> result<unit> {
    print(encoding.hex(sample(hex"0400000001")?));
    print(encoding.hex(sample(hex"0400080001")?));
    ok(())
}
```

```text
0402038e
8402
```

### `modbus.parse_request`

Decode a request PDU. The error is an integer exception code. The decoder checks both ends of the address span, value ranges, payload size, count and unused bits.

### `modbus.exception`

Set the high bit of a function from 1 through 127 and append a nonzero one-byte exception number.

### `modbus.reply`

Supply one value per requested bit or register, or an empty list for a write acknowledgement. A combined operation takes the data read after the write.

## Read a TCP stream

A read can stop in the middle of a [Modbus TCP](https://www.modbus.org/docs/Modbus_Messaging_Implementation_Guide_V1_0b.pdf) header or return several frames together. Keep a decoder per connection. Use a different transaction number for each outstanding query.

```rustv playground
use std modbus as m;
use std encoding;

fn main() -> result<unit> {
    let q = m.read(m.Table::Holding,0,2)?;
    let sent = m.parse_tcp(m.tcp(45,1,m.request(q)?)?)?;
    let response = m.tcp(45,1,m.reply(q,[300,402])?)?;
    print(encoding.hex(response));
    let first = m.feed(m.decoder(),response[..5])?;
    let last = m.feed(first.next,response[5..])?;
    for frame in last.frames {
        let read = m.confirm(sent,frame)?;
        print(f"{read.values[0]} {read.values[1]}");
    }
    m.finish(last.next)
}
```

```text
002d00000007010304012c0192
300 402
```

### `modbus.tcp`

Add a 16-bit transaction number, protocol zero, the byte count and an eight-bit unit identifier. The count includes the unit byte and up to 253 PDU bytes.

### `modbus.parse_tcp`

Decode one complete TCP frame. Reject nonzero protocol identifiers, impossible lengths, missing functions and trailing bytes.

### `modbus.decoder`

Start an empty TCP decoder.

### `modbus.feed`

Consume up to 1 MiB and return at most 4,096 frames per call. Keep `next` for the next block. The decoder saves up to 259 incomplete bytes. A malformed header fails the batch.

### `modbus.finish`

Check that no partial frame remains at the end of the stream.

### `modbus.confirm`

Match the transport, transaction number and unit, then check the reply against the original request. An RTU broadcast has no reply. With RTU, wait for one response or timeout before sending another request.

## Send a serial frame

RTU uses the low byte of the CRC first. This example checks the complete frame, including its checksum, a byte at a time. The same incremental call works on the [Arduino register station](../boards.md#read-a-register-station).

```rustv playground
use std modbus as m;
use std bytes as buf;
use std encoding;

fn main() -> result<unit> {
    let q = m.read(m.Table::Holding,0,10)?;
    let raw = m.rtu(1,m.request(q)?)?;
    print(encoding.hex(raw));
    let mut sum = 65535u16;
    for i in 0..buf.len(raw) {
        sum = m.update_crc(sum,option_unwrap_or(to_u16(raw[i]),0u16));
    }
    if sum == 0u16 && m.crc16(raw) == 0 {
        let frame = m.parse_rtu(raw)?;
        print(f"Unit {frame.unit_id}");
    }
    ok(())
}
```

```text
01030000000ac5cd
Unit 1
```

### `modbus.rtu`

Wrap a PDU in an RTU frame of up to 256 bytes. Stations use addresses 1 through 247. Address zero is reserved for broadcast writes. The framing layer checks the unit and PDU size. The application selects an appropriate function.

### `modbus.update_crc`

Fold the low eight bits of a `u16` into a running CRC. Start with `65535u16`. The board compiler accepts this operation through `use std modbus;` or a renamed import.

### `modbus.crc16`

Compute the Modbus CRC of a byte string. Including both checksum bytes in wire order yields zero on a valid frame.

### `modbus.parse_rtu`

Check the length, unit, checksum and function of one complete frame. Use `parse_request` or `confirm` to validate the PDU.

## Separate frames using silence

A serial adapter measures the silence **between** characters in microseconds. Exclude the transmission time of the next character. At 9,600 baud with eleven bits per character, a separator lasts at least 4,011 microseconds. Supply an empty block to report an idle interval when no new byte has arrived.

```rustv playground
use std modbus as m;

fn main() -> result<unit> {
    let start = m.serial(9600)?;
    let a = m.receive(start,0,hex"010300");
    let b = m.receive(a.next,100,hex"00000ac5cd");
    let end = m.receive(b.next,4011,b"");
    if let some(frame) = end.frame {
        print(f"Complete frame from {frame.unit_id}");
    }
    ok(())
}
```

```text
Complete frame from 1
```

### `modbus.serial`

Initialize an RTU receiver for a positive baud rate. Through 19,200 baud, use the [serial line guide](https://www.slac.stanford.edu/grp/lcls/controls/global/sw/epics/site-R3.3.14.12/modbus/modbus-R2-2-lcls1/documentation/Modbus_over_serial_line_V1_02.pdf#page=13) intervals of 1.5 and 3.5 eleven-bit characters. Above that rate use 750 and 1,750 microseconds.

### `modbus.receive`

Report the preceding idle interval and one contiguous block. A separator closes the previous frame before accepting any new bytes. An excessive pause within a frame, overflow or corrupt packet sets `discarded` at the next separator. Continue with `next` to receive a fresh frame.

## Share a serial line

Use one gateway for one half-duplex RTU line. Give each TCP connection
a distinct positive number and its own [decoder](#read-a-tcp-stream).
Two connections can choose the same transaction number. A response goes
back to the session that queued the request.

This example simulates two sessions reading the same register. The
first device reply arrives too late. Only the second reading is usable.
Run [Line Queue](../../examples/iot/line_queue.rv) to try it over TCP
on your own computer.

```rustv playground
use std modbus as m;

fn main() -> result<unit> {
    let start = m.gateway(115200,2,50000)?;
    let q = m.read(m.Table::Inputs,0,1)?;
    let packet = m.parse_tcp(m.tcp(42,7,m.request(q)?)?)?;
    let queued = m.gateway_queue(m.gateway_queue(start,1,packet)?,2,packet)?;
    let first = m.gateway_step(queued,1750,1750,b"")?;
    let dispatch = option_ok_or(first.send,"first request still queued")?;
    let sent = m.gateway_sent(first.next,dispatch.ticket)?;
    let timeout = m.gateway_step(sent,50000,50000,b"")?;
    if let some(fault) = timeout.reply { print(f"Timeout for client {fault.client}"); }

    let late = m.rtu(7,m.reply(q,[100])?)?;
    let dropped = m.gateway_step(timeout.next,3000,2000,late)?;
    let drained = m.gateway_step(dropped.next,1750,1750,b"")?;
    // The simulated device has finished sending the earlier reply.
    let ready = m.gateway_resume(drained.next)?;
    let next = m.gateway_step(ready,0,0,b"")?;
    let tx = option_ok_or(next.send,"no dispatch")?;
    let active = m.gateway_sent(next.next,tx.ticket)?;
    let fresh = m.rtu(7,m.reply(q,[218])?)?;
    let read = m.gateway_step(active,3000,2000,fresh)?;
    let end = m.gateway_step(read.next,1750,1750,b"")?;
    let data = option_ok_or(end.reply,"missing response")?;
    let answer = m.confirm(packet,m.parse_tcp(data.wire)?)?;
    let value = answer.values[0];
    print(f"Client {data.client} read {value}");
    let idle = m.gateway_status(end.next);
    if idle.queued!=0 || idle.paused { return err("unexpected queue state"); }
    ok(())
}
```

```text
Timeout for client 1
Client 2 read 218
```

### `modbus.gateway`

Pass the baud rate, number of outstanding requests (1 through 256)
and response timeout in microseconds. Capacity includes the active
request. The timeout must exceed two [frame separators](#separate-frames-using-silence).
The gateway starts idle and requires one separator before transmitting.
Keep the newest state under one owner throughout a session.

### `modbus.gateway_queue`

Supply a nonzero connection ID and a checked TCP frame. The station must
be 1 through 247 and the transaction must fit 16 bits. Broadcasts, invalid
requests, duplicate pending IDs within a connection and a full queue
return an error. Restrict access to stations and writable registers in
the application before queueing any operation.

### `modbus.gateway_step`

Pass elapsed microseconds since the previous observation, the idle portion
immediately before the input and one contiguous block of received bytes.
Idle time cannot exceed elapsed time. With no bytes, supply equal times.
A zero-time empty observation can pick up the next queued request after
a completed reply. Always advance to `next` before handling the output.

A `send` contains one RTU frame. A `reply` contains a complete TCP frame.
No call emits both. Each reply must match its unit and original request.
Noise, local echo and malformed frames never renew the response budget.
A reply needs a closing separator before the deadline. Expiry wins at
the exact boundary and returns exception `0x0b` to a connected client.

### `modbus.gateway_sent`

Report the active ticket once the last bit has left the transmitter.
Measure elapsed time from that instant for the next observation. A
transmit in progress has no response timeout, so the adapter must impose
its own write deadline. Use `gateway_failed` if it expires.

## Recover after a disconnect

A TCP client may disconnect while the adapter is transmitting.
Recover the line if the write fails, even when no client remains.

```rustv playground
use std modbus as m;

fn main() -> result<unit> {
    let line = m.gateway(9600,4,100000)?;
    let request = m.parse_tcp(m.tcp(12,3,m.request(m.read(m.Table::Holding,0,1)?)?)?)?;
    let waiting = m.gateway_queue(line,8,request)?;
    let issue = m.gateway_step(waiting,4011,4011,b"")?;
    let tx = option_ok_or(issue.send,"missing request")?;
    let closed = m.gateway_disconnect(issue.next,8);
    let lost = m.gateway_failed(closed,tx.ticket)?;
    if is_some(lost.reply) { return err("disconnected client"); }
    let paused = m.gateway_status(lost.next).paused;
    print(f"Paused until recovery: {paused}");
    // Simulate a port reset and a full silent interval.
    let silent = m.gateway_step(lost.next,4011,4011,b"")?;
    let ready = m.gateway_resume(silent.next)?;
    if m.gateway_status(ready).paused { return err("still paused"); }
    ok(())
}
```

```text
Paused until recovery: true
```

### `modbus.gateway_failed`

Report an unavailable port or an incomplete write by ticket. A connected
client receives exception `0x0a`. The gateway pauses even if only part of
the request was written. It never automatically repeats a write.

### `modbus.gateway_disconnect`

Drop the session's queued requests. Its active exchange retains ownership
of the line until completion or failure, with no client delivery.

### `modbus.gateway_resume`

A timeout or transport failure stops all dispatch. Drain or reset the
adapter and establish that no earlier response can still arrive. Keep
feeding observations to `gateway_step`. Every new byte restarts the
quiet timer. Resume only after confirming recovery and observing a full
separator. RTU carries no TCP transaction ID, so a silent interval alone
cannot distinguish a late response from the next one.

### `modbus.gateway_status`

Read the queue length, current ticket and the remaining quiet and
response intervals in microseconds. Use `waiting` to distinguish a
transmission in progress from a station that owes a reply. A paused
line can still accept requests within its capacity.
