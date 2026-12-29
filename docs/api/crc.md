# Check data with cyclic redundancy checks

Import `use std crc;` to compute the CRCs that file formats, serial protocols, buses and storage devices use. Every model follows the Rocksoft parameter model of the [CRC RevEng catalogue](https://reveng.sourceforge.io/crc-catalogue/all.htm). The module includes 111 of its models, from 3 to 64 bits wide, and builds others from a datasheet's parameters. It also continues a CRC across chunks, joins CRCs of separate parts, frames messages and finds the catalogued models that match a captured checksum. The [module is written in RustV](../../core/crc/crc.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly. For the IEEE CRC-32 alone, [`hash.crc32`](hash.md#check-a-compressed-stream) is also available.

A [`crc.Model`](../api-types.md#crcmodel) combines [`crc.Params`](../api-types.md#crcparams) with a 256-entry lookup table, so the CRC advances a byte at a time. Every CRC is an `int` below 2<sup>width</sup>.

| Parameter | Meaning |
| --- | --- |
| `width` | Register size in bits, 1 through 64 |
| `poly` | Generator polynomial without its top x<sup>width</sup> term, written most significant bit first |
| `init` | Register contents before the first byte |
| `reflect_in` | Feed each byte least significant bit first |
| `reflect_out` | Reverse the register before the final XOR |
| `xorout` | Value XORed into the register to give the CRC |

## Check a message

`model` looks up a catalogue name such as `CRC-16/IBM-3740`. Names are case-insensitive and surrounding spaces are ignored. Common older names are also accepted: `CRC-32`, `PKZIP`, `CRC-32C`, `CRC-16/CCITT-FALSE`, `CRC-16/X-25`, `CRC-16/CCITT` (the Kermit CRC), `XMODEM`, `MODBUS`, `CRC-8/MAXIM`, `CRC-64` and `CRC-64/GO-ECMA`, among others. `check` gives the CRC of the ASCII digits `123456789`, which datasheets and the catalogue list for each model.

```rustv
use std crc;

fn main() -> result<unit> {
    let zip = option_ok_or(crc.model("CRC-32"), "unknown model")?;
    let sum = crc.checksum(zip, b"The quick brown fox jumps over the lazy dog");
    print(f"{crc.name(zip)} {sum:08x}");
    for name in ["crc-16/ccitt-false", "MODBUS", "CRC-32C", "CRC-64/XZ"] {
        let m = option_ok_or(crc.model(name), f"unknown model {name}")?;
        print(f"{name} is {crc.name(m)}, check {crc.check(m):x}");
    }
    let names = crc.names();
    print(f"{list_len(names)} models from {names[0]} to {names[list_len(names) - 1]}");
    if crc.model("CRC-99") == none() { print("CRC-99 is not catalogued"); }
    ok(())
}
```

```text
CRC-32/ISO-HDLC 414fa339
crc-16/ccitt-false is CRC-16/IBM-3740, check 29b1
MODBUS is CRC-16/MODBUS, check 4b37
CRC-32C is CRC-32/ISCSI, check e3069283
CRC-64/XZ is CRC-64/XZ, check 995dc9bbdf1939fa
111 models from CRC-3/GSM to CRC-64/XZ
CRC-99 is not catalogued
```

### `crc.model`

Look up a catalogued model by its catalogue name or a common alias. Unknown names give `none()`.

### `crc.checksum`

Calculate the CRC of a byte buffer. An empty buffer gives the model's initial value after the final reflection and XOR.

### `crc.name`

Return the catalogue name of a model, or the name passed to `crc.custom`.

### `crc.check`

Calculate the CRC of the nine ASCII digits `123456789`. Compare it with the check value in a datasheet to confirm a model's parameters.

### `crc.names`

List the catalogue names in order of width, then name.

## Process data in pieces

`update` continues a CRC from an earlier result, so a stream can be checked one chunk at a time. Start from `checksum` of an empty buffer. `combine` gives the CRC of two parts joined together from the CRC of each part and the length of the second part, so separate workers or file blocks can be checked independently. It runs in time proportional to the logarithm of the length, and the length can exceed any buffer.

```rustv
use std crc;
use std bytes;

fn main() -> result<unit> {
    let m = option_ok_or(crc.model("CRC-32C"), "unknown model")?;
    let chunks = [b"sensor log\n", b"21.5 C\n", b"21.7 C\n"];
    let mut running = crc.checksum(m, b"");
    for chunk in chunks { running = crc.update(m, running, chunk); }
    print(f"streamed {running:08x}, whole {crc.checksum(m, bytes.join(chunks, b"")):08x}");
    // Two workers check separate halves. combine needs only the second length.
    let first = b"first half, ";
    let second = b"second half";
    let joined = crc.combine(m, crc.checksum(m, first), crc.checksum(m, second), bytes.len(second));
    print(f"combined {joined:08x}, whole {crc.checksum(m, bytes.concat(first, second)):08x}");
    ok(())
}
```

```text
streamed 2229da72, whole 2229da72
combined 11db6189, whole 11db6189
```

### `crc.update`

Continue a CRC from the result for the preceding data, like `crc32(previous, data)` in zlib. Only the low `width` bits of `previous` are used.

### `crc.combine`

Calculate the CRC of `A` followed by `B` from the CRC of `A`, the CRC of `B` and the length of `B` in bytes. This is the generalization of zlib's `crc32_combine` to every model.

## Frame a message

`append` adds the CRC after the data, and `verify` checks a message that ends with its CRC. Models with reflected output send the CRC least significant byte first, as Ethernet, Modbus RTU and HDLC do. Other models send it most significant byte first, as XMODEM does. Both need a width that is a whole number of bytes. `append` returns an error for other widths, and `verify` returns `false`. Every catalogued generator detects any single-bit error.

```rustv
use std crc;
use std bytes;
use std encoding;

fn main() -> result<unit> {
    // Read three holding registers from Modbus unit 1, starting at 107.
    let rtu = option_ok_or(crc.model("CRC-16/MODBUS"), "unknown model")?;
    let request = crc.append(rtu, hex"0103006b0003")?;
    print(encoding.hex(request));
    print(f"{crc.verify(rtu, request)} {crc.verify(rtu, hex"0103006b00037617")}");
    let xmodem = option_ok_or(crc.model("XMODEM"), "unknown model")?;
    print(encoding.hex(crc.append(xmodem, b"123456789")?));
    let usb = option_ok_or(crc.model("CRC-5/USB"), "unknown model")?;
    if let err(problem) = crc.append(usb, hex"e8") { print(problem); }
    ok(())
}
```

```text
0103006b00037417
true false
31323334353637383931c3
CRC-5/USB is 5 bits wide; an appended CRC needs whole bytes
```

### `crc.append`

Return the data followed by its CRC in the model's byte order. Widths that are not a multiple of 8 return an error.

### `crc.verify`

Check that a message ends with the correct CRC of the bytes before it. Messages shorter than the CRC and models whose width is not a multiple of 8 give `false`.

## Define a custom CRC

`custom` builds a model from a datasheet's parameters and a name of your choice. Compare its `check` value with the datasheet before relying on it. `params` returns a model's parameters, and `table` returns the 256 lookup entries, for example to generate a table for C firmware. Reflected models store reflected entries. Models narrower than 8 bits without reflected input store each entry shifted to the top of a byte.

```rustv
use std crc;

fn main() -> result<unit> {
    // A datasheet lists CRC-16 with polynomial 0x3d65, reflected input and
    // output, initial value 0 and final XOR 0xffff.
    let spec = crc.Params(16, 0x3d65, 0, true, true, 0xffff);
    let mine = crc.custom("meter", spec)?;
    print(f"{crc.name(mine)} check {crc.check(mine):04x}");
    let known = option_ok_or(crc.model("CRC-16/DNP"), "unknown model")?;
    print(f"same as {crc.name(known)}: {crc.params(known) == spec}");
    let t = crc.table(mine);
    print(f"table {t[0]:04x} {t[1]:04x} {t[2]:04x} {t[255]:04x}");
    if let err(problem) = crc.custom("wide", crc.Params(8, 0x107, 0, false, false, 0)) { print(problem); }
    ok(())
}
```

```text
meter check ea82
same as CRC-16/DNP: true
table 0000 365e 6cbc 1235
poly, init and xorout must fit in 8 bits
```

### `crc.Params`

Describe a CRC with `int width`, `int poly`, `int init`, `bool reflect_in`, `bool reflect_out` and `int xorout`, as in the table above.

### `crc.custom`

Build a model from parameters. Widths outside 1 through 64, or a polynomial, initial value or final XOR that does not fit in the width, return an error.

### `crc.params`

Return the parameters of a model.

### `crc.table`

Return the 256-entry lookup table that advances the register by one byte.

## Identify an unknown checksum

`identify` lists the catalogued models that give a CRC for a message. Short CRCs often match more than one model, so check a second message and keep the names that match both.

```rustv
use std crc;

fn main() -> result<unit> {
    // Two frames captured from a sensor, each with an 8-bit trailer.
    let first = crc.identify(b"123456789", 0xa1);
    let second = crc.identify(b"T=0.2", 0x9e);
    print(text_join(first, ", "));
    print(text_join(second, ", "));
    let mut both = list<text>();
    for name in first { if list_contains(second, name) { push(both, name); } }
    let found = text_join(both, ", ");
    print(f"both frames: {found}");
    ok(())
}
```

```text
CRC-8/I-432-1, CRC-8/MAXIM-DOW
CRC-8/AUTOSAR, CRC-8/MAXIM-DOW
both frames: CRC-8/MAXIM-DOW
```

### `crc.identify`

List, in catalogue order, the names of every catalogued model whose CRC of the data equals the value.
