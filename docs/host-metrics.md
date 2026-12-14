# Local capacity and CPU counters

Import `use sdk host_metrics;` for [memory and CPU counters](api/host_metrics.md).
The standard SDK includes these bindings. When preparing a [portable SDK](portable-sdk.md), select `--package host_metrics`.
The application never starts a command or needs a platform-specific import.

| Function | Optional result |
| --- | --- |
| `memory()` | `total` and `available` physical bytes, with optional `swap_total` and `swap_available` bytes |
| `cpu()` | Cumulative `total` and `idle` counters with optional `iowait` and `steal` counters |
| `load()` | One, five and fifteen minute load averages in `one`, `five` and `fifteen` as doubles |
| `uptime()` | Whole seconds since startup |
| `topology()` | Optional processor `model`, `physical_cores` and `logical_processors` within one record |
| `logical_processors()` | Online logical processor count |
| `parallelism()` | Approximate concurrency available to the calling process |

The calls are independent. A failed or unsupported measurement yields
`none()`. A reported zero remains a valid reading. Counter units depend
on the operating system. Sample twice around a delay, reject decreasing
counters or a zero total change, and subtract the fraction of idle change
from one to compute busy time. Avoid adding idle to the total. A process
can have less parallelism than the machine has processors.

- Linux reads bounded procfs memory, uptime and aggregate CPU data.
  Topology reads up to 4 MiB from `/proc/cpuinfo`. A physical count requires
  unique processor IDs for every online logical processor and a socket
  and core ID for each. Threads sharing a socket and core count once.
  Available memory falls back to free memory. Idle includes I/O wait.
  User and nice already include their guest time. Host capacity can exceed
  a container's memory limit.
- macOS uses Mach counters and sysctl. The topology fields come from
  `hw.physicalcpu`, `hw.logicalcpu` and `machdep.cpu.brand_string`.
  The Mach free count includes
  speculative pages. This is a free-page estimate. Tick counters can wrap.
- Windows counts the core records returned by [GetLogicalProcessorInformationEx](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-getlogicalprocessorinformationex).
  On x86-64 the optional model comes from the [CPU brand string](https://learn.microsoft.com/en-us/cpp/intrinsics/cpuid-cpuidex).
  Windows uses [GlobalMemoryStatusEx](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-globalmemorystatusex)
  for physical memory. The [commit counters](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/ns-sysinfoapi-memorystatusex)
  cannot establish swap capacity. Load and swap readings stay absent.
  [GetSystemTimes](https://learn.microsoft.com/en-us/windows/win32/api/processthreadsapi/nf-processthreadsapi-getsystemtimes)
  includes idle in kernel time and may only describe one processor group.
  The package declines a system-wide CPU sample above 64 logical processors.
  [GetTickCount64](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/nf-sysinfoapi-gettickcount64)
  provides uptime.

## Verify a native build

From the source tree with a matching portable SDK at `$SDK`, run
the [sample](../tests/host_metrics.rv). It checks ranges without
printing machine data.

```sh
cargo test --manifest-path stdlib/Cargo.toml --locked -p host_metrics
"$SDK/rustv1" build tests/host_metrics.rv -o build/host-metrics
build/host-metrics
```
