# Measure intervals and format timestamps

Use a monotonic clock for durations and Unix time for stored events. Timestamps with a UTC offset can be converted into an absolute instant before comparison.

## Measure elapsed time

Take two readings from the same process and subtract the earlier one. Scheduling can make this delay longer than the requested ten milliseconds.

```rustv
use std time;

fn main() {
    let start = time.monotonic_ms();
    time.sleep(10);
    print(int_text(time.monotonic_ms() - start));
}
```

### `time.monotonic_ms`

Return whole milliseconds since this process first called the monotonic clock. Only differences between readings in the same process are meaningful.

### `time.sleep`

Suspend the current task for the requested number of milliseconds. Other runnable tasks can progress while it waits.

## Convert a date to UTC

Parse an explicit offset and print the same instant in UTC. The first line is `1970-01-01T00:00:00.250Z`. Use seconds and nanoseconds separately if milliseconds would lose detail.

```rustv
use std time;

fn main() -> result<unit> {
    let stamp = time.parse_rfc3339("1970-01-01T01:00:00.250+01:00")?;
    print(time.format_rfc3339(stamp)?);
    print(time.format_utc(0, 250000001)?);
    return ok(());
}
```

### `time.parse_rfc3339`

Parse an RFC 3339 instant into whole Unix milliseconds, discarding sub-millisecond precision. Invalid input, leap seconds, instants before 1970 and UTC years beyond 9999 return errors.

### `time.format_rfc3339`

Format Unix milliseconds as UTC with three fractional digits and a final `Z`. The latest supported year is 9999.

### `time.format_utc`

Format Unix seconds and a fractional nanosecond count as RFC 3339 with a UTC offset. The fraction must be below one billion and the resulting year at most 9999.

## Record a wall-clock reading

Pick a representation for your consumer. These calls sample the clock independently, so the text and binary values can describe slightly different instants.

```rustv
use std time;
use std encoding;

fn main() -> result<unit> {
    print(time.now_rfc3339()?);
    print(int_text(time.unix_ms()?));
    print(encoding.hex(time.unix_nanos_le()));
    return ok(());
}
```

### `time.now_rfc3339`

Read the current wall clock and return a UTC RFC 3339 string with millisecond precision. Clock and date formatting errors propagate to the caller.

### `time.unix_ms`

Read whole milliseconds since the Unix epoch. A system clock before the epoch or a value too large for `int` produces an error.

### `time.unix_nanos_le`

Encode the current Unix nanosecond count as 16 little-endian bytes. A clock before the epoch yields sixteen zero bytes.
