# Shared runtime support

The [texture kernels](texture_channels.rv) validate the whole rectangle
before the [image adapter](../../stdlib/runtime/texture_adapter.rv) detaches
shared planes. The same gather and scatter loops serve full frames and crops.
The [PPM reader](texture_ppm.rv) decodes P3 samples in place and checks
the binary P6 range before the host copies a single RGB plane.

The [PNG texture reader](texture_png.rv) uses the raster decoder with
16-bit high-byte conversion. The [writer](texture_write.rv) emits the same
unfiltered RGB or RGBA rows in stored blocks. The [texture adapter](../../stdlib/runtime/png_adapter.rv)
owns the file and channel buffers.

The GLB reader checks [file chunks and images](glb_file.rv), validates
[mesh accessors](glb_mesh.rv) and reads [vertex data](glb_vertex.rv)
from the original file. The [runtime adapter](../../stdlib/runtime/glb_adapter.rv)
keeps the byte buffer alive.

The [task inspector](task_snapshot.rv) writes live and final samples using
the same JSON codec. The [runtime](../../stdlib/runtime/trace.rv) copies the
bounded task table under its lock and formats the sample after releasing it.
The same source labels feed panic reports. A panic includes its callers
in stack order and the parent task's spawn site if one was recorded.

[Record values](record_values.rv) preserve the shape and numeric widths
of typed values crossing format boundaries. The SDK also uses helpers
here for tasks, service requests, storage and process I/O. The
[worker protocol](worker_messages.rv) decodes launch arguments and owns the
stream budgets and download metadata for [compiled web apps](../../web/runtime/README.md).

Use [the library recipes](../../mk/library.mk) to see which callers
compile each file. Keep source basenames unique across the
[standard library](../README.md), including helpers used by several targets.

[Timer registrations](timer_queue.rv) use an ordered map of absolute
deadlines and unique registration numbers. [Queue checks](../../tests/contracts/stdlib/timer_queue.rv)
compare insertion, cancellation and delivery against a sorted list.

[Runnable children](ready_tasks.rv) records whether a child is parked,
queued or being polled. The [state tests](../../tests/contracts/stdlib/ready_tasks.rv)
compare each transition with an independent model of queue membership.
The same file sets the allowance for ready channel and permit operations.
[Poll accounting](../../stdlib/modules/task/task_budget.rv) restores the
outer allowance after a nested driver and skips charges for pending waits.

[Host dispatch](shared_dispatch.rv) tracks a shared runtime's live jobs
and chosen driver. [Signals](shared_signals.rv) preserve waiter order
across notifications and cancellation. [Duplex buffers](shared_stream.rv)
enforce independent write limits in each direction. See the [host adapter](../../stdlib/shared_runtime/README.md).
