# RustV expansion suggestions

These are open ideas from the 0.1.0 development cycle. The [development notes](PROJECT-CONTEXT/development.md) track release work. The [changelog](CHANGELOG.md) records what has landed.

## Where to start

**Resolving conflicting changes** is a useful next project. [Signal Desk](examples/lantern/signal_desk.rv) already supports [batch reviews](docs/api/datagrid.md#review-a-batch-of-changes) and one level of undo. When a local save changes elsewhere, it currently stops the write.

| Next project | First result someone can use | Build on |
| --- | --- | --- |
| [Resolve conflicting edits](#interfaces-and-forms) | Reload a changed file and compare local and saved values before choosing which ones to keep | Signal Desk and batch reviews |
| [Resume a browser upload](#http-and-web-applications) | Close a tab midway and finish the transfer after the receiver restarts | Waypoint and Carry |
| [Design a game route](#lantern-and-game-tools) | Draw a path and immediately play it | Petal Post and the shared canvas |
| [Restore an animation](#tensors-and-machine-learning) | Compare frames, correct one and export the sheet | Loupe Studio and sprite atlases |
| [Route device interrupts](#operating-systems) | Deliver timer and keyboard events through the I/O APIC with ACPI routing | [Pulse](examples/os/pulse.rv) and the x64 interrupt tables |
| [Check a physical board](#boards-and-connected-devices) | Compare real serial and timing traces to emulator output | Register Bank and Panel Meter |
| [Edit a long capture](#audio-and-signals) | Zoom, trim and filter a recording larger than available memory | Listening Room and the DSP filters |

The supporting ideas cover [language and runtime](#language-and-runtime), [data and storage](#data-and-storage) and [SDK tools](#sdk-and-ecosystem). Each row pairs a missing capability with a way to prove it. Keep the reusable behavior in pure RustV. Use the [source map](PROJECT-CONTEXT/structure.md) to find the shared implementation, sample and test directories.

## Interfaces and forms

Start with the [UI model](docs/api/ui.md), [form validation](docs/api/forms.md), [virtual table](docs/api/datagrid.md) and [text editor](docs/api/editing.md).

| Proposed addition | First acceptance test |
| --- | --- |
| Merge concurrent edits | Reconcile two windows editing the same table. Preserve independent changes, flag competing edits and reject a save if the underlying version changes during the comparison. |
| Platform input method events | Feed a native composition into `ui.preedit` and position the candidate window over a scrolled selection. Check cancellation on focus loss. |
| Multiline editing with shaped text and bidirectional selection | Mix Arabic, Latin, emoji and combining marks. Select a wrapped range by pointer and keyboard and copy the same logical text. |
| Platform accessibility bridges | Send `ui.access_changes` to a native bridge and complete a booking by keyboard and screen reader, including a modal dialog. |
| Theme and scale preferences | Change contrast, text size, motion and display scale at runtime. Keep buttons reachable at twice the font size and preserve the active field. |
| Window and document management | Open two documents, drag files between windows and cancel a close with unsaved changes. Restore each window's view independently. |
| Point-and-click form designer | Drag fields onto a layout, attach a rule and generate a RustV application. Reopen the design, move one field and preserve the user's event handlers. |
| Localized form resources | Switch language, number formatting, plural rules and reading direction while the draft contains an invalid number. Preserve the user's input. |

## HTTP and web applications

[Waypoint and Carry](docs/web-forms.md#resume-with-waypoint-and-carry) already resume from a receipt. [Parcel](examples/web/parcel.rv) handles batches. These proposals extend both examples to long-running services and browser clients.

| Proposed addition | First acceptance test |
| --- | --- |
| Browser transfer queue with persistent receipts | Pause two uploads, close the tab, restart Waypoint and reselect the files. Resume at the receiver's confirmed offsets and reject a different file with the same name. |
| Download manager with persistent range state | Interrupt a download and change the remote file. Discard stale ranges and publish only a complete, consistent result. |
| Typed JSON endpoints and response schemas | Extend request descriptions to JSON records, response types and error payloads. Check the generated OpenAPI file against success and failure replies. |
| Composable request filters and trace context | Attach a request ID, deadline and body limit to a group of routes. Match the logs for a completed stream, a rejected request and a disconnected client. |
| Graceful server shutdown | Stop accepting connections while a file is in flight. Finish accepted work up to a deadline, cancel remaining tasks and reclaim partial upload resources. |
| Live event streams with bounded history | Connect two browsers to a running sensor. Stall one, resume it by event ID and show a clear reset if its cursor has fallen out of history. |
| WebSocket rooms with bounded subscriber queues | Disconnect a slow consumer while another receives sequenced updates. Reconnect and reconstruct the same shared document from a snapshot and later events. |
| HTTPS services with multiple identities | Select certificates by server name, replace one identity independently and support optional client authentication with an explicit trust bundle. |
| Compressed response negotiation and caching | Request the same page as plain text and gzip. Check independent validators, cache selection, conditional requests and byte ranges. |
| Offline web projects with a durable outbox | Submit forms offline, restart the browser and reconnect twice. Deliver each edit once and expose conflicting versions for review. |

## Lantern and game tools

Build on [Petal Post](examples/lantern/petal_post.rv), [Lantern](docs/api/lantern.md), [navigation](docs/api/navigation.md) and [physics](docs/api/physics.md).

| Proposed addition | First acceptance test |
| --- | --- |
| Visual route editor with snapping, undo and live travel | Move a point under zoom, close the loop, undo, save and reload. Sample identical positions by distance in the editor and the game. |
| Layered tile and collision editor | Paint a large map in chunks, add one-way platforms and triggers, then replay a character crossing a chunk seam. Undo a brush stroke across both chunks. |
| Scene hierarchy, reusable objects and overrides | Place several copies of a door, edit their shared hinge and preserve one instance's custom lock. Detect reference cycles on import. |
| Timeline for sprite poses, event markers and skeletal blending | Blend a walk into a jump and cross several markers in one long frame. Seeking and replaying must fire each game event at the intended tick. |
| Stable entity handles and component queries | Spawn and remove actors during an update. Reuse slots while rejecting stale handles and compare the iteration order after loading a save. |
| Navigation meshes with changing obstacles | Route agents of different sizes through a doorway, close it mid-trip and update only affected paths. |
| Continuous collision for moving, rotating bodies | Sweep a fast convex object into a rotating platform. Compare contacts and final velocity with a fine-step simulation. |
| Rollback multiplayer and replay diagnostics | Inject delayed, duplicated and reordered inputs. Resimulate from snapshots and compare state at every tick with a local run. Report the first differing field. |
| Material and asset hot reload | Replace a texture and model while a scene runs. Preserve live handles on success and keep the last working scene on a bad import. |
| Sprite batching and visibility culling | Render a scrolling scene with thousands of sprites. Compare output with the simple draw loop, including transparent overlaps, and report draw calls and frame times. |
| 3D scene inspection and picking | Select a transformed mesh in a nested scene, edit its pose and inspect the same selection after export, reload and a camera move. |

## Tensors and machine learning

The [tensor](docs/api/tensor.md) and [autodiff](docs/api/autodiff.md) libraries already support convolutions and recurrent models. [Strided views](docs/api/tensor.md#crop-a-batch-without-copying-pixels) and [sparse matrices](docs/api/tensor.md#aggregate-sparse-features) have explicit backward operations. [Loupe Studio](docs/learning.md#edit-a-sprite-in-loupe-studio) and [Flagwatch](docs/text-models.md) give the next additions small, reproducible workloads. [Sparse training](docs/api/autodiff.md#train-sparse-connections) adds graph derivatives for cropped, reversed and broadcast inputs and independent weights at fixed coordinates.

| Proposed addition | First acceptance test |
| --- | --- |
| Frame-by-frame restoration in Loupe Studio | Open an atlas, compare two independently selected frames and retouch one. Export the sequence and verify frame names, order, transparency and untouched images. |
| Graph memory planning and activation recomputation | Train the same network with two memory budgets. Recompute selected activations with the same dropout decisions and compare gradients and peak memory. |
| Mixed precision with loss scaling | Store activations in a smaller format, accumulate updates at higher precision and skip a nonfinite step without corrupting optimizer state. |
| Depthwise image models and spatial transforms | Add trainable depthwise blocks and differentiable grid sampling. Check border pixels, grouped channels and finite differences on a small rotated mask. |
| Streaming training datasets | Shuffle file shards, prefetch bounded batches and apply seeded augmentations. Resume halfway through a shard and reproduce the next sample identities and updates. |
| Fine-tuning with low-rank adapters | Freeze a Flagwatch checkpoint, train only adapter matrices and reload the small delta. Verify unchanged base weights and compare merged and separate predictions. |
| Batched text decoding with reusable cache pages | Interleave prompts of different lengths, cancel one and reuse its storage. Match the logits of independent runs for every surviving sequence. |
| Model import with an explicit supported operator set | Import a small ONNX classifier and compare selected intermediate tensors with saved reference values. Reject an unsupported operator with its graph location. |
| Image annotation and evaluation | Correct proposed boxes and masks with the shared UI. Keep train and test inputs disjoint and report per-class precision, recall and overlap on a fixture set. |
| Local vector search for application data | Index document embeddings, filter by collection and persist the index. Compare the nearest matches against an exact search after insertions and deletions. |
| Accelerated execution behind the tensor API | Run matrix products and image filters through a second backend, compare with the portable CPU implementation and report unsupported operations and transfer costs. |

## Operating systems

The [kernel guide](docs/kernels.md) covers the current x64 UEFI handoff, polled devices, cooperative work and fatal exceptions. Start with [Cadence](examples/os/cadence.rv), the [native helpers](docs/api/native.md) and the [kernel contracts](tests/contracts/kernel/). Prove new paths in disposable emulator images before making hardware claims.

| Proposed addition | First acceptance test |
| --- | --- |
| More PC interrupt controllers | Route the timer and keyboard through an I/O APIC with ACPI interrupt overrides. Exercise x2APIC, stalled inputs and interrupt storms alongside the [legacy PIC path](docs/kernels.md#sleep-between-interrupts). |
| Interrupt routing and deferred work | Route events from two devices into bounded per-CPU queues. Stall a consumer, count overflow and recover without losing the next timer tick. |
| Typed device registers and DMA buffers | Describe register widths, access modes, alignment and buffer ownership in RustV. Exercise a simulated device that completes late and reject reuse of a buffer still in flight. |
| Live virtual memory management | Map, protect and unmap pages after boot. Exercise two address spaces using the same virtual address and roll back a failed mapping without leaking frames. |
| Isolated user programs and system calls | Load a small ELF program from the boot archive, pass it a console handle and collect its exit status. A fault in one program should leave another runnable. |
| Preemptive tasks with blocking waits | Run two CPU-bound jobs beside a sleeping reader. Verify progress, wakeup order, cancellation and task cleanup under a repeatable tick sequence. |
| Multiprocessor startup and synchronization | Boot one, two and four virtual CPUs. Give each a stack and work queue, pass messages between cores and verify every item completes once. |
| Shared filesystem interface | Mount a read-only boot archive and FAT volume under one namespace. Add a writable RAM filesystem and exercise relative paths, directory handles and removal of open files. |
| Modern VirtIO and durable writes | Extend [transitional PCI reads](docs/kernels.md#read-a-virtio-disk) to modern capability discovery and multiple outstanding requests. Add a separately enabled write path for disposable disks. Interrupt writes at each commit boundary and recover the last complete record set. |
| Kernel networking | Bring up a virtual network device and a small UDP stack. Exchange a datagram on an isolated virtual link and handle dropped packets and exhausted receive buffers. |
| Interactive terminal and shell | Give the serial and framebuffer consoles a shared terminal model with line editing, scrollback and process I/O. Compare transcripts after resize and reconnect. |
| Instruction-level diagnostics | Map loaded instruction ranges to RustV expressions and unwind supported frames. Fault twice on different expressions in one function and report distinct locations. |
| Boot and installation tools in RustV | Assemble a boot menu with two versioned kernel images and a recovery entry. Simulate an interrupted update and boot the last confirmed image from a fresh virtual machine. |
| A second freestanding architecture | Separate the boot record from x64-specific setup. Boot a minimal AArch64 image, print the same inventory fields and run the shared frame allocator and mailbox tests. |

## Boards and connected devices

Use the [board guide](docs/boards.md), [register station](examples/arduino/register_bank.rv), [Panel Meter](examples/iot/panel_meter.rv) and [MQTT client](docs/api/mqtt.md) as references. Keep measured hardware results separate from emulator predictions.

| Proposed addition | First acceptance test |
| --- | --- |
| Physical board qualification | Capture UART frames and GPIO timing from each supported AVR profile. Record chip, clock, baud, sample period and measured error. Compare the captured bytes with the emulator trace. |
| Compile-time pin and peripheral planning | Diagnose a timer shared by a clock and an incompatible PWM output. Show both uses and offer an available pin for that board. |
| Buffered interrupt-driven serial and input capture | Receive a burst while sampling an input edge. Preserve frame order and expose dropped-byte and overrun counts to the application. |
| Sleep, wake and watchdog recovery | Put a logger to sleep between readings. Wake it from a timer and a pin, simulate a stalled sensor and report the reset cause on restart. |
| Physical EEPROM recovery | Cycle power on a board during [settings writes](docs/boards.md#keep-settings-across-restarts). Compare recovery with the byte interruption tests, including brown-out detection and worn cells. |
| Reusable sensor and display drivers | Put an I²C environmental sensor and SPI display on the same board. Replay delayed acknowledgements, a missing sensor and reconnection using a simulated bus. |
| Modbus TCP to RTU gateway | Queue two network clients behind one serial link. Match each reply to its transaction, isolate a timed-out station and resume after the required quiet interval. |
| Persistent MQTT sessions and local buffering | Restart a device during a multi-packet acknowledgement. Recover pending identifiers and queued readings from bounded storage and honor the broker's session state. |
| Device discovery and flashing from the SDK | Identify a connected board, preview memory use and verify a test image after upload. Refuse a mismatched profile and preserve a diagnostic on disconnect. |
| Timed CAN bus telemetry | Connect two simulated controllers, decode named signal fields and log dropped frames. Replay the capture through the same dashboard as live input. |
| A non-AVR microcontroller target | Build the same sampling and serial example for a Cortex-M board. Compare wire output and report flash, stack and static memory against that device's limits. |

## Audio and signals

Extend [Listening Room](examples/web/listening_room.rv), [Trace Scope](examples/lantern/trace_scope.rv), [WAV](docs/api/wav.md), [PCM analysis](docs/api/pcm.md) and [digital filters](docs/api/dsp.md).

| Proposed addition | First acceptance test |
| --- | --- |
| Seekable, incremental recording I/O | Read, filter and write a recording larger than memory. Split buffers at every byte of a sample and compare the output with a whole-buffer reference. |
| Multiresolution waveform editing | Zoom from an hour to individual samples, trim a selection and undo. Preserve cue positions and export only the chosen frames. |
| Streaming sample-rate conversion | Convert a two-channel test impulse across uneven input blocks. Check output length, continuity and channel separation over a long run. |
| Time-aligned sensor and audio tracks | Import two captures with different clocks, align shared marks and show uncertainty through a dropped interval. Export the aligned measurements. |
| Device capture and monitoring | Switch input devices during capture, report buffer overruns and close a valid file if the source disappears. Exercise the same state machine with recorded input. |
| Interactive spectral inspection | Select a band in a scrolling spectrogram, inspect its level over time and compare the result against a known measurement fixture. |

## Language and runtime

Use the [language guide](docs/language.md), [native slice rules](docs/native.md), [task model](docs/api/task.md) and [stage drivers](tests/stages/) to keep diagnostics and behavior consistent.

| Proposed addition | First acceptance test |
| --- | --- |
| Borrowed results across public native interfaces | Express which input owns a returned slice, emit that relationship in the interface and reject a result that could outlive its source. |
| Disjoint mutable windows | Split a writable buffer into two independent regions, pass both to a helper and reject overlapping ranges. Exercise zero-length and end-of-buffer splits. |
| Compile-time arithmetic on array lengths | Type-check a fixed image tile whose storage depends on width, height and channels. Report overflow and incompatible dimensions at the call site. |
| Checked binary layouts | Assert record size, alignment, offsets and byte order when compiling a device descriptor. Compare RustV and generated host layouts and identify a mismatched field. |
| Freestanding effect checks | Mark a callback as allocation-free and nonblocking. Reject a transitive allocation or wait with the complete call chain, including indirect calls. |
| Typed waits across more than two event types | Select a key, a network reply or a timer without erasing payload types. Test simultaneous readiness, cancellation and fairness under deterministic replay. |
| Bounded task supervision | Restart a failed child under an explicit budget and propagate the final error with its task history. Verify siblings shut down and resources close once. |
| Source-level debugger | Break in a generic function, inspect a record, step across an asynchronous wait and follow a failing task back to its creator. |
| Editor refactoring across packages | Extract a function and move it to another module. Preview all import and visibility edits, cancel without writes and recheck every affected client. |
| Native code size and stack reports | Attribute linked bytes and worst-case stack use to RustV functions. Mark unresolved bounds explicitly and show the impact of a change on a board or kernel image. |

## Data and storage

Build on [database drivers](docs/databases.md), [SQLite batches](docs/api/sqlite_store.md), [Parquet](docs/api/parquet.md), [streams](docs/api/streams.md), [archives](docs/api/archive.md) and [local storage](docs/api/storage.md).

| Proposed addition | First acceptance test |
| --- | --- |
| Versioned SQLite migration plans | Upgrade a database through two schema versions, fail halfway and reopen it. Check the original data and schema before retrying successfully. |
| Database client certificates | Support mutual TLS for PostgreSQL and MySQL. Verify that a server requiring client authentication rejects an unrelated certificate and accepts an authorized one. Cover certificate rotation on a new session. |
| Additional SQL Server deployments | Add opt-in strict TDS 8.0, federated authentication and multi-result procedures. Check certificate and connection policies independently for each service. |
| Typed query bindings and paged cursors | Check named parameters and nullable row fields against a fixture schema. Cancel a large query between pages and verify that another writer can proceed. |
| Bounded table processing | Filter and join CSV and Parquet inputs larger than memory. Spill intermediate rows to temporary files and compare ordering, nulls and aggregates with a small in-memory model. |
| Exact decimal values and explicit rounding | Import decimal quantities from text, aggregate them, round at a requested scale and export without passing through binary floating point. Include negative ties and overflow. |
| Durable application documents | Save a document, its assets and undo history as one revision. Interrupt each write, recover a complete revision and detect edits made by another window. |
| Streaming archive extraction | Select entries without loading an entire archive. Enforce destination and byte limits and leave the previous destination intact after a truncated member. |
| Incremental directory indexing | Update an index after renames, missed watcher events and a restart. Compare it with a clean scan and avoid following directory cycles. |
| Geospatial datasets and offline tiles | Read a bounded set of GeoJSON features, index their bounds and draw visible tiles. Test a route crossing the date line and a missing tile while offline. |

## SDK and ecosystem

Start from the [portable SDK](docs/portable-sdk.md), [toolchain](docs/toolchain.md), [application bundles](docs/application-bundles.md) and [contract reports](docs/contract-tests.md).

| Proposed addition | First acceptance test |
| --- | --- |
| Searchable offline library catalog and dependency resolver | Resolve two local packages sharing a dependency, record the exact selected archives and rebuild offline. Explain an incompatible version request with both dependency paths. |
| RustV project templates for complete applications | Create a form editor, a resumable web service, a replayable game, a model trainer, a board logger and a kernel from the installed SDK. Give each a runnable check and an asset manifest. |
| Target-aware dependency and size inspection | Explain which import pulled in a large runtime or excluded a target. Show the size difference after removing it and validate the result in a relocated installation. |
| Cross-target project test runner | Run one project's checks on native, browser, firmware emulator and QEMU targets as applicable. Report unsupported cases separately and replay a failure from one recorded command. |
| Reproducible build comparisons | Build a sample in two unrelated directories with different timestamps. Compare manifests and artifact contents, reporting the first source of nondeterminism. |
| Incremental test selection | Map changed library helpers, generated inputs and examples to affected suites. Compare selection with a full run on known regressions and fall back to all tests for unknown inputs. |
| Guided performance investigations | Compare two builds on fixed workloads for frame time, inference latency, peak memory and binary size. Preserve raw measurements and flag noisy runs for repetition. |
| Offline example browser | Find runnable examples by API, target and required assets. Copy a complete project out of the manual, disconnect the network and run its check in a directory containing spaces. |

## Turning a suggestion into a change

Pick one row and put its smallest failing example beside the relevant [test suite](tests/README.md). Implement the shared behavior once, document the supported targets and run the example from an installed kit. When it lands, move the result into the [changelog](CHANGELOG.md) and remove the completed idea here. Keep any unfinished part specific enough to test.
