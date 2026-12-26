# Train a causal transformer

Use `std transformer` for small decoder models. Train with batches of token IDs, run the same weights one token at a time and save them in a [SafeTensors file](safetensors.md). [Flagwatch](../text-models.md#try-a-trained-model) includes a trained model you can run locally.

## Create a model

The model learns a row for each token and each position. Each block has causal multi-head attention followed by a two-layer feed-forward network with a ReLU. Both branches normalize their input and add their output to the residual. A final normalization and an independent projection give one score per vocabulary entry.

```rustv playground
use std transformer as tf;

fn main() -> result<unit> {
    let c = tf.Config(12, 8, 6, 2, 2, 10, 0.1f64);
    let model = tf.create(c, 48)?;
    let shapes = tf.shapes(c)?;
    let copy = tf.from_weights(c, tf.weights(model))?;
    print(f"{map_len(shapes)} matrices");
    print(f"{tf.config(copy).heads} attention heads");
    ok(())
}
```

```text
15 matrices
2 attention heads
```

### `transformer.Config`

Specify vocabulary size (2 to 65,536), maximum context (1 to 4,096), width (2 to 4,096), number of heads, number of blocks (1 to 64), hidden width (1 to 16,384) and dropout probability in `[0, 1)`. Heads must be positive and divide the width. The parameter limit is 16,777,216 elements. Construction stores the fields. Operations that use the configuration validate it.

### `transformer.create`

Initialize from a configuration and seed. Embeddings use a uniform range from −0.2 to 0.2. The remaining matrices use Glorot uniform initialization. The model has no biases or learned scale and shift in normalization.

### `transformer.shapes`

Check the configuration and return the required matrix dimensions by name. The `embedding`, `position` and `projection` matrices have shapes `[vocabulary, width]`, `[context, width]` and `[width, vocabulary]`. Block `i` adds `block.i.q`, `block.i.k`, `block.i.v` and `block.i.o` of shape `[width, width]`, plus `block.i.up` and `block.i.down` mapping to the hidden width and back. Block numbers start at zero.

### `transformer.weights`

Get the parameter map, suitable for [Adam](autodiff.md) or direct inspection.

### `transformer.from_weights`

Make a model from a configuration and parameter map. Every expected name and shape must match and there must be no extra entries.

### `transformer.config`

Read the configuration stored in a model.

## Score selected positions

For next-token training, shift each row one place to get its labels. Here the plan scores just two positions. The first label in each row is the token after position zero. The second is the token after the whole prompt.

```rustv playground
use std transformer as tf;
use std tensor as t;
use std autodiff as ad;

fn main() -> result<unit> {
    let c = tf.Config(6, 4, 2, 1, 1, 3, 0.1f64);
    let m = tf.create(c, 4)?;
    let plan = tf.plan(c, 3, [0, 2])?;
    let ids = t.indices([2, 3], [0, 1, 2, 2, 3, 4])?;
    let labels = t.indices([2, 2], [1, 3, 3, 5])?;
    let logits = tf.predict(plan, m, ids)?;
    let shape = t.shape(logits);
    print(f"{shape[0]} prompts, {shape[1]} positions, {shape[2]} scores");
    let trace = tf.objective(plan, m, ids, labels, none())?;
    let loss = t.data(ad.output(trace))[0];
    if loss < 0f64 { return err("negative loss"); }
    let state = ad.adam(tf.weights(m))?;
    let (next, _) = tf.train(plan, state, ids, labels, 7, 0.001f64, 1f64)?;
    print(f"{ad.updates(next)} update");
    ok(())
}
```

```text
2 prompts, 2 positions, 6 scores
1 update
```

### `transformer.plan`

Build a reusable graph for a configuration, a positive step count within the context and a nonempty list of strictly increasing zero-based positions inside that sequence. Only those positions project to the vocabulary. A classifier can select the last position alone. Plans leave the batch size open. Individual [tensor limits](tensor.md) still apply to intermediate results, including attention scores.

### `transformer.predict`

Supply a plan, matching model and `[batch, steps]` tensor of integer IDs in the vocabulary. Return logits of shape `[batch, selected positions, vocabulary]` without dropout. Later tokens cannot influence earlier scores.

### `transformer.objective`

Also supply a `[batch, selected positions]` tensor of label IDs and an optional seed. Return a differentiable trace of mean sparse cross entropy. `none()` disables dropout. `some(seed)` enables seeded dropout on both residual branches during training.

### `transformer.train`

Use an Adam state initialized with all the weights. Supply the plan, state, IDs, labels, dropout seed, positive learning rate and nonnegative gradient norm limit. Zero disables clipping. Return the updated state and the loss from before the update. Use `transformer.from_weights(c, autodiff.parameters(state))` to evaluate the new parameters.

## Fine-tune a decoder

Keep a trained model and change its answers with a [low-rank
adapter](autodiff.md#adapt-a-frozen-projection). This example updates
the output projection, writes a small file and applies it to the same
base. In an application, use a stable identifier for the exact base
checkpoint. [Tune Flags](../../examples/ai/tune_flags.rv) uses the
SHA-256 digest of its original file.

```rustv playground
use std transformer as tf;
use std tensor as t;

fn main() -> result<unit> {
    let c = tf.Config(7,4,4,2,1,8,0f64);
    let base = tf.create(c,19)?;
    let p = tf.plan(c,3,[2])?;
    let start = tf.adapt(p,base,"demo-19",["projection"],2,4f64,31)?;
    let ids = t.indices([1,3],[3,0,5])?;
    let labels = t.indices([1,1],[1])?;
    let (next,_) = tf.train_adapter(start,ids,labels,4,0.01f64,1f64)?;
    let delta = tf.encode_adapter(next,"F32")?;
    let loaded = tf.load_adapter(p,base,"demo-19",delta)?;
    let scores = tf.predict_adapter(loaded,ids)?;
    let count = map_len(tf.adapter_weights(loaded));
    print(f"{tf.adapter_steps(next)} step, {count} factors, {t.size(scores)} scores");
    let saved = tf.checkpoint_adapter(next)?;
    if tf.load_adapter(p,base,"demo-19",saved)? != next { return err("resume"); }
    let merged = tf.merge_adapter(loaded)?;
    if tf.config(merged) != c { return err("configuration"); }
    ok(())
}
```

```text
1 step, 2 factors, 7 scores
```

### `transformer.adapt`

Supply a plan, matching model, base identifier, target names, rank,
`alpha` and seed. Use `projection` or the matrices `q`, `k`, `v`, `o`,
`up` and `down` within a zero-based block, such as `block.0.v`. The
embedding and position tables are fixed. Targets must be distinct. Order
does not affect initialization. The identifier must contain a non-space
character and occupy at most 255 UTF-8 bytes.

Use a positive rank that fits both dimensions of every target. The
coefficient `alpha / rank` must be positive and finite. Factors are limited
to 5,592,405 elements combined so both moments and the optimizer step fit
the checkpoint element budget. The original model stays unchanged.

### `transformer.adapter_weights`

Read a map containing only the current factors. Each target contributes
two entries such as `projection.lora_a` and `projection.lora_b`.

### `transformer.adapter_steps`

Read the number of completed Adam updates. Save the data order and any
random seeds separately to reproduce a training run.

### `transformer.predict_adapter`

Pass an adapter and token IDs shaped `[batch,steps]`. Returns scores for
the plan’s selected positions with dropout off. The initial scores agree
with the unmodified model.

### `transformer.train_adapter`

Pass the adapter, token IDs, labels shaped `[batch,selected positions]`,
dropout seed, learning rate and gradient norm limit. Returns the updated
adapter and the mean loss from before the step. Only the factors are
optimizer parameters.

### `transformer.merge_adapter`

Return a full model with each update folded into the corresponding
projection. This works with ordinary generation, caching and quantization.
Floating-point reassociation can cause small differences from separate
evaluation.

### `transformer.encode_adapter`

Write a weights-only SafeTensors delta in `F64`, `F32`, `F16` or `BF16`.
It stores the configuration, identifier, targets, rank and alpha together
with the factor tensors. Reloading starts a fresh optimizer at step zero.

### `transformer.checkpoint_adapter`

Save the factors, both Adam moments and the step in `F64` for an exact
restart. Keep the original model file alongside either kind of adapter.

### `transformer.load_adapter`

Pass a plan, base model, expected identifier and file bytes. Loading checks
the configuration, identifier, target names, dimensions and tensor types
before converting the factors. The file records the identifier supplied by
the creator. The loader cannot infer the origin of the base weights. Compute
the identifier from the base you actually loaded. The versioned formats
`rustv-lora-v1` and `rustv-lora-adam-v1` use RustV projection names and
matrix orientation.

## Continue a prompt

The cache keeps the keys and values at every layer. Extending the prefix evaluates just the new query. The original cache remains available if you need another continuation.

```rustv playground
use std transformer as tf;
use std tensor as t;

fn main() -> result<unit> {
    let model = tf.create(tf.Config(6, 8, 4, 2, 1, 8, 0f64), 4)?;
    let prefix = tf.cache(model, [0, 1])?;
    let branch = tf.push_token(prefix, 2)?;
    let scores = option_ok_or(tf.logits(branch), "missing scores")?;
    let (state, ids) = tf.generate(branch, 3, 4, 0.9f64, 0.7f64, 41, none())?;
    print(f"{tf.length(prefix)} in prefix, {list_len(t.data(scores))} scores");
    print(f"{list_len(ids)} new tokens, {tf.length(state)} in cache");
    ok(())
}
```

```text
2 in prefix, 6 scores
3 new tokens, 6 in cache
```

### `transformer.cache`

Read a prompt of zero or more token IDs into a fresh cache for the model. Keys and values together may occupy at most 16,777,216 elements. A cache belongs to its original weights. Rebuild it after training or loading new weights.

### `transformer.push_token`

Append one valid token, returning an updated cache. Returns an error if the context or cache limit would be exceeded.

### `transformer.length`

Count tokens already processed, including the prompt.

### `transformer.logits`

Return the latest rank-one vector of scores for the next token, or `none()` for an empty cache.

### `transformer.generate`

Supply a cache, maximum number of new tokens, [sampling parameters](tensor.md#rank-and-sample-classes) `k`, `p` and temperature, a seed and an optional stop token. A positive count requires a prompt. Reserve room for the full count in the context. The returned cache and new token list both include the stop token if reached. Reusing the seed continues draws at the current absolute position.

## Save and load weights

Save the tokenizer or word list separately. Loading a file reconstructs the architecture and weights. To resume training with the same moments and step count, keep an [optimizer checkpoint](autodiff.md) as well.

```rustv playground
use std transformer as tf;
use std safetensors as st;

fn main() -> result<unit> {
    let model = tf.create(tf.Config(9, 12, 6, 2, 1, 8, 0f64), 5)?;
    let bytes_on_disk = tf.encode(model, "F32")?;
    let info = tf.inspect(st.parse(bytes_on_disk)?)?;
    let copy = tf.decode(bytes_on_disk)?;
    if info != tf.config(copy) { return err("configuration changed"); }
    print(f"Context length {tf.config(copy).context}");
    ok(())
}
```

```text
Context length 12
```

### `transformer.encode`

Write a SafeTensors file with `rustv-decoder-v1` metadata and floating weights in `F64`, `F32`, `F16` or `BF16`. Use `F64` for a lossless round trip. Smaller formats round values and can overflow.

### `transformer.inspect`

Check a parsed [SafeTensors directory](safetensors.md) against the model format and return the configuration without converting any weights. To spread the work across frames, load entries with `safetensors.read` and assemble the model with `transformer.from_weights`. Only reading the payload checks the actual values for finiteness.

### `transformer.decode`

Read the configuration from metadata, check the complete directory against the expected names, floating data types and dimensions, then load the weights. Reject nonfinite values and unknown model formats.

## Run a compressed decoder

Store grouped four-bit or eight-bit weights for inference. The decoder reads just the token and position rows it needs. It multiplies directly against [packed weights](tensor.md#store-weights-in-four-or-eight-bits), keeping the activations, attention and key/value cache in double precision.

```rustv playground
use std transformer as tf;
use std safetensors as st;

fn main() -> result<unit> {
    let config = tf.Config(3, 2, 2, 1, 1, 2, 0f64);
    let small = tf.quantize(tf.create(config, 12)?, 4, 8)?;
    let bytes_out = tf.encode_quantized(small)?;
    let (_, bits, group) = tf.inspect_quantized(st.parse(bytes_out)?)?;
    let loaded = tf.decode_quantized(bytes_out)?;
    let cache = tf.quantized_cache(loaded, [2, 1])?;
    let reference = tf.cache(tf.dequantize(loaded)?, [2, 1])?;
    let weights = tf.quantized_weights(loaded);
    print(f"{bits} bits per weight in groups of {group}");
    print(f"{map_len(weights)} matrices for {tf.quantized_config(loaded).layers} layer");
    print(f"matching logits {tf.logits(cache) == tf.logits(reference)}");
    ok(())
}
```

```text
4 bits per weight in groups of 8
9 matrices for 1 layer
matching logits true
```

### `transformer.quantize`

Convert a dense model to a `transformer.QuantizedModel`. Supply bits per weight and columns per group as for `tensor.quantize`. Smaller groups can preserve more detail but add scale values. [Compare checkpoints](../text-models.md#compare-weight-formats) against your own validation data. Preserve the original model and optimizer state for training.

### `transformer.quantized_config`

Read the decoder configuration, including its vocabulary and context limit.

### `transformer.quantized_weights`

Return a map of `tensor.Quantized` matrices. Token and position embeddings keep their row order. Each remaining matrix is transposed relative to `transformer.shapes`, with one output channel per row.

### `transformer.quantized_cache`

Begin a cache using the compressed parameters and a list of prompt IDs. Use `transformer.push_token`, `transformer.logits` and `transformer.generate` as for a dense model. Appending retains the same packed weights. An empty prompt has no scores until the first token arrives.

### `transformer.dequantize`

Expand a compressed model into dense tensors with the original axes. This gives the same inference weights as the packed path. Rounding during compression is irreversible.

### `transformer.encode_quantized`

Write a SafeTensors archive with `format` set to `rustv-decoder-quantized-v1`. It uses the dense configuration metadata plus decimal `bits` and `group` strings. Each matrix has two entries. For a matrix with `r` rows and `c` columns in quantized order, `NAME.codes` is U8 with shape `[r, ceil(c * bits / 8)]`. `NAME.scales` is F32 with shape `[r, ceil(c / group)]`. Padding, signed codes and scale order follow [the tensor format](tensor.md#store-weights-in-four-or-eight-bits).

### `transformer.inspect_quantized`

Check the configuration, settings, names, types and shapes of the entire parsed archive. Return `(config, bits, group)`. The payload remains unread.

### `transformer.decode_quantized`

Read an archive, validate the directory, then check all scales, codes and row padding. The returned model contains packed weights only. For floating-point archives use `transformer.decode`.
