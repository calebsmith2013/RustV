# Models and inference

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
