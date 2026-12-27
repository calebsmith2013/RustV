# Differentiate a tensor computation

Use `std autodiff` for a computation that combines several [tensor operations](tensor.md). Give each operation a name and refer to it later by that name. A graph contains no weights or input data. One graph can serve different batches, and a recorded forward pass can supply several derivatives. For a complete application see [Ink Lab](../learning.md).

## Differentiate a shared input

The graph below squares each entry of a vector. Adding a detached copy doubles the forward result. Only the original square contributes to the derivative. Both occurrences of `x` in the product receive a contribution.

```rustv playground
use std autodiff as ad;
use std tensor as t;

fn main() -> result<unit> {
    let mut g = ad.graph(["x"])?;
    g = ad.multiply(g, "square", "x", "x")?;
    g = ad.detach(g, "fixed", "square")?;
    g = ad.add(g, "twice", "square", "fixed")?;
    g = ad.sum(g, "total", "twice", 0)?;
    let input = map["x" => t.create([2], [2f64, -3f64])?];
    let pass = ad.run(g, input, "total")?;
    let y = t.data(ad.output(pass))[0];
    let square = ad.value(pass, "square")?;
    let grad = t.data(ad.gradient(ad.gradients(pass)?, "x")?);
    print(f"sum {y:.1} from {t.size(square)} squares");
    print(f"gradient {grad[0]:.1} {grad[1]:.1}");

    let vector = ad.run(g, input, "square")?;
    let weighted = ad.backward(vector, t.create([2], [0.5f64, 0f64])?)?;
    let dx = t.data(ad.gradient(weighted, "x")?);
    print(f"weighted {dx[0]:.1} {dx[1]:.1}");
    ok(())
}
```

```text
sum 26.0 from 2 squares
gradient 4.0 -6.0
weighted 2.0 0.0
```

### `autodiff.graph`

Start with at least one input. Names are unique, nonempty and at most 255 UTF-8 bytes. Each operation returns the extended graph. Its inputs must already exist, which prevents cycles. The graph can contain 4,096 names including inputs.

### `autodiff.multiply`

Multiply element by element, broadcasting trailing dimensions as needed. Reusing a source on several edges adds the derivatives from each edge.

### `autodiff.detach`

Pass the value through and stop differentiation on this edge. A recorded value reached only through detached edges has zero derivative. Other paths to the same input still contribute.

### `autodiff.add`

Add tensors with broadcasting. For example, adding a vector of offsets to the last axis of a batch sums its gradient over all the other axes.

### `autodiff.sum`

Sum along one zero-based axis, removing that axis. Its derivative repeats the upstream value along the removed dimension.

### `autodiff.run`

Evaluate only the dependencies of the requested target. Supply tensors by input name. Unused declared inputs can be omitted. Unknown keys, missing dependencies, incompatible shapes and nonfinite values fail the pass. A trace can hold up to 33,554,432 logical tensor elements. Dropout passes inputs through in this mode.

### `autodiff.output`

Read the requested result from a trace.

### `autodiff.value`

Look up a recorded input or intermediate by name. A branch skipped during evaluation has no recorded value.

### `autodiff.gradients`

Start backpropagation from a scalar with upstream weight one. A scalar has an empty shape. For a result with axes, supply a seed to `backward`.

### `autodiff.backward`

Compute a vector-Jacobian product. Supply a tensor of the exact output shape. The result describes the derivative of the sum of output elements multiplied by their corresponding seed elements. Use a single nonzero weight to inspect one output.

### `autodiff.gradient`

Read the accumulated derivative for a recorded name. The shape matches its forward value. A missing name returns an error.

## Transform features

Combine differentiable arithmetic and activation functions. Each node checks for nonfinite results. A domain error in a derivative can fail the backward pass even if the forward pass succeeded.

