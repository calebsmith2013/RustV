# Train a dense network

Use `std neural` with [tensors](tensor.md) for small CPU models. Each input row is one sample. Use a linear final layer for measurements, or turn its scores into class probabilities. All operations return new values, including optimizer steps. Keep the trainer if you intend to continue training.

The [shape classifier](../../examples/shape_classifier.rv) generates noisy vertical bars, horizontal bars and crosses, trains on 81 marks, then tests 54 new noise samples at the same positions. Run `rustv run examples/shape_classifier.rv -- shapes.rvn` to save and reload the model. The optional output replaces the file you name.

## Inspect a prediction

Supply a feature-by-class weight matrix, followed by one bias per class. The example assigns a higher score to the class with the larger feature. Class numbers start at zero.

```rustv playground
use std neural as n;
use std tensor as t;

fn main() -> result<unit> {
    let net = n.from_parameters([2,2], n.Activation::Linear,
        [1f64,0f64,0f64,1f64, 0f64,0f64])?;
    let input = t.from_rows([[3f64,1f64], [0f64,2f64]])?;
    let logits = n.forward(net,input)?;
    let labels = n.classify(net,input)?;
    let scores = n.probabilities(net,input)?;
    let count = n.parameter_count(n.widths(net))?;
    if list_len(n.parameters(net)) != count || n.activation(net) != n.Activation::Linear {
        return err("model");
    }
    print(f"{count} parameters, labels {labels[0]} {labels[1]}");
    print(f"first score {t.data(logits)[0]:.0}, probability {t.data(scores)[0]:.2}");
    ok(())
}
```

```text
6 parameters, labels 0 1
first score 3, probability 0.88
```

### `neural.from_parameters`

Import finite parameters in layer order. For each adjacent pair of widths `a,b` supply `a * b` weights in row-major order followed by `b` biases. The count must match exactly.

### `neural.parameter_count`

Calculate the required number of scalars. Networks have one to 64 dense layers, positive widths and up to 1,048,576 parameters.

### `neural.widths`

Return the input width followed by the width of each layer.

### `neural.activation`

Return the activation shared by the hidden layers. The output layer is always linear.

### `neural.parameters`

Return a flat snapshot in the order accepted by `from_parameters`.

### `neural.forward`

Calculate raw outputs for a rank-two input with the expected number of features. The result has one row per sample and one column per output. For regression use these values directly.

### `neural.classify`

Return the column number with the highest score for each sample. Ties favor the first column.

### `neural.probabilities`

Normalize each row of scores with softmax. For binary classification, train two output columns.

## Train one batch

Start with a repeatable model. The target rows specify the probability of each class. A gradient includes derivatives with respect to the input features as well as all trainable parameters.

```rustv playground
use std neural as n;
use std tensor as t;

fn main() -> result<unit> {
    let net = n.initialize([2,3,2], n.Activation::Tanh, 42)?;
    let x = t.from_rows([[1f64,0f64], [0f64,1f64]])?;
    let y = n.one_hot([0,1], 2)?;
    let method = n.Loss::CrossEntropy;
    let gradient = n.gradients(net,x,y,method)?;
    let fit = n.step(n.adam(net), x, y, method, 0.01f64, 1f64)?;
    let improved = n.loss(n.model(fit),x,y,method)? < gradient.loss;
    print(f"{list_len(gradient.parameters)} derivatives");
    print(f"{n.updates(fit)} update, lower loss {improved}");
    ok(())
}
```

```text
17 derivatives
1 update, lower loss true
```

### `neural.initialize`

Initialize weights from a seed and set biases to zero. Hidden ReLU layers use He uniform initialization. All other layers use Glorot uniform initialization.

### `neural.one_hot`

Turn a nonempty list of class indices into rows of zeros and ones. Each index must be less than the class count.

### `neural.loss`

Calculate mean squared error across all elements or mean cross entropy across rows. Cross entropy requires at least two columns. Each row must contain probabilities in the closed interval from zero to one with a sum within `1e-8` of one.

### `neural.gradients`

