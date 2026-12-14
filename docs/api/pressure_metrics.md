# Read Linux pressure and group limits

Use `use sdk pressure_metrics;` to read Linux resource accounting from
a desktop or server program. Include `--package pressure_metrics` or the
release packages when preparing a [portable kit](../portable-sdk.md).
If the matching `rustv_std` and libc are already installed, you can
[extend the kit offline](../portable-sdk.md#extend-an-installed-sdk-offline).
The calls use the SDK worker pool. They take no process IDs or paths.

## Choose a measurement scope

Try the current process's group first. Read the system memory file
only if the group lacks it. Preserve the source when reporting a value.

```rustv
use sdk pressure_metrics;

fn main() {
    if let some(group) = await_rust(pressure_metrics.current_group()) {
        if let some(reading) = group.pressure.memory {
            print("Process group");
            print(reading);
            return;
        }
    }
    let system = await_rust(pressure_metrics.system(false, true, false));
    if let some(reading) = system.memory {
        print("System view");
        print(reading);
    }
}
```

### `pressure_metrics.current_group`

Return a verified [cgroup v2](https://docs.kernel.org/admin-guide/cgroup-v2.html)
observation for the current process. The optional text fields are
`pressure.cpu`, `pressure.memory`, `pressure.io`, `memory_current`,
`memory_max`, `cpu_max` and `cpu_stat`. They retain the kernel's file
format, including exact counters and the `max` marker for a local limit.
A parent can impose a tighter limit. `non_root` indicates that the
visible membership path differs from `/`.

If the group is unavailable, cannot be verified or changes during the
sample, the result is `none()`. The same applies on other operating
systems. An absent controller leaves its own fields empty.

### `pressure_metrics.system`

Request CPU, memory and I/O files from `/proc/pressure` with three
booleans in that order. The result has an optional text field per
resource. A skipped, unavailable, non-UTF-8 or oversized file leaves
its field absent. All fields are absent outside Linux. Each pressure
and limit file has a 16 KiB cap.

[Linux pressure stall information](https://docs.kernel.org/accounting/psi.html)
reports time spent waiting for resources. The system view can include
workloads beyond the process's group. Ignore system CPU `full`, whose
compatibility value has no defined measurement.