```rustv playground
use std autodiff as ad;
use std tensor as t;

fn main() -> result<unit> {
    let mut g = ad.graph(["x", "scale"])?;
    g = ad.square_root(g, "root", "x")?;
    g = ad.log(g, "logarithm", "root")?;
    g = ad.exp(g, "restored", "logarithm")?;
    g = ad.divide(g, "scaled", "restored", "scale")?;
    g = ad.subtract(g, "shift", "scaled", "scale")?;
    g = ad.relu(g, "positive", "shift")?;
    g = ad.sigmoid(g, "gate", "positive")?;
    g = ad.tanh(g, "bounded", "gate")?;
    let pass = ad.run(g, map["x" => t.create([2], [1f64, 4f64])?,
        "scale" => t.filled(list<int>(), 1f64)?], "bounded")?;
    let data = t.data(ad.output(pass));
    print(f"{data[0]:.3} {data[1]:.3}");
    ok(())
}
```

```text
0.462 0.624
```

### `autodiff.square_root`

Take the square root element by element. At zero the derivative is singular. A nonzero upstream weight there fails the backward pass. An upstream weight of zero skips that element. Add a small positive constant before taking a root when a finite derivative at zero is required.

### `autodiff.log`

Take the natural logarithm. Inputs must be positive.

### `autodiff.exp`

Raise the natural base to each input. An overflow returns an error.

### `autodiff.divide`

Divide the left input by the right with broadcasting. A zero divisor fails the pass.

### `autodiff.subtract`

Subtract the right input from the left with broadcasting.

### `autodiff.relu`

Return the positive part. The derivative at zero is defined as zero.

### `autodiff.sigmoid`

Apply the logistic function using separate branches for negative and nonnegative inputs.

### `autodiff.tanh`

Apply the hyperbolic tangent. The derivative is one minus the squared output.

## Train sparse connections

Select two channels from a shared input, reverse their order, then send them through two edges. A fixed matrix gives a reference prediction. The trainable branch uses the same coordinates and takes its coefficients from a named input.

```rustv playground
use std autodiff as ad;
use std tensor as t;

fn main() -> result<unit> {
    let edges = t.sparse(1,2,[t.Entry(0,0,1f64),t.Entry(0,1,2f64)])?;
    let mut graph = ad.graph(["x","w"])?;
    graph = ad.view_broadcast(graph,"pair","x",[2,4],64)?;
    graph = ad.view_slice(graph,"crop","pair",1,0,4,2,64)?;
    graph = ad.view_reverse(graph,"channels","crop",1,32)?;
    graph = ad.sparse_matmul(graph,"fixed",edges,"channels",32)?;
    graph = ad.sparse_linear(graph,"out",edges,"w","channels",48)?;
    let x = t.create([4],[1f64,2f64,3f64,4f64])?;
    let fixed = ad.run(graph,map["x" => x],"fixed")?;
    let weights = t.sparse_weights(edges)?;
    let pass = ad.run(graph,map["x" => x,"w" => weights],"out")?;
    let slopes = ad.backward(pass,t.filled([1,2],1f64)?)?;
    let dx = t.data(ad.gradient(slopes,"x")?);
    let dw = t.data(ad.gradient(slopes,"w")?);
    if ad.output(fixed) != ad.output(pass) || t.data(ad.output(pass)) != [9f64,3f64] ||
       dx != [3f64,0f64,3f64,0f64] || dw != [4f64,4f64] { return err("gradient mismatch"); }
    print(f"channel slope {dx[0]:.0}, edge slope {dw[0]:.0}");
    ok(())
}
```

```text
channel slope 3, edge slope 4
```

The trace saves a dense result for each visited node. Each byte budget limits that node's forward output and, separately, its backward result. A crop can have a small result and still need space for a full input gradient. For composed views without intermediate copies, use [tensor views](tensor.md#crop-a-batch-without-copying-pixels) directly.

### `autodiff.view_broadcast`

Expand missing or singleton axes to a compatible shape. Slopes of all repeated positions add into their original input. The graph checks the requested rank, shape product and output budget when registering the node. The input shape is checked during evaluation.

### `autodiff.view_slice`

Take indices from `start` up to but excluding `end`, advancing by a positive `step` along `axis`. Select at least one value. Skipped input positions receive zero slope from this edge.

### `autodiff.view_reverse`

