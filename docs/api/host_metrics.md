# Read memory and CPU counters

Use `use sdk host_metrics;` in the standard SDK or [standalone kit](../toolchain.md#use-packages-in-a-standalone-command). For a [portable SDK](../portable-sdk.md) add `--package host_metrics` when preparing the kit. A missing measurement returns `none()` for that reading or field.

## Size a worker pool

Read the parallelism available to this process, falling back to one worker. Report physical memory separately. A container may have a lower memory limit than the machine.

```rustv
use sdk host_metrics;

fn main() {
    let workers = option_unwrap_or(host_metrics.parallelism(), 1);
    print(int_text(workers));
    if let some(online) = host_metrics.logical_processors() {
        print(int_text(online));
    }
    if let some(memory) = host_metrics.memory() {
        print(int_text(memory.available));
    }
}
```

### `host_metrics.parallelism`

Estimate how many tasks the process can run concurrently. Save this value outside a busy loop.

### `host_metrics.logical_processors`

Count the online logical processors on the machine. The operating system may allow this process to use only a subset.

### `host_metrics.memory`

Read physical memory in bytes and any available swap counters. Consult the [platform notes](../host-metrics.md) for the meaning of available memory.

## Describe the processor

Read the model and both processor counts in one call. Skip any field the
operating system cannot provide.

```rustv
use sdk host_metrics;

fn main() {
    let cpu = host_metrics.topology();
    if let some(name) = cpu.model { print(name); }
    if let some(cores) = cpu.physical_cores { print(int_text(cores)); }
    if let some(online) = cpu.logical_processors { print(int_text(online)); }
}
```

### `host_metrics.topology`

Read the CPU `model`, `physical_cores` and `logical_processors` together.
Each field is optional. Hardware threads may share one core. Keep an
unavailable core count unknown. Use `parallelism()` for scheduling.

## Inspect a running system

Report uptime in seconds, cumulative idle ticks and the one minute load average. Skip unavailable samples.

```rustv
use sdk host_metrics;
use std math;

fn main() {
    if let some(seconds) = host_metrics.uptime() {
        print(int_text(seconds));
    }
    if let some(ticks) = host_metrics.cpu() {
        print(int_text(ticks.idle));
    }
    if let some(load) = host_metrics.load() {
        print(option_unwrap_or(math.fixed64(load.one, 2), "?"));
    }
}
```

### `host_metrics.cpu`

Read cumulative CPU counters. Take a second sample after a delay. If the total grew and the idle counter stayed level or grew, divide the idle change by the total change to obtain the idle fraction.

### `host_metrics.load`

Read one, five and fifteen minute load averages. Windows returns `none()`.

### `host_metrics.uptime`

Read elapsed whole seconds since the system started. An uptime of zero is valid during the first second.
