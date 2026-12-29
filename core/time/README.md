# time

Measure intervals and format timestamps. Import with `use std time;`.

[API guide](../../docs/api/time.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Measure elapsed time | `time.monotonic_ms`, `time.sleep` |
| Convert a date to UTC | `time.parse_rfc3339`, `time.format_rfc3339`, `time.format_utc` |
| Record a wall-clock reading | `time.now_rfc3339`, `time.unix_ms`, `time.unix_nanos_le` |
| Show local time for a UTC instant | `time.zone_offset`, `time.format_zoned` |

## Source files

[`time.rv`](time.rv) [`civil_calendar.rv`](civil_calendar.rv) [`clock_read.rv`](clock_read.rv) [`utc.rv`](utc.rv) [`zone_lookup.rv`](zone_lookup.rv)

The [SDK adapter](../../stdlib/modules/time/time.rv) links the implementation to the native runtime.

## Tests

[`stdlib.time`](../../tests/contracts/stdlib/time.rv) · [`stdlib.clock_read`](../../tests/contracts/stdlib/clock_read.rv) · [`stdlib.time_zones`](../../tests/contracts/stdlib/time_zones.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.time stdlib.clock_read stdlib.time_zones --stage 2
```
