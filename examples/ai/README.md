# Models and inference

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
