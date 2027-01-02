# Models and inference

Use the [Linux compute kit](../../docs/toolchain.md#build-a-linux-compute-sdk)
to run the [two-layer example](compute.rv) on CPU, Vulkan or OpenCL.
The [chain benchmark](compute_chain_bench.rv) compares two separate calls
with one device-resident sequence on a dense network and a channel of Loupe.

The [signal example](compute_resident.rv) shares a smoothed signal across
two calls. It downloads a second smoothing pass and the peaks of the
first pass. The [blur benchmark](compute_resident_bench.rv) compares
separate host calls, resident tensors and a single chain for eight passes
on three image sizes. See [keeping a tensor across calls](../../docs/toolchain.md#keep-a-tensor-across-calls)
for the commands and when to check arithmetic errors.

[Record a signal graph](compute_graph.rv) once and replay it on two
inputs. One branch smooths the signal twice. The other adds the peaks
back to the first pass. The example prepares the next input while a RustV
task runs the first replay. The [graph benchmark](compute_graph_bench.rv)
compares eight separate calls, three chains and one replay with both
outputs kept resident. See [recording and replaying a graph](../../docs/toolchain.md#record-and-replay-a-compute-graph).

Try the [template classifier](compute_marks.rv) with [Ink's four shapes](ink.rv).
It scores the 64 clean templates and every possible single-pixel change.
The second batch reuses both matrices and the bias. The device returns
four scores per sample and one status word per batch. The templates come
from `ink.mark` and require no trained model file.

```sh
build/compute-sdk/rustv build --sdk-only -O examples/ai/compute_marks.rv examples/ai/ink.rv -o build/compute-marks
build/compute-marks cpu
SDL_VIDEO_DRIVER=offscreen build/compute-marks vulkan
```

[Run the trained Loupe model](compute_loupe.rv) with the same kit.
It packs each 5×5 input patch into a row alongside four border flags.
When a complete patch fits, Loupe reuses the same column indices across
rows and planes. It samples thinner images directly.
The first product computes the twelve channels at nine positions.
The second combines neighboring features and adds the center residual.
The third predicts four subpixels. A final correction in double precision
makes each 2×2 average recover the original pixel. The example checks
thin images and [128 masks](loupe_samples.rv) against the
[original network](loupe.rv), using its existing weights and error limits.
Packing patches expands the input. Compare total time on your own device.

```sh
build/compute-sdk/rustv build --sdk-only -O examples/ai/compute_loupe.rv examples/ai/loupe.rv examples/ai/loupe_samples.rv -o build/compute-loupe
build/compute-loupe cpu
SDL_VIDEO_DRIVER=offscreen build/compute-loupe vulkan
```

Run `rustv run examples/ai/guide_search.rv` to [rank places](guide_search.rv)
using word counts and cosine similarity. [Save the guide and reopen it](../../docs/text-models.md#search-a-local-guide)
in a new process, or supply your own vectors to the same index.

Run `rustv run examples/ai/dispatch.rv` to train a [parcel sorter](dispatch.rv)
on two short routes. Both requests [share the first three words](../../docs/api/transformer.md#share-a-prompt-between-requests).
The example checks every score against a separate decoder and reuses a
released page for the next parcel.

Run `rustv run examples/ai/align_chart.rv` to train a spatial transformer
on four calibration points. [The program](align_chart.rv) uses independent
channel filters and learns all six affine coefficients in four steps.
[Learn an image transform](../../docs/api/autodiff.md#learn-an-image-transform)
walks through the coordinate gradients.

[learn_flags.rv](learn_flags.rv) trains the flag example.
[tune_flags.rv](tune_flags.rv) freezes that model and teaches it a new
answer rule with a low-rank projection. It restores a training checkpoint,
exports a small delta and compares separate and merged predictions.
[flags.rv](flags.rv) and [flag_samples.rv](flag_samples.rv) contain
model and data handling. [ask_flags.rv](ask_flags.rv) and
[flag_lab.rv](flag_lab.rv) show ways to query a model.
[flags_test.rv](flags_test.rv) checks the example.

Read the [tensor](../../docs/api/tensor.md),
[neural network](../../docs/api/neural.md) and
[SafeTensors](../../docs/api/safetensors.md) guides before changing
the shapes or checkpoint format.
