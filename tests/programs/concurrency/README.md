# Tasks and streams

Programs for channel behavior, cancellation, deadlines and controlled clocks.

- [`local_services.rv`](local_services.rv) runs native utilities without the shared executor.
- [`standalone_syntax.rv`](standalone_syntax.rv) checks the standalone parser separately from portable utilities.
- [`command_pool.rv`](command_pool.rv) normalizes Unicode text on two workers and stops partway through a batch.
- [`task_channels.rv`](task_channels.rv)
- [`task_clock.rv`](task_clock.rv) records successful and cancelled channel selections.
- [`paused_clock.rv`](paused_clock.rv) checks explicit jumps, equal deadlines and child notifications with `rustv test --virtual-time`.
- [`task_deadlines.rv`](task_deadlines.rv)
- [`task_stats.rv`](task_stats.rv) runs parallel table summaries without an explicit task import.
- [`streams.rv`](streams.rv)

[Program index](../README.md) · [Test drivers](../../README.md)
