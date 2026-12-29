# Format sizes, durations and counts for people

Import `use std humanize;` to turn byte counts, milliseconds and large numbers into short text for logs, progress bars and status lines, and to read sizes and durations typed in a configuration file. Every function rounds with integer arithmetic, so a value prints the same way on every target. Words and number formats are English. The [module is written in RustV](../../core/humanize/humanize.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly.

## Show a file size

`size` uses binary units that step by 1024, and `si_size` uses decimal units that step by 1000. Both show whole bytes below the first step and one decimal place above it, rounding the last digit half up.

```rustv
use std humanize;

fn main() -> result<unit> {
    print(humanize.size(1023));
    print(humanize.size(1536));
    print(humanize.size(5368709120));
    print(humanize.si_size(1234567));
    print(int_text(humanize.parse_size("1.5 KiB")?));
    print(int_text(humanize.parse_size("2kB")?));
    print(int_text(humanize.parse_size("3M")?));
    print(f"{is_err(humanize.parse_size(\"4 parsecs\"))}");
    ok(())
}
```

```text
1023 B
1.5 KiB
5.0 GiB
1.2 MB
1536
2000
3145728
true
```

### `humanize.size`

Format a byte count with `B`, `KiB`, `MiB`, `GiB`, `TiB`, `PiB` or `EiB`. A value that rounds up to 1024 of one unit moves to the next unit, so `1048575` shows as `1.0 MiB`.

### `humanize.si_size`

Format a byte count with `B`, `kB`, `MB`, `GB`, `TB`, `PB` or `EB`, stepping by 1000.

### `humanize.parse_size`

Read a whole or decimal number followed by an optional unit, with optional spaces between them. Units ignore case. As in GNU coreutils, `KiB` and a bare `K` mean 1024 while `kB` and `KB` mean 1000, and the same rule applies up to `E`. A plain number or `B` counts bytes. The result rounds down to a whole byte. Return an error for a negative or unknown value or a size above the largest `int`.

## Report how long something took

`duration` lists days, hours, minutes, seconds and milliseconds, leaving out units that are zero. `parse_duration` reads the same notation back. `clock` shows seconds as a stopwatch reading.

```rustv
use std humanize;

fn main() -> result<unit> {
    print(humanize.duration(90061005));
    print(humanize.duration(5400000));
    print(humanize.duration(0));
    print(int_text(humanize.parse_duration("1h30m")?));
    print(int_text(humanize.parse_duration("1.5s")?));
    print(int_text(humanize.parse_duration("2d 4h")?));
    print(humanize.clock(62));
    print(humanize.clock(3723));
    ok(())
}
```

```text
1d 1h 1m 1s 5ms
1h 30m
0s
5400000
1500
187200000
1:02
1:02:03
```

### `humanize.duration`

Format milliseconds with the units `d`, `h`, `m`, `s` and `ms`, separated by spaces. Zero is `0s`.

### `humanize.parse_duration`

Read one or more number and unit pairs into milliseconds. Units are lowercase `ms`, `s`, `m`, `h`, `d` and `w`, and spaces may separate the parts. A number may have a decimal fraction, and each part rounds down to a whole millisecond. A bare `0` is zero. Return an error for a missing or unknown unit, a sign or a total above the largest `int`.

### `humanize.clock`

Format seconds as `minutes:seconds`, or as `hours:minutes:seconds` from one hour. Minutes and seconds after the first field have two digits, and hours are not limited to a day.

## Describe when something happened

`relative` turns a signed number of seconds into a phrase. A positive offset lies in the future and a negative one in the past. The phrase uses the largest unit that fits and rounds down.

```rustv
use std humanize;

fn main() {
    print(humanize.relative(-300i64));
    print(humanize.relative(180i64));
    print(humanize.relative(-90000i64));
    print(humanize.relative(0i64));
}
```

```text
5 minutes ago
in 3 minutes
1 day ago
now
```

### `humanize.relative`

Describe an offset in seconds with seconds, minutes, hours, days, weeks, months of 30 days or years of 365 days. Zero is `now`.

## Write numbers in words

Counts read more naturally with separators, a compact suffix, an ordinal ending or an English noun. `roman` and `parse_roman` convert between integers and canonical Roman numerals.

```rustv
use std humanize;

fn main() {
    print(humanize.thousands(1234567, ","));
    print(humanize.compact(1234));
    print(humanize.compact(1500000));
    print(humanize.ordinal(22));
    print(humanize.plural(3, "file", "files"));
    print(humanize.words(1042));
    print(option_unwrap_or(humanize.roman(1994), ""));
    print(int_text(option_unwrap_or(humanize.parse_roman("mmxxiv"), 0)));
}
```

```text
1,234,567
1.2K
1.5M
22nd
3 files
one thousand forty-two
MCMXCIV
2024
```

### `humanize.thousands`

Insert a separator between each group of three digits, counting from the right.

### `humanize.compact`

Abbreviate a count with `K`, `M`, `B` or `T`. Values below 10 of a unit keep one decimal place when it is not zero, and larger values round to a whole number, so `1250` is `1.3K` and `12345` is `12K`. A value that rounds up to 1000 of one unit moves to the next. Counts below 1000 are unchanged.

### `humanize.ordinal`

Append `st`, `nd`, `rd` or `th`. Numbers ending in 11, 12 or 13 take `th`.

### `humanize.plural`

Return the count followed by the singular word for exactly one and the plural word otherwise.

### `humanize.words`

Spell a number in English on the short scale, as in `one million two hundred thousand`. Tens and units join with a hyphen and the text omits `and`.

### `humanize.roman`

Return the canonical Roman numeral for 1 through 3999, or `none()` outside that range.

### `humanize.parse_roman`

Read a Roman numeral in either case. Return `none()` unless the text is the canonical form of a number from 1 to 3999, so `IIII` and `IC` are rejected.

## Join a list in a sentence

`join` separates items with commas and puts a conjunction before the last one, without a serial comma.

```rustv
use std humanize;

fn main() {
    print(humanize.join(["red", "green", "blue"], "and"));
    print(humanize.join(["tea", "coffee"], "or"));
    print(humanize.join(["water"], "and"));
}
```

```text
red, green and blue
tea or coffee
water
```

### `humanize.join`

Join items with `, ` and put the conjunction, surrounded by spaces, before the last item. Return the only item unchanged and empty text for an empty list.
