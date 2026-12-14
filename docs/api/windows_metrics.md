# Read Windows performance counters

Use `use sdk windows_metrics;` to sample local Windows performance
counters. Include `--package windows_metrics` or the release packages
when preparing a [portable kit](../portable-sdk.md).

## Sample CPU and available memory

Request just the groups you need. A zero is a valid measurement.
Check each field independently.

```rustv
use sdk windows_metrics;
use std math;

fn main() {
    let sample = await_rust(windows_metrics.performance(true, true, false));
    if let some(values) = sample {
        if let some(cpu) = values.cpu_percent {
            print(option_unwrap_or(math.fixed64(cpu, 1), "?") + "% CPU");
        }
        if let some(memory) = values.available_mb {
            print(option_unwrap_or(math.fixed64(memory, 0), "?") + " MB available");
        }
    }
}
```

### `windows_metrics.performance`

The three flags select CPU, memory and disk, in that order. The result
is `option<windows_metrics.Performance>`. Every field is `option<f64>`.

| Group | Fields | Units |
| --- | --- | --- |
| CPU | `cpu_percent`, `queue_length` | Total processor time in percent and the number of threads waiting for a processor |
| Memory | `available_mb`, `pages_per_second` | Available MBytes and pages per second |
| Disk | `reads_per_second`, `writes_per_second`, `seconds_per_transfer` | Total physical disk reads and writes per second and average transfer time in seconds |

All requested counters share a local Performance Data Helper query.
[English counter paths](https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhaddenglishcounterw)
work across Windows display languages. The worker takes
[two samples](https://learn.microsoft.com/en-us/windows/win32/perfctrs/collecting-performance-data)
a second apart and checks [each formatted result](https://learn.microsoft.com/en-us/windows/win32/api/pdh/nf-pdh-pdhgetformattedcountervalue).
A disabled, invalid or missing counter leaves its field empty.

The call returns `none()` outside Windows, with all groups off, when no
values are available or while another query is active. The worker waits
up to three seconds. A stalled provider keeps the single query slot
until it returns, so repeated calls cannot accumulate blocked queries.
