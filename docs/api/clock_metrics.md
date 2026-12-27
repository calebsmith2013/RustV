# Read Linux clock synchronization

Use `use sdk clock_metrics;` to inspect the Linux kernel's clock
discipline. Prepare a [portable SDK](../portable-sdk.md) with
`--package clock_metrics` or the release packages.
To add the binding to a current or 0.0.2 kit, [extend a copy](../portable-sdk.md#extend-an-installed-sdk-offline).
The reader calls the system clock interface directly and needs no precompiled Rust crates.

## Distinguish a clock fault from a missing reading

Report synchronization as observed by the local kernel. Preserve the
unavailable case on systems where there is no reading.

```rustv
use sdk clock_metrics;

fn main() {
    if let some(clock) = clock_metrics.linux_discipline() {
        if clock.synchronized { print("Kernel reports synchronized"); }
        else { print("Kernel reports unsynchronized or a clock fault"); }
    } else {
        print("No kernel clock reading");
    }
}
```

### `clock_metrics.linux_discipline`

Returns `option<clock_metrics.Discipline>`. The reader uses a single
[Linux adjtimex query](https://man7.org/linux/man-pages/man2/adjtimex.2.html)
with all mode bits clear. It reads the local clock without setting
parameters, starting tools or contacting a time service.

`state` is the kernel result. A value of 0 means normal operation.
Values 1 and 2 signal pending leap insertion or deletion. Values 3 and 4
indicate insertion in progress or a completed leap transition.
A value of 5 means a clock fault or lack of synchronization.
`status_flags` preserves the kernel status bits. `synchronized` is true
when the state differs from 5 and the unsynchronized bit is clear.

A failed query, unknown state or unsupported platform gives `none()`.
An observed fault still returns a sample. This check cannot establish the
clock's absolute accuracy or the state of a separate time service.