Backpropagate the loss through the entire model. The [gradient](../api-types.md#neuralgradient) includes the loss, derivatives in parameter order and a tensor shaped like the inputs. ReLU has derivative zero at zero. Training retains activations for at most 16,777,216 values, counting the input. Use smaller batches for wider networks.

### `neural.adam`

Create a [trainer](../api-types.md#neuraltrainer) with zero first and second moments. Keep its returned successor after each update.

### `neural.step`

Apply one bias-corrected Adam update using a positive finite learning rate. `clip` limits the global gradient norm, with zero disabling clipping. The decay factors are 0.9 and 0.999. The denominator adds `1e-8` after the square root. Nonfinite updates return an error.

### `neural.model`

Take a snapshot of the trainer’s current network. Later updates preserve the snapshot.

### `neural.updates`

Read the number of completed mini-batches. Adam uses it to correct its moment estimates.

## Rank groups of alternatives

Use a single output for each candidate. Pack complete groups in consecutive
rows, with one positive length per group and one zero-based winning row
**within** each group. Here two searches returned two and three results.
The preferred results are the second and first respectively. Their flat row
indices would be 1 and 2. Keep each group intact when shuffling or batching.

```rustv playground
use std neural as n;
use std tensor as t;

fn main() -> result<unit> {
    let net = n.from_parameters([1,1], n.Activation::Linear, [0f64,0f64])?;
    let x = t.create([5,1], [1f64,3f64, 4f64,2f64,0f64])?;
    let lengths = [2,3];
    let winners = [1,0];
    let p = t.data(n.grouped_probabilities(net,x,lengths)?);
    let g = n.grouped_gradients(net,x,lengths,winners)?;
    let fit = n.grouped_step(n.adam(net),x,lengths,winners,0.1f64,1f64)?;
    let loss = n.grouped_loss(n.model(fit),x,lengths,winners)?;
    print(f"initial probabilities {p[1]:.2} and {p[2]:.2}");
    print(f"lower loss {loss < g.loss}");
    ok(())
}
```

```text
initial probabilities 0.50 and 0.33
lower loss true
```

### `neural.grouped_probabilities`

Normalize the single output column separately for each group. The result
has shape `[rows,1]` in the original row order. Lengths must be positive
and sum to the number of input rows. Add an explicit alternative to a group
if “none of these” can win.

### `neural.grouped_loss`

Calculate mean negative log probability of the selected rows using
log-sum-exp. Every group has the same weight regardless of length. A group
of one contributes zero loss and counts toward the mean.

### `neural.grouped_gradients`

Return the grouped loss and derivatives in the same order and shapes as
`neural.gradients`. Each row's score derivative is its probability minus
its target indicator, divided by the number of groups.

### `neural.grouped_step`

Apply one Adam update with the same rate, global clipping and checkpoint
format as `neural.step`. Supply complete groups. `neural.epoch` shuffles
individual rows and is unsuitable for grouped targets.

## Resume a shuffled epoch

Save an optimizer checkpoint between epochs. Supply the same data, next shuffle seed, batch size, objective and learning options to reproduce the next epoch. Deploy a smaller network-only file when training is complete.

```rustv playground
use std neural as n;
use std tensor as t;

fn main() -> result<unit> {
    let input = t.create([3,1], [1f64,2f64,3f64])?;
    let target = t.create([3,1], [2f64,4f64,6f64])?;
    let initial = n.adam(n.initialize([1,1], n.Activation::Linear, 9)?);
    let first = n.epoch(initial,input,target,n.Loss::Squared,2,0.02f64,0f64,17)?;
    let saved = n.checkpoint(first);
    let next = n.epoch(n.resume(saved)?,input,target,n.Loss::Squared,2,0.02f64,0f64,18)?;
    let predictor = n.decode(n.encode(n.model(next)))?;
    if predictor != n.model(next) { return err("round trip"); }
    print(f"{n.updates(next)} mini-batches");
    ok(())
}
```

```text
4 mini-batches
```

### `neural.epoch`

Shuffle the row indices from the supplied seed, keep inputs and targets paired and apply `step` to each mini-batch. Require a positive batch size. Include the final short batch. For a different order each epoch, vary the seed.

### `neural.encode`

Write an inference model to bytes. The `RVN1` header contains four magic bytes, one activation byte (ReLU 0, tanh 1, sigmoid 2, linear 3), one width count and two reserved zero bytes. Unsigned 64-bit widths and the bit patterns of the `f64` parameters follow, all little-endian.

### `neural.decode`

Read an inference model. Check the header, widths, exact payload length and finite weights before returning it. The format has no integrity check. Preserve the feature order, preprocessing and label names separately.

### `neural.checkpoint`

Write an `RVA1` trainer. After the same layout as `RVN1` it contains the unsigned 64-bit step count and first and second moment vectors in parameter order.

### `neural.resume`

Restore the network and Adam state from a checkpoint. Reject invalid lengths, nonfinite moments, negative second moments and nonzero moments at step zero.

## Scale features and assess predictions

Estimate the mean and population standard deviation of each column from training samples alone. Reuse that scaler for validation and inference. A confusion matrix counts predictions in columns and actual classes in rows.

```rustv playground
use std neural as n;
use std tensor as t;

fn main() -> result<unit> {
    let train = t.from_rows([[1f64,7f64], [3f64,7f64]])?;
    let scaler = n.fit_scaler(train)?;
    let sample = t.from_rows([[2f64,7f64]])?;
    let features = n.standardize(scaler,sample)?;
    let original = n.unscale(scaler,features)?;
    let actual = [0,0,1,1];
    let predicted = [0,1,1,1];
    let counts = n.confusion(actual,predicted,2)?;
    print(f"feature {t.data(features)[0]:.0}, original {t.data(original)[0]:.0}");
    print(f"accuracy {n.accuracy(actual,predicted)?:.2}, missed zeros {t.data(counts)[1]:.0}");
    ok(())
}
```

```text
feature 0, original 2
accuracy 0.75, missed zeros 1
```

### `neural.fit_scaler`

Fit one mean and scale per feature in a rank-two tensor. A constant feature uses a scale of one.

### `neural.standardize`

Subtract the training mean and divide by its scale. The input must have the same feature count as the training data.

### `neural.unscale`

Reverse the transform for a batch with matching width. Floating-point roundoff can affect the result.

### `neural.accuracy`

Return the fraction of matching labels from two nonempty lists of equal length.

### `neural.confusion`

Count each pair of actual and predicted class numbers. Supply between one and 4,096 classes. Both lists must be nonempty, equally long and contain valid class indices.