Reverse a single axis. The backward pass reverses the same axis in the upstream derivative.

### `autodiff.sparse_matmul`

Capture a constant sparse matrix and multiply a named feature table by it. Only features receive derivatives. The reverse pass multiplies by the transposed matrix without building a dense adjacency matrix or computing weight slopes.

### `autodiff.sparse_linear`

Supply a sparse coordinate pattern, the name of a [coefficient vector](tensor.md#keep-trainable-sparse-weights) and the name of a feature table. A step can move a coefficient through zero without losing its gradient or its optimizer slot. The backward budget covers both the weight vector and feature table together. Keep the layout and coefficient order with your model when [resuming Adam](#fit-one-weight-and-resume).

## Select and normalize channels

Rearrange a batch, select the same channel twice and normalize the feature axis. The gradient for a repeated index receives the sum of the corresponding output gradients.

```rustv playground
use std autodiff as ad;
use std tensor as t;

fn main() -> result<unit> {
    let mut g = ad.graph(["x"])?;
    g = ad.reshape(g, "rows", "x", [0, 2])?;
    g = ad.permute(g, "cols", "rows", [1, 0])?;
    g = ad.gather(g, "picked", "cols", 0, [0, 1, 0])?;
    g = ad.concat(g, "joined", ["picked", "cols"], 0)?;
    g = ad.layer_norm(g, "norm", "joined", 0.001f64)?;
    g = ad.mean(g, "average", "norm", 0)?;
    let x = t.create([4], [1f64, 2f64, 3f64, 4f64])?;
    let pass = ad.run(g, map["x" => x], "average")?;
    let data = t.data(ad.output(pass));
    print(f"{data[0]:.2} {data[1]:.2}");
    ok(())
}
```

```text
-1.00 1.00
```

### `autodiff.reshape`

Keep the element count. One zero can stand for an inferred dimension, which is useful for variable batch sizes. A nonintegral inferred size fails.

### `autodiff.permute`

Supply every axis exactly once. The reverse pass applies the inverse order.

### `autodiff.gather`

Select indices along one axis, preserving order and repetitions. The index list belongs to the graph.

### `autodiff.concat`

Join one through 256 sources along one axis. All other dimensions must match. Backpropagation splits the gradient at the original boundaries.

### `autodiff.layer_norm`

Normalize each row of the final axis using the population variance and a positive finite epsilon. To learn a gain and bias, follow with `multiply` and `add`.

### `autodiff.mean`

Average over an axis, removing it. The reverse pass divides the gradient by the original axis length.

## Classify a tiny image

Find the strongest response in a two-by-two image. Map that one number to two scores and measure the loss for a label of class zero. An inference pass can skip the entire loss branch.

```rustv playground
use std autodiff as ad;
use std tensor as t;

fn main() -> result<unit> {
    let mut g = ad.graph(["image", "kernel", "weights", "label"])?;
    g = ad.conv2d(g, "response", "image", "kernel", 1, 0)?;
    g = ad.max_pool2d(g, "peak", "response", 2, 2)?;
    g = ad.reshape(g, "feature", "peak", [0, 1])?;
    g = ad.matmul(g, "scores", "feature", "weights")?;
    g = ad.softmax(g, "probability", "scores", 1)?;
    g = ad.log_softmax(g, "logp", "scores", 1)?;
    g = ad.cross_entropy(g, "loss", "scores", "label")?;
    let mut inputs = map[
        "image" => t.create([1, 2, 2, 1], [0f64, 1f64, 2f64, 0f64])?,
        "kernel" => t.filled([1, 1, 1, 1], 1f64)?,
        "weights" => t.from_rows([[1f64, 0f64]])?];
    let p = t.data(ad.output(ad.run(g, inputs, "probability")?))[0];
    let logp = t.data(ad.output(ad.run(g, inputs, "logp")?))[0];
    put(inputs, "label", t.from_rows([[1f64, 0f64]])?);
    let batch = ad.run(g, inputs, "loss")?;
    let loss = t.data(ad.output(batch))[0];
    let dw = t.data(ad.gradient(ad.gradients(batch)?, "kernel")?)[0];
    print(f"p {p:.3} log p {logp:.3}");
    print(f"loss {loss:.3} filter gradient {dw:.3}");
    ok(())
}
```

```text
p 0.881 log p -0.127
loss 0.127 filter gradient -0.238
```

### `autodiff.conv2d`

Cross-correlate channels-last images `[batch, height, width, channels]` with filters `[height, width, input channels, output channels]`. Pass a positive stride and a symmetric zero padding. Incomplete trailing windows are skipped. Both images and filters receive gradients.

### `autodiff.max_pool2d`

Slide a square window with a positive stride. Keep the largest value in each channel. The first maximum in row-major order receives the derivative. Gradients from overlapping windows add.

### `autodiff.matmul`

Multiply the final two axes as matrices and broadcast leading dimensions. A shared matrix receives gradients from all batches in which it appears.

### `autodiff.softmax`

Convert scores to probabilities on one axis. Subtracting the maximum before exponentiating avoids overflow for large finite logits.

### `autodiff.log_softmax`

Compute log probabilities directly on an axis. This avoids taking the logarithm of a probability rounded to zero.

### `autodiff.cross_entropy`

Take **raw scores** and target probabilities of the same shape with at least two classes on the last axis. Each target row must sum to one within `1e-8`. Return the average negative log likelihood over rows as a scalar. A one-hot vector selects one class. Soft targets can distribute the label across classes.

## Train on token IDs

A learned table maps each input ID to a row of class scores. A [tokenizer](tokenizer.md) can supply the IDs. The same graph accepts different sequences.

```rustv playground
use std tensor as t;
use std autodiff as ad;

fn main() -> result<unit> {
    let mut g = ad.graph(["table","ids","labels"])?;
    g = ad.embedding(g,"scores","table","ids")?;
    g = ad.sparse_cross_entropy(g,"loss","scores","labels")?;
    let pass = ad.run(g,map["table" => t.filled([3,2],0f64)?,
        "ids" => t.indices([2],[1,1])?,
        "labels" => t.indices([2],[0,0])?],"loss")?;
    let gradients = ad.gradients(pass)?;
    let change = t.data(ad.gradient(gradients,"table")?);
    print(f"row 1   {change[2]:.1} {change[3]:.1}");
    ok(())
}
```

```text
row 1   -0.5 0.5
```

### `autodiff.embedding`

Add a [row lookup](tensor.md#use-class-ids) with the table and ID tensor as named inputs. Backpropagation adds every occurrence to the corresponding table row. An unused row receives zeros. The ID edge carries no derivative.

### `autodiff.sparse_cross_entropy`

Add a scalar mean loss from raw class scores and a tensor of class indices. The scores receive the softmax probabilities minus one at the selected class, scaled by the incoming derivative and divided by the row count. The label edge carries no derivative. Use `autodiff.cross_entropy` for distributions.

## Attend to earlier tokens

Equal keys give equal attention weights to all visible tokens. With a causal mask the first result only sees the first token. The second averages both. A training pass can randomly omit features and reproduce that choice with the same seed.

```rustv playground
use std autodiff as ad;
use std tensor as t;

fn main() -> result<unit> {
    let mut g = ad.graph(["q", "v"])?;
    g = ad.attention(g, "context", "q", "q", "v", true)?;
    g = ad.dropout(g, "features", "context", 0.5f64)?;
    let inputs = map["q" => t.filled([1, 2, 1], 1f64)?,
        "v" => t.create([1, 2, 1], [2f64, 6f64])?];
    let context = t.data(ad.output(ad.run(g, inputs, "features")?));
    let first = ad.train(g, inputs, "features", 7)?;
    let repeat = ad.train(g, inputs, "features", 7)?;
    print(f"context {context[0]:.1} {context[1]:.1}");
    print(f"same mask {ad.output(first) == ad.output(repeat)}");
    ok(())
}
```

```text
context 2.0 4.0
same mask true
```

### `autodiff.attention`

Compute scaled dot-product attention over the last two dimensions. Query and key must share a feature width, key and value a sequence length, and all three their leading dimensions. Causal attention requires equal query and key lengths and excludes later keys from both passes. The reverse pass recomputes one row of probabilities at a time.

### `autodiff.dropout`

During training, omit each element with probability `p` in `[0, 1)` and scale the retained elements by `1 / (1 - p)`. Backpropagation uses the same mask. Inference returns the input unchanged.

### `autodiff.train`

Record a training pass for the requested target. Choose a different seed for each step to vary the dropout mask. The seed and graph determine the mask. Parameter updates are a separate operation.

## Fit one weight and resume

The optimizer holds only the trainable inputs. Merge those with the batch before each pass. This example fits a weight to a single measurement and checks that a restored optimizer produces exactly the same next update.

```rustv playground
use std autodiff as ad;
use std tensor as t;

fn main() -> result<unit> {
    let mut g = ad.graph(["w", "x", "y"])?;
    g = ad.multiply(g, "prediction", "w", "x")?;
    g = ad.mean_squared_error(g, "loss", "prediction", "y")?;
    let mut model = ad.adam(map["w" => t.filled([1], 0f64)?])?;
    for i in 0..3 {
        let mut batch = ad.parameters(model);
        put(batch, "x", t.filled([1], 2f64)?);
        put(batch, "y", t.filled([1], 4f64)?);
        let pass = ad.train(g, batch, "loss", i)?;
        let d = ad.gradients(pass)?;
        let restored = ad.resume(ad.checkpoint(model)?)?;
        model = ad.step(model, d, 0.1f64, 1f64)?;
        let same = model == ad.step(restored, d, 0.1f64, 1f64)?;
        let loss = t.data(ad.output(pass))[0];
        print(f"step {ad.updates(model)} loss {loss:.2} replay {same}");
    }
    ok(())
}
```

```text
step 1 loss 16.00 replay true
step 2 loss 14.44 replay true
step 3 loss 12.96 replay true
```

### `autodiff.mean_squared_error`

Return the mean squared difference over every element of two identically shaped tensors. The result is a scalar.

### `autodiff.adam`

Start an optimizer with 1 to 4,096 named parameters and up to 16,777,216 parameter elements in total. Both moments and the step counter start at zero.

### `autodiff.parameters`

Read the current map of weights. For inference, this is the only part of an optimizer that the graph needs.

### `autodiff.step`

Apply one Adam update with bias correction, decay factors 0.9 and 0.999 and epsilon `1e-8`. Supply a positive learning rate. A positive final argument clips the global L2 norm over trainable parameters before updating moments. Zero disables clipping. Every parameter must match a recorded input in name, shape and value, so gradients from different weights are rejected.

### `autodiff.updates`

Read the number of completed steps. The exact counter limit is 9,007,199,254,740,991.

### `autodiff.checkpoint`

Export the scalar `adam/step` and each `value/`, `first/` and `second/` tensor keyed by parameter name. Use [SafeTensors](safetensors.md) with `F64` to preserve values exactly. Store the graph definition, batch order and seed policy separately.

### `autodiff.resume`

Restore the weights, moments and step counter together. Missing or additional entries, incompatible shapes, a negative second moment or a fractional step fail validation.

## Adapt a frozen projection

Low-rank adaptation (LoRA) lets a small pair of trainable matrices change a
larger, fixed matrix. Suppose `W` maps three features to two scores. At rank
one, `A` has shape `[3,1]` and `B` has shape `[1,2]`. The adapted operation
computes `X W + (alpha / rank) (X A) B`. Starting with a zero `B` preserves
the original scores while allowing the first optimizer step to update `B`.

```rustv playground
use std autodiff as ad;
use std tensor as t;

fn main() -> result<unit> {
    let w = t.filled([3,2],0.1f64)?;
    let (a,b) = ad.lora_factors(w,1,21)?;
    let x = t.create([1,3],[1f64,2f64,3f64])?;
    let y = t.create([1,2],[1f64,0f64])?;
    let mut g = ad.graph(["x","w","labels"])?;
    g = ad.matmul(g,"scores","x","w")?;
    g = ad.mean_squared_error(g,"loss","scores","labels")?;
    g = ad.lora(g,["w"],2f64)?;
    let factors = map["w.lora_a"=>a,"w.lora_b"=>b];
    let inputs = map["x"=>x,"w"=>w,"labels"=>y,"w.lora_a"=>a,"w.lora_b"=>b];
    let trace = ad.run(g,inputs,"loss")?;
    let state = ad.minimize(ad.adam(factors)?,trace,0.01f64,1f64)?;
    print(f"{ad.updates(state)} step, {map_len(ad.parameters(state))} factors");
    if ad.merge_lora(w,a,b,2f64)? != w { return err("initial delta"); }
    ok(())
}
```

```text
1 step, 2 factors
```

### `autodiff.lora_factors`

Supply a matrix, a positive rank no greater than its smaller dimension,
and a seed. The returned pair has shapes `[inputs,rank]` and
`[rank,outputs]`. The first matrix uses a seeded uniform distribution
with bound `1 / sqrt(inputs)`. The second is zero.

### `autodiff.lora`

Supply a graph, a nonempty list of distinct input names and positive
finite `alpha`. Each input must appear only as the right operand of one
or more `matmul` operations. A weight called `w` gains graph inputs
`w.lora_a` and `w.lora_b`. Names and the 4,096-node limit are checked
when adapting the graph. Shapes and the scaled coefficient are checked
at evaluation. Every use of the same matrix shares its factors. Dropout
keeps its original seed positions.

Initialize Adam with the factors alone. Supply the base matrix and the
latest factors at every forward pass. Reverse mode accumulates gradients
for both factors and the features, and stops at the base matrix. Gradients
from a later layer can still reach an earlier adapter through frozen layers.

### `autodiff.minimize`

Pass Adam state, a trace ending in a scalar loss, a positive learning rate
and a nonnegative norm limit. Zero disables clipping. The update skips
branches that cannot reach any parameter in the optimizer. Matrix products
omit the unwanted input gradients. The same parameter freshness checks as
`autodiff.step` apply. Use `autodiff.gradients` to inspect the full derivative.

### `autodiff.merge_lora`

Supply `W`, `A`, `B` and `alpha` to obtain `W + (alpha / rank) A B`.
This creates a dense matrix for inference. The order of floating-point
operations differs from the factored calculation, so use a tolerance
when comparing scores. See [decoder adapters](transformer.md#fine-tune-a-decoder)
for named projections, resumable training and small files.

## Carry state across a stream

A recurrent layer updates one hidden vector per example at each step. You can predict one sample at a time or process a batch of recordings with different lengths. Give each recording its own row. A row of length zero leaves the original state intact.

This example starts two rows at 8 and shares a set of zero weights. Each GRU update halves its hidden value. Only the first row gets all three updates. Reuse the carry to continue either recording. The LSTM uses an additional memory vector.

```rustv playground
use std autodiff as ad;
use std tensor as t;

fn main() -> result<unit> {
    let base = ad.graph(["x","h","c","w","b","lengths"])?;
    let gates = ad.Gates("w","w","b","b");
    let gru = ad.gru(base,"meter","x","h",gates,some("lengths"),false)?;
    let mut feed = map[
        "x" => t.filled([2,3,1],0f64)?,
        "h" => t.filled([2,1],8f64)?,
        "c" => t.filled([2,1],4f64)?,
        "w" => t.filled([3,1],0f64)?,
        "b" => t.filled([3],0f64)?,
        "lengths" => t.create([2],[3f64,1f64])?
    ];
    let pass = ad.run(gru,feed,"meter")?;
    let next = ad.carry(pass,"meter")?;
    let hidden = t.data(next.hidden);
    let sequence = t.data(ad.output(pass));
    print(f"Hidden {hidden[0]:.1} and {hidden[1]:.1}");
    print(f"Padded output {sequence[5]:.1}");

    put(feed,"h",next.hidden);
    let more = ad.run(gru,feed,"meter.hidden")?;
    let resumed = t.data(ad.output(more));
    print(f"Continued {resumed[0]:.3} and {resumed[1]:.3}");

    let lstm = ad.lstm(base,"store","x","h","c",gates,some("lengths"),true)?;
    put(feed,"w",t.filled([4,1],0f64)?);
    put(feed,"b",t.filled([4],0f64)?);
    let memory = ad.run(lstm,feed,"store.cell")?;
    let cells = t.data(ad.output(memory));
    print(f"Cell {cells[0]:.1} and {cells[1]:.1}");
    ok(())
}
```

```text
Hidden 1.0 and 4.0
Padded output 0.0
Continued 0.125 and 2.000
Cell 0.5 and 2.0
```

### `autodiff.Gates`

Name four graph inputs or earlier outputs. Let `I` be the input width, `H` the hidden width and `R` the total number of gate rows. Use `weight_ih` with shape `[R,I]` and `weight_hh` with shape `[R,H]`. Supply `bias_ih` and `bias_hh` as two `[R]` vectors. For a bias-free layer pass a tensor of zeros. Each gate uses `H` consecutive rows. Keep the input and recurrent biases separate when loading weights.

### `autodiff.gru`

Add a gated recurrent unit. The [GRU parameter order](https://docs.pytorch.org/docs/2.9/generated/torch.nn.GRU.html) is reset, update, then candidate. With `R = 3*H`, the reset gate multiplies the candidate's recurrent projection including its recurrent bias. An update gate near one retains the previous hidden state.

Pass inputs of shape `[batch,steps,I]` and initial hidden values of shape `[batch,H]`. Omit lengths with `none()` or name a tensor of shape `[batch]` with exact integers from zero to `steps`. Each row starts at position zero. Set `reverse` to visit its valid prefix from last to first. Outputs stay in input order. Padded positions and their input gradients are zero. Lengths carry no gradient.

The name selects the full `[batch,steps,H]` output. Append `.hidden` to select the last valid hidden value in traversal order as `[batch,H]`. For a bidirectional layer, create two scans with different names, then concatenate the outputs on axis 2 or the final hidden values on axis 1.

### `autodiff.lstm`

Add a long short-term memory layer with the same input shapes, lengths and reverse option. Also provide the initial cell state with shape `[batch,H]`. With `R = 4*H`, the [LSTM parameter order](https://docs.pytorch.org/docs/2.9/generated/torch.nn.LSTM.html) is input, forget, candidate, then output. Use the name with `.cell` to select the final cell state. Each layer implements one direction without projection. To stack layers, feed the first sequence into the second scan with the same lengths.

### `autodiff.carry`

Read the final hidden state and optional cell from any trace that evaluated the named layer. Supply the original layer name even when the target was `.hidden`, `.cell` or a downstream loss. Pass these tensors into the next run to continue a stream. Backpropagation stops between separate runs. To propagate derivatives through several chunks, connect the named states to later layers inside the same graph.

Each scan reserves `.states` for its trajectory. For a GRU, allow `batch*(steps+1)*H` saved elements. An LSTM needs twice as many. Each trajectory must fit the [tensor limit](tensor.md), and selected views also count toward the graph's trace budget. The backward pass recomputes each step's gates.

## Learn an image transform

A registration model can learn where to read a source image from a few
target pixels. Here a four-pixel image has a horizontal ramp of two units
and a vertical ramp of four. Sampling the center gives a value of four.
The last column of the affine derivative tells you how much a translation
along either axis would change that value.

```rustv playground
use std autodiff as ad;
use std tensor as t;

fn main() -> result<unit> {
    let mut g = ad.graph(["image","filter","matrix"])?;
    g = ad.depthwise2d(g,"features","image","filter",1,0)?;
    g = ad.affine_grid2d(g,"grid","matrix",1,1,true)?;
    g = ad.grid_sample2d(g,"pixel","features","grid",true,true)?;
    let x = t.create([1,2,2,1],[1f64,3f64,5f64,7f64])?;
    let kernel = t.filled([1,1,1,1],1f64)?;
    let matrix = t.create([1,2,3],[1f64,0f64,0f64,0f64,1f64,0f64])?;
    let run = ad.run(g,map["image"=>x,"filter"=>kernel,"matrix"=>matrix],"pixel")?;
    let slopes = ad.backward(run,t.filled([1,1,1,1],1f64)?)?;
    let a = t.data(ad.gradient(slopes,"matrix")?);
    print(f"center {t.data(ad.output(run))[0]:.0}   shifts {a[2]:.0} and {a[5]:.0}");
    ok(())
}
```

```text
center 4   shifts 1 and 2
```

To recover a transformation from four target points, run
[the calibration example](../../examples/ai/align_chart.rv). It averages
each channel separately and trains only the matrix.

Run `rustv run examples/ai/align_chart.rv` from a source checkout.

### `autodiff.depthwise2d`

Name the image and kernel nodes, then supply a stride and symmetric
padding. The kernel gradient keeps the original
`[height,width,channels,multiplier]` shape. A channel contributes
only to its own filter bank.

### `autodiff.affine_grid2d`

Name the transform node and give an output height, width and alignment
flag. Each matrix maps output centers into the input image. An axis with
one output pixel has coordinate zero, so the column multiplying it gets
no gradient. Use several noncollinear output points to fit all six entries.

### `autodiff.grid_sample2d`

Name the source and grid nodes, followed by the alignment and border
flags. Gradients flow to both inputs. Repeated samples accumulate. With a
clamped border, a coordinate pinned to an edge has zero derivative along
that axis. Start inside the image when training a translation. The
[tensor guide](tensor.md#sample-and-transform-an-image) describes the
coordinate system and zero padding.

## Train a tied encoder and decoder

Use the same filter to encode and decode a small image. Unshuffling packs each 2 × 2 block into four channels. Shuffling it back preserves the pixels and the gradient. The encoder samples alternate columns. An output adjustment of one restores the fourth column when decoding. Finally, average each block. The gradient of the sum of those averages includes both uses of the filter.

```rustv playground
use std autodiff as ad;
use std tensor as t;

fn main() -> result<unit> {
    let p = t.Conv2d(1,2,1,1,0,0,0,0,1);
    let mut g = ad.graph(["x","w"])?;
    g = ad.pixel_unshuffle(g,"packed","x",2)?;
    g = ad.pixel_shuffle(g,"restored","packed",2)?;
    g = ad.conv2d_with(g,"encoded","restored","w",p)?;
    g = ad.conv_transpose2d(g,"image","encoded","w",p,0,1)?;
    g = ad.avg_pool2d(g,"summary","image",2,2)?;
    let x = t.create([1,2,4,1],[2f64,3f64,5f64,7f64,0f64,0f64,0f64,0f64])?;
    let w = t.filled([1,1,1,1],2f64)?;
    let pass = ad.run(g,map["x"=>x,"w"=>w],"summary")?;
    let y = ad.output(pass);
    let seed = t.filled(t.shape(y),1f64)?;
    let dw = ad.gradient(ad.backward(pass,seed)?,"w")?;
    print(f"means {t.data(y)[0]:.0} {t.data(y)[1]:.0}   weight gradient {t.data(dw)[0]:.0}");
    ok(())
}
```

```text
means 2 5   weight gradient 7
```

### `autodiff.conv2d_with`

Add a [grouped or dilated convolution](tensor.md#reconstruct-an-image) with independent strides and borders. Input and filter derivatives use the same channel groups and tap locations as the forward operation.

### `autodiff.conv_transpose2d`

Add the transposed operation with the same filter layout. The final two arguments select the trailing output adjustment for height and width. The input derivative applies the corresponding forward convolution. Shared filter names accumulate all paths.

### `autodiff.avg_pool2d`

Average complete square windows. Backward divides the incoming derivative evenly over each window and adds contributions where windows overlap.

### `autodiff.pixel_shuffle`

[Rearrange channels into spatial tiles](tensor.md#move-channels-into-pixels). Backward unshuffles the incoming derivative.

### `autodiff.pixel_unshuffle`

Group nonoverlapping square tiles into channels. Backward shuffles the incoming derivative into image order.
