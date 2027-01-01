# Compute with tensors

Use `std tensor` for dense arrays, strided views and sparse matrices of finite `f64` values. Axes and indices start at zero. Values follow row-major order, so the last index changes fastest. A dense tensor or view can have up to 32 axes and 16,777,216 elements. Every dimension must be positive. An empty shape represents one scalar. Operations preserve their inputs.

## Arrange a batch

Put samples on axis zero. A reshape preserves storage order. Use `permute` to move the features themselves.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let batch = t.from_rows([[1f64,2f64,3f64], [4f64,5f64,6f64]])?;
    let flat = t.reshape(batch, [6])?;
    let columns = t.permute(batch, [1,0])?;
    let changed = t.with_value(columns, [0,1], 9f64)?;
    if t.at(batch, [1,0]) != some(4f64) || t.shape(changed) != [3,2] {
        return err("batch");
    }
    let values = t.data(changed);
    print(f"rank {t.rank(batch)}, {t.size(flat)} entries");
    print(f"first feature {values[0]:.0} {values[1]:.0}");
    ok(())
}
```

```text
rank 2, 6 entries
first feature 1 9
```

### `tensor.from_rows`

Construct a rank-two [tensor](../api-types.md#tensortensor) from nonempty rows of equal length.

### `tensor.shape`

Return the ordered list of dimensions. Editing this list leaves the tensor unchanged.

### `tensor.rank`

Return the number of dimensions.

### `tensor.size`

Return the number of stored elements.

### `tensor.data`

Return a flat snapshot for a file, a chart or a [matrix](matrix.md#build-and-inspect-a-matrix).

### `tensor.at`

Read one value. A missing or extra axis and an out-of-range index give `none()`.

### `tensor.with_value`

Replace a single element. An invalid index or a nonfinite value returns an error.

### `tensor.reshape`

Give the same values a new shape with the same element count.

### `tensor.permute`

Specify the source axis for each output axis, using each exactly once. For example, `[0,2,3,1]` moves channels from the second to the last axis of an image batch.

## Crop a batch without copying pixels

An image has two rows of three values. Keep alternate columns, turn the bottom row into the first row and transpose the selection. Repeat it twice without allocating a second image. Only the final dense export needs room for eight new numbers.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let image = t.from_rows([[1f64,2f64,3f64],[4f64,5f64,6f64]])?;
    let crop = t.view_slice(t.view(image),1,0,3,2)?;
    let flipped = t.view_reverse(crop,0)?;
    let tile = t.view_permute(flipped,[1,0])?;
    let batch = t.view_broadcast(tile,[2,2,2])?;
    if t.view_shape(batch) != [2,2,2] || t.view_at(batch,[1,0,1]) != some(1f64) {
        return err("unexpected pixel");
    }
    let exported = t.materialize(batch,64)?;
    let kernel = t.view(t.from_rows([[1f64],[2f64]])?);
    let response = t.data(t.matmul_views(batch,kernel,32)?);
    let gradient = t.view_backward(batch,t.filled([2,2,2],1f64)?,48)?;
    let original = t.data(gradient);
    print(f"{t.view_size(batch)} values, first {t.data(exported)[0]:.0}");
    print(f"response {response[0]:.0} {response[1]:.0}");
    print(f"used twice {original[0]:.0}, skipped {original[1]:.0}");
    ok(())
}
```

```text
8 values, first 4
response 6 12
used twice 2, skipped 0
```

### `tensor.view`

Take a [view](../api-types.md#tensorview) of a dense tensor. The view keeps the original storage alive. On native targets a change to the source value uses copy-on-write, so the view continues to see the old values.

### `tensor.view_shape`

Return logical axis lengths in the current order. This can differ from the source tensor's shape.

### `tensor.view_size`

Count logical elements. A scalar counts as one. Repeated positions each count toward the usual 16,777,216-element limit.

### `tensor.view_at`

Return the element at a complete list of zero-based coordinates. A wrong rank or any out-of-range coordinate gives `none()`.

### `tensor.view_slice`

Keep positions `start`, `start + step` and so on up to, but excluding, `end` on one axis. Use a positive step and a nonempty range within that axis. Coordinates refer to the current view, so a slice after reversal starts at the opposite edge.

### `tensor.view_reverse`

Reverse the order of one existing axis. Applying this twice restores its original direction.

### `tensor.view_permute`

List every source axis once, in the desired output order. For a matrix use `[1,0]` to transpose. The element storage stays in its original order.

### `tensor.view_broadcast`

Repeat leading or singleton axes to reach the requested shape. Align dimensions from the right. The result still refers to the original elements.

### `tensor.materialize`

Export a dense tensor in logical row-major order. Set `max_bytes` to at least eight times the logical element count. This checks the output payload before allocation, even when an unchanged tensor can reuse its input storage. The budget excludes inputs, allocator overhead and shape metadata.

### `tensor.matmul_views`

Multiply the final two axes as matrices, broadcasting any leading axes. Both inputs can be views. The dense result must fit `max_bytes` and the operation may perform up to 268,435,456 multiply-adds. An incompatible shape or a nonfinite result returns an error.

### `tensor.view_backward`

Map a derivative with the view's exact shape back to the original dense tensor. Repeated positions add their derivatives together. Skipped positions get zero. The byte budget applies to the original shape, which can be larger than the current view. Nonfinite sums fail.

## Aggregate sparse features

Each output row gathers information from a few neighboring nodes. Use coordinates for the edges. Here two half-weight edges share the same endpoints and combine into one. A full graph can have far too many cells to store densely.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let edges = [t.Entry(0,2,0.5f64),t.Entry(1,0,2f64),
                 t.Entry(0,2,0.5f64),t.Entry(0,1,1f64)];
    let graph = t.sparse(2,3,edges)?;
    let nodes = t.view(t.from_rows([[1f64,2f64],[3f64,4f64],[5f64,6f64]])?);
    let output = t.sparse_matmul(graph,nodes,32)?;
    let reverse = t.sparse_transpose(graph);
    if t.sparse_shape(reverse) != [3,2] || t.sparse_at(reverse,2,0) != some(1f64) ||
       t.at(t.sparse_dense(graph,48)?,[0,0]) != some(0f64) {
        return err("edge mismatch");
    }
    let (weights,features) = t.sparse_backward(graph,nodes,t.filled([2,2],1f64)?,72)?;
    let first = t.sparse_entries(graph)[0];
    let result = t.data(output);
    print(f"{t.nonzeros(graph)} edges, first row {result[0]:.0} {result[1]:.0}");
    print(f"edge {first.row} {first.column} gradient {weights[0]:.0}");
    print(f"first feature gradient {t.data(features)[0]:.0}");
    ok(())
}
```

```text
3 edges, first row 8 10
edge 0 1 gradient 7
first feature gradient 2
```

### `tensor.Entry`

Describe a zero-based row, column and `f64` value. The [record](../api-types.md#tensorentry) can describe any coordinate. `tensor.sparse` validates it against a particular shape.

### `tensor.sparse`

Construct a [sparse matrix](../api-types.md#tensorsparse) from unsorted entries. Both dimensions must be between 1 and 1,048,576. Supply at most 1,048,576 entries. The builder adds repeated coordinates in input order, rejects nonfinite values or intermediate sums and removes exact zeros. An empty entry list produces an all-zero matrix.

### `tensor.sparse_shape`

Return `[rows,columns]`. Empty rows or columns keep their positions. A sparse shape can exceed the dense element limit.

### `tensor.nonzeros`

Count stored cells after combining duplicates and removing zeros.

### `tensor.sparse_entries`

List stored weights once per coordinate in row-major order. Keep this order to pair each weight with the corresponding derivative.

### `tensor.sparse_at`

Look up a cell by row and column. A missing entry inside the matrix gives `some(0f64)`. A coordinate outside the shape gives `none()`.

### `tensor.sparse_transpose`

Exchange rows and columns using compressed storage. The result retains the canonical ordering and the number of nonzero cells.

### `tensor.sparse_dense`

Create a dense tensor with implicit zeros filled in. The logical size must fit both the dense element limit and the supplied `max_bytes` budget for `f64` values.

### `tensor.sparse_matmul`

Multiply a sparse matrix by a rank-two view with one feature row per input column. Return a dense feature table, including zeros for rows with no edges. The byte budget covers the output payload. The product of stored entries and feature width must be at most 268,435,456. Nonfinite results fail.

### `tensor.sparse_backward`

Given a derivative with the exact shape of the product, return a pair. The list contains derivatives for stored weights in `tensor.sparse_entries` order. The tensor gives derivatives for the original dense storage behind the feature view. A removed zero has no weight slot. This uses the same work bound as the forward pass and rejects nonfinite gradients. Include both returned payloads in `max_bytes`.

## Keep trainable sparse weights

Use the coordinates of a sparse matrix as a fixed network layout. Each stored edge has one independently trainable value. Initializing or updating a coefficient to zero keeps that edge available for the next update.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let layout = t.sparse(2,2,[t.Entry(1,0,2f64),t.Entry(0,1,1f64)])?;
    let initial = t.sparse_weights(layout)?;
    let features = t.view(t.from_rows([[3f64],[5f64]])?);
    let weights = t.create([2],[0f64,t.data(initial)[1]])?;
    let out = t.sparse_linear(layout,weights,features,16)?;
    let seed = t.filled([2,1],1f64)?;
    let (dw,dx) = t.sparse_linear_backward(layout,weights,features,seed,32)?;
    if t.data(out) != [0f64,6f64] || t.data(dw) != [5f64,3f64] ||
       t.data(dx) != [2f64,0f64] { return err("unexpected sparse result"); }
    print(f"first prediction {t.data(out)[0]:.0}");
    print(f"first weight gradient {t.data(dw)[0]:.0}");
    ok(())
}
```

```text
first prediction 0
first weight gradient 5
```

The first coefficient contributes zero to the prediction. Its gradient is five, the feature it would multiply. [Use the same layout in a training graph](autodiff.md#train-sparse-connections).

### `tensor.sparse_weights`

Return a one-dimensional tensor of coefficients in `tensor.sparse_entries` order. At construction, duplicate coordinates combine and zeros disappear. Use a nonempty pattern. If an edge should start at zero, give it a nonzero entry in the pattern and pass a zero in the separate weight vector.

### `tensor.sparse_linear`

Multiply features by replacement weights at the supplied coordinates. Pass exactly one value per stored coordinate in a rank-one tensor. The feature view has one row per column of the pattern. The result has one row per row of the pattern. The byte budget applies to the output, with the same operation limits as `tensor.sparse_matmul`.

### `tensor.sparse_linear_backward`

Pass the pattern, current weights, feature view and a derivative shaped like the prediction. Return a pair containing the coefficient gradient and the gradient of the **original** feature tensor. Repeated view positions accumulate. Allow eight bytes for every stored edge and every original feature value combined. A shape mismatch, budget violation or nonfinite derivative fails the call.

## Look up embeddings

Use token numbers to select rows. Repeated tokens pick the same vector. Split the result and join it again on the sequence axis.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let table = t.create([3,2], [1f64,0f64, 0f64,1f64, 2f64,3f64])?;
    let tokens = t.gather(table, 0, [2,1,2])?;
    let first = t.slice(tokens, 0, 0, 1)?;
    let rest = t.slice(tokens, 0, 1, 3)?;
    let joined = t.concat([first,rest], 0)?;
    print(f"{t.size(joined)} embedding values");
    ok(())
}
```

```text
6 embedding values
```

### `tensor.create`

Build from a shape and an exact number of flat values. Reject a nonfinite value or invalid shape.

### `tensor.gather`

Select a nonempty list of indices along one axis, preserving order and duplicates.

### `tensor.slice`

Take the nonempty interval from `start` up to, and excluding, `end` along one axis.

### `tensor.concat`

Join one or more tensors on the chosen axis. The other dimensions must match exactly.

## Search local embeddings

An app can find related documents by comparing their feature vectors.
Supply vectors from the same model with one value per feature. This
example uses two-dimensional directions so you can check the scores by
hand. The matching film stays out of the shelf results. Removing the
atlas from a new index leaves the earlier one intact.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let query = t.create([2],[1f64,0f64])?;
    let book = t.VectorKey("shelf","atlas");
    let atlas = t.Embedding(book,t.create([2],[4f64,3f64])?);
    let chart = t.Embedding(t.VectorKey("shelf","map"),query);
    let clip = t.Embedding(t.VectorKey("film","atlas"),query);
    let index = t.index_vectors(t.vector_index(2)?,[atlas,chart,clip])?;
    let matches = t.nearest(index,query,some("shelf"),2)?;
    let exact = t.Neighbor(chart.key,1f64);
    if matches[0]==exact { print("Exact direction"); }
    for hit in matches { print(f"{hit.key.id} {hit.cosine:.1}"); }
    let next = t.remove_vectors(index,[book])?;
    let (count,width) = t.vector_shape(next);
    print(f"{count} rows, {width} features");
    if is_some(t.find_vector(index,book)) { print("Original still contains atlas"); }
    print(int_text(list_len(t.embeddings(next))));
    ok(())
}
```

```text
Exact direction
map 1.0
atlas 0.8
2 rows, 2 features
Original still contains atlas
2
```

### `tensor.VectorKey`

Identify one document by its collection and ID. Each name must occupy
1 to 255 UTF-8 bytes. Matching is exact and case-sensitive. Two
collections may use the same ID.

### `tensor.Embedding`

Associate a key with a rank-one tensor. A vector must be nonzero and
have the configured width. A matrix with one row still has rank two.
Use `tensor.reshape` to turn it into a vector.

### `tensor.Neighbor`

Read the matched `key` and its `cosine`. Scores range from −1 for opposing
directions to 1 for matching directions. Perpendicular directions score 0.

### `tensor.vector_index`

Create an empty index with a fixed width of 1 to 65,536 features.
An index holds at most 65,536 rows and 16,777,216 components. It keeps
both the original vectors and their unit directions in memory.

### `tensor.index_vectors`

Return an index with the supplied rows inserted or replaced. A key may
appear once per batch. A repeated key or invalid row fails the entire
update. Batch multiple edits together to share the cost of copying a
live snapshot.

### `tensor.nearest`

Pass the index, a query vector, `some(collection)` or `none()` and a
limit from 1 to 4,096. An unknown collection produces an empty list.
Search visits the rows in the index, scores every eligible row and keeps
at most the requested number of candidates. Results use descending
cosine, then ascending collection and ID for exact ties. The search is
exhaustive. Its cost grows with the number of stored vectors.

### `tensor.find_vector`

Return the original vector for a key, or `none()` if absent. The
returned components retain their original magnitudes.

### `tensor.remove_vectors`

Return an index without the supplied keys. A missing or repeated key
rejects the batch.

### `tensor.vector_shape`

Read the pair `(row count, feature width)`. An empty index keeps its width.

### `tensor.embeddings`

Export the original rows in key order. To save them together as bytes,
use [SafeTensors](safetensors.md#save-a-vector-index).

## Apply a calibration

Combine different shapes by aligning their trailing dimensions. Each pair must agree or include a one. An absent leading axis behaves like a one. Arithmetic uses a zero stride to reuse the same value across a larger axis.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let x = t.from_rows([[1f64,2f64], [3f64,4f64]])?;
    let bias = t.create([2], [1f64,-1f64])?;
    let gain = t.filled([1], 2f64)?;
    let y = t.multiply(t.add(x, bias)?, gain)?;
    let raw = t.subtract(t.divide(y, gain)?, t.broadcast(bias, [2,2])?)?;
    if raw != x { return err("calibration"); }
    let clipped = t.map_values(y, |v| if v > 6f64 { 6f64 } else { v })?;
    for value in t.data(clipped) { print(f"{value:.0}"); }
    ok(())
}
```

```text
4
2
6
6
```

### `tensor.filled`

Repeat one finite number throughout the requested shape.

### `tensor.broadcast`

Expand singleton axes into the requested shape. A smaller rank or incompatible dimension returns an error.

### `tensor.add`

Add corresponding values after broadcasting. All four arithmetic operations check the result for nonfinite values.

### `tensor.subtract`

Subtract the second tensor from the first after broadcasting.

### `tensor.multiply`

Multiply element by element after broadcasting. Use `tensor.matmul` for matrix products.

### `tensor.divide`

Divide element by element after broadcasting. A zero divisor returns an error.

### `tensor.map_values`

Apply a scalar function in storage order. Stop at the first nonfinite result.

## Classify a batch

Transform two samples with a shared weight matrix. Center and scale the features of each sample, then compute class probabilities. Log probabilities remain useful when a small probability rounds to zero.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let batch = t.from_rows([[2f64,0f64], [0f64,2f64]])?;
    let weights = t.from_rows([[1f64,-1f64], [-1f64,1f64]])?;
    let scores = t.matmul(t.layer_norm(batch, 1e-6f64)?, weights)?;
    let probabilities = t.softmax(scores, 1)?;
    let log_p = t.log_softmax(scores, 1)?;
    let confidence = t.maximum(probabilities, 1)?;
    let totals = t.sum(probabilities, 1)?;
    let averages = t.mean(probabilities, 0)?;
    let classes = t.argmax(log_p, 1)?;
    print(f"labels {classes[0]} {classes[1]}");
    print(f"confidence {t.data(confidence)[0]:.2}");
    print(f"row sum {t.data(totals)[0]:.2}, class mean {t.data(averages)[0]:.2}");
    ok(())
}
```

```text
labels 0 1
confidence 0.98
row sum 1.00, class mean 0.50
```

### `tensor.matmul`

Multiply the final two axes as matrices. For `[...,m,k]` and `[...,k,n]` the result ends in `[m,n]`. All leading axes broadcast. Both inputs need rank two or higher.

### `tensor.layer_norm`

Subtract the mean of each final-axis vector and divide by the square root of its population variance plus a positive finite `epsilon`. A constant vector becomes zeros. Apply learned gain and bias separately with broadcasting.

### `tensor.softmax`

Normalize exponentials on one axis after subtracting its maximum. The output keeps the original shape.

### `tensor.log_softmax`

Compute natural log probabilities directly from centered scores and the log of the exponential sum. Preserve the input shape.

### `tensor.sum`

Sum with a rounding correction, removing the chosen axis. Reducing a vector gives a scalar.

### `tensor.mean`

Average the values along an axis, removing it. Each term is scaled before summation.

### `tensor.maximum`

Take the largest value along the chosen axis and remove that axis.

### `tensor.argmax`

Return the first index of the largest value along the chosen axis. The integer list follows row-major order of the remaining axes.

## Use class IDs

Make a tensor of [token IDs](tokenizer.md) or class labels. Carrying IDs in the input lets one trained graph work on different sentences and different batch sizes.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let table = t.from_rows([[2f64,0f64],[0f64,2f64]])?;
    let ids = t.indices([2,2],[0,1,1,0])?;
    let scores = t.embedding(table,ids)?;
    let shape = t.shape(scores);
    let loss = t.sparse_cross_entropy(scores,ids)?;
    print(f"{shape[0]} by {shape[1]} by {shape[2]}");
    print(f"mean loss {t.data(loss)[0]:.4}");
    ok(())
}
```

```text
2 by 2 by 2
mean loss 0.1269
```

### `tensor.indices`

Convert unsigned IDs to an ordinary tensor with the given shape. Fail if an integer would change when stored as `f64`.

### `tensor.embedding`

Look up rows in a `[vocabulary, width]` table. Append the width to the ID shape. A scalar ID selects one vector and a `[batch, steps]` input produces `[batch, steps, width]`. Every ID must be a nonnegative whole number below the vocabulary size.

### `tensor.sparse_cross_entropy`

Given scores ending in a class dimension of at least two, supply one class ID per row. The label shape equals the score shape without its last dimension. The result is the scalar mean negative log probability, in natural logarithms. Pass raw scores. An invalid class, shape mismatch or nonfinite result fails.

## Rank and sample classes

The same set of scores can give a greedy prediction or a reproducible draw from the most likely classes.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let scores = t.from_rows([[1f64,1f64,0f64],[0f64,2f64,4f64]])?;
    let best = t.top_k(scores,2)?;
    let draw = t.sample(scores,2,1f64,1f64,[0.6f64,0.1f64])?;
    print(f"first two {best[0]} {best[1]}");
    print(f"draws {draw[0]} {draw[1]}");
    ok(())
}
```

```text
first two 0 1
draws 1 2
```

### `tensor.top_k`

Return the top `k` class indices of each final-axis row in descending score order. Lower indices win ties. Results are flat in row order. Use a count between one and the final dimension, inclusive. Selection keeps at most `k` candidates per row.

### `tensor.sample`

Return one index per row. Supply `k`, a cumulative probability `0 < p <= 1`, a nonnegative temperature and one uniform draw in `[0,1)` per row. All numbers must be finite. Zero temperature selects the best class. At positive temperature the function keeps the top `k` scores, divides by temperature and normalizes. It retains the shortest ranked prefix whose probability reaches `p`, then samples that prefix in rank order. Pass the full class count and `p = 1` to sample the whole distribution. Use [seeded draws](random.md) to replay a run.

## Attend to previous tokens

With equal scores the causal mask produces a running mean. Set `causal` to `false` for access to every key, including when the query and key lengths differ.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let query = t.filled([3,2], 0f64)?;
    let values = t.create([3,1], [1f64,3f64,8f64])?;
    let context = t.attention(query, query, values, true)?;
    for value in t.data(context) { print(f"{value:.0}"); }
    ok(())
}
```

```text
1
2
4
```

### `tensor.attention`

Apply scaled dot-product attention. Query and key share their last dimension `d`. Key and value share their sequence length on the preceding axis. Leading batch or head dimensions must match exactly. For each query, divide dot products by `sqrt(d)` and use softmax weights to combine value vectors. Causal mode requires equal sequence lengths and includes the current token. Only one score row is kept at a time. Running time is quadratic for self-attention.

## Attend across cache pages

A decoder can score only the new positions. Here three values occupy two
pages. The first query sees the first two values. The last sees all three.
Equal scores give each **token** the same weight.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let q = t.filled([2,1],0f64)?;
    let keys = [t.filled([2,1],0f64)?,t.filled([1,1],0f64)?];
    let values = [t.create([2,1],[2f64,4f64])?,t.create([1,1],[12f64])?];
    let context = t.paged_attention(q,keys,values,true)?;
    for value in t.data(context) { print(f"{value:.0}"); }
    ok(())
}
```

```text
3
6
```

### `tensor.paged_attention`

Pass queries of shape `[..., queries, depth]` and 1 to 4096 chronological
pairs of key and value tensors. A page holds `[..., rows, depth]` keys and
`[..., rows, channels]` values. Only `rows` can vary between pages. All
leading axes must match the query exactly. The output has shape
`[..., queries, channels]`. The complete key table, complete value table
and output must each fit the tensor limit of 16,777,216 elements.

Each query uses one softmax across all visible keys. With `causal = true`,
queries occupy the final positions in the history, including the current
token. For five keys and two queries, the first sees four keys and the
second sees five. More queries than keys is an error in this mode. With
`false`, each query sees every key.

## Filter an image

A filter can compare neighboring pixels. Here a single channel and one filter produce the horizontal difference at each adjacent pair. Pool the strongest response.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let pixels = t.create([1,2,3,1], [1f64,3f64,4f64, 0f64,5f64,3f64])?;
    let edge = t.create([1,2,1,1], [-1f64,1f64])?;
    let response = t.conv2d(pixels, edge, 1, 0)?;
    let peak = t.max_pool2d(response, 2, 2)?;
    print(f"strongest edge {t.data(peak)[0]:.0}");
    ok(())
}
```

```text
strongest edge 5
```

### `tensor.conv2d`

Cross-correlate `[batch,height,width,channels]` with filters shaped `[height,width,input channels,output channels]`. Use a positive stride on both axes and symmetric zero padding of up to 16,777,216 cells per side. A window must fit the padded input. Drop incomplete trailing windows. A bias vector can be added afterward.

### `tensor.max_pool2d`

Take each channel’s maximum independently over square windows. Supply a positive window and stride. The input uses the same channels-last layout as `conv2d`. There is no padding.

## Apply F32 filters to image rows

Pack a 3 × 3 filter bank once and reuse it for any image with the same input channels. Give workers disjoint row ranges of one prepared image. Each range can read the neighboring rows on both sides, so joining the results in row order gives the same values as one call for the entire image.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let samples = t.image3x3_f32([1.0,2.0,3.0,4.0],2,2,1)?;
    let weights = t.kernel3x3_f32([1.0;9],1,1,"HWIO")?;
    let row = t.conv3x3_rows_f32([samples],[weights],[1.0],1,2)?;
    print(f"{row[0]:.0} {row[1]:.0}");
    let (input,filter,bias) = t.conv3x3_backward_f32(samples,weights,[1.0;4],"HWIO")?;
    print(f"{input[0]:.0} {filter[4]:.0} {bias[0]:.0}");
    let tile = t.valid_image3x3_f32([1.0;12],3,4,1)?;
    let line = t.conv3x3_rows_f32([tile],[weights],[0.0],0,1)?;
    print(f"{line[0]:.0} {line[1]:.0}");
    ok(())
}
```

```text
11 11
4 10 4
9 9
```

The backward pass uses all four output pixels. With an upstream gradient of one at each pixel, each input contributes four times. The center tap sees the sum of the inputs, and the bias contributes once per output.

### `tensor.image3x3_f32`

Supply finite F32 samples in height, width, channel order and the three positive dimensions. The [image](../api-types.md#tensorimage3x3) has zero padding for taps beyond the boundary. The allocation including guard columns needs `(height + 2) * (width + 5) * channels` values and must fit the 16,777,216 element limit.

### `tensor.valid_image3x3_f32`

Supply finite F32 samples in height, width, channel order. Both spatial dimensions must be at least three. Each output uses a complete window of nine input pixels. The output height and width are each two smaller than the input. The 3 × 4 tile in the example produces one row of two values. The allocation including guard columns needs `height * (width + 3) * channels` values and must fit the 16,777,216 element limit.

For tiles, include one extra input pixel on each side. Take those samples from neighboring tiles or fill the border according to the image boundary rule. Pass row ranges in output coordinates to the filter or the matrix operation.

### `tensor.kernel3x3_f32`

Supply finite F32 weights, input channel count, output channel count and one of `"HWIO"`, `"OHWI"` or `"OIHW"`. The letters specify the axes from slowest to fastest varying. H and W each have length three, I counts input channels and O counts output channels. The [filter bank](../api-types.md#tensorkernel3x3) packs output channels in groups of eight. Packed weights must fit the same element limit.

### `tensor.conv3x3_rows_f32`

Pass a nonempty list of images, one corresponding filter bank per image, a bias per output channel and a half-open interval of rows `first..end`. All images must agree on output height and width and all banks must agree on output width in channels. This operation sums unit-stride cross-correlations in input order, then adds the bias once. Supply a zero bias for a linear map. The returned list has shape `[end - first, width, outputs]`. An empty or invalid range, an oversized result, a channel mismatch or a nonfinite bias or result returns an error.

### `tensor.conv3x3_backward_f32`

Differentiate one image and filter bank given the gradient for all output rows. Return input, weight and bias gradients, in that order. The input and upstream lists use HWC order. For complete windows the input derivative includes every border pixel and has the original input dimensions. The upstream list has the smaller output dimensions. Request the weight gradient in `"HWIO"`, `"OHWI"` or `"OIHW"` order. When combining several banks, use the same upstream list for each input pair and apply only one bias gradient. The reversed bank and padded upstream image must also fit the storage limit. The packed gradient group requires eight values per pixel.

## Convert F32 filters to matrix products

Use these operations to pass a [prepared image](#apply-f32-filters-to-image-rows) to a matrix backend. The regular row filter avoids the temporary window matrix. Select a small interval of rows when the full matrix would be too large.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let input = t.image3x3_f32([2.0,5.0],1,2,1)?;
    let bank = t.kernel3x3_f32([1.0;9],1,1,"HWIO")?;
    let weights = t.kernel3x3_matrix_f32([bank])?;
    let rows = t.unfold3x3_rows_f32([input],0,1)?;
    let result = t.add_bias_f32(t.matmul(rows,weights)?,[1.0])?;
    print(f"{result[0]:.0} {result[1]:.0}");
    ok(())
}
```

```text
8 8
```

### `tensor.kernel3x3_matrix_f32`

Combine a nonempty list of filter banks with a shared output count. Each column of the returned matrix gives one output channel. Rows vary from slowest to fastest by bank, kernel row, kernel column and input channel. The F32 weights widen exactly into the standard tensor format. Reuse this matrix across row intervals.

### `tensor.unfold3x3_rows_f32`

Supply one prepared image per filter bank in the same order, plus the first and exclusive end row. The images must have equal output width and height. Each result row groups all input windows for one pixel in the filter matrix order. Zero-padded images include zeros beyond the boundary. Complete windows use only the supplied samples. The temporary window matrix has `(end - first) * width` rows and nine columns per input channel. Both matrices must fit the standard tensor limit.

### `tensor.add_bias_f32`

Narrow a tensor to F32 and add a bias vector along its last dimension. Return a flat list in row-major order. The length of the bias must equal the last dimension. Scalars, nonfinite values and results outside the finite F32 range return an error. A matrix backend can use different precision or accumulation order from the direct F32 row filter.

## Transform F32 channels

Use the same channel order as the [F32 row filters](#apply-f32-filters-to-image-rows). A spline gives each channel its own learned curve. The example uses unit slopes in both channels. It halves the input before activation and checks the derivative of that scale.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let x = [-2.0,4.0,2.0,0.0];
    let slopes = [1.0;6];
    let y = t.channel_spline_f32(x,slopes,0.5)?;
    let (dx,dw) = t.channel_spline_backward_f32(x,slopes,0.5,[1.0;4])?;
    let mean = t.channel_mean_f32(y,2)?;
    let relu = t.leaky_relu_f32(x,0.25)?;
    print(f"{mean[1]:.1} {dx[0]:.1} {list_len(dw)} {relu[0]:.1}");
    ok(())
}
```

```text
1.0 0.5 6 -0.5
```

### `tensor.channel_mean_f32`

Return one mean per channel for a flat list of complete channel groups. Reduce in sample order, multiplying each input by the reciprocal group count before adding. As with the other transforms here, input and output lists must contain between 1 and 16,777,216 finite samples.

### `tensor.channel_spline_f32`

Supply a list of samples, three rows of slopes and a finite input scale. Each row contains one slope per channel. Scale the input first. Inside the unit interval around zero, integrate the quadratic derivative interpolating the slopes at −1, 0 and 1. The curve passes through zero. Beyond those endpoints it continues along the corresponding tangents. The scaled input, curve and gradient sums use F64 internally. Each returned value must fit finite F32.

### `tensor.channel_spline_backward_f32`

Supply the same three arguments as for the forward pass and one upstream gradient per sample. Return derivatives with respect to the unscaled samples and the three slope rows. The slope derivatives sum contributions from all samples of each channel.

### `tensor.leaky_relu_f32`

Multiply each negative sample by the supplied finite slope and leave other values unchanged. Pass zero for ordinary ReLU. An overflowing result returns an error.

## Reconstruct an image

Start with a row of three two-channel pixels. Each channel has two filters. A dilation of two reads the first and third columns. Project the filter responses back onto those positions with the same weights.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let x = t.create([1,1,3,2], [1f64,10f64,2f64,20f64,3f64,30f64])?;
    let weights = t.create([1,2,1,4], [1f64,2f64,3f64,4f64,5f64,6f64,7f64,8f64])?;
    let p = t.Conv2d(1,1,1,2,0,0,0,0,2);
    let y = t.conv2d_with(x,weights,p)?;
    let back = t.conv_transpose2d(y,weights,p,0,0)?;
    print(f"responses {t.data(y)[0]:.0} and {t.data(y)[3]:.0}");
    print(f"first channel {t.data(back)[0]:.0} {t.data(back)[2]:.0} {t.data(back)[4]:.0}");
    ok(())
}
```

```text
responses 16 and 280
first channel 56 0 200
```

### `tensor.Conv2d`

The nine arguments are vertical and horizontal stride, vertical and horizontal dilation, top, bottom, left and right zero padding, then groups. Strides, dilations and the group count must be positive. Each padding is at most 16,777,216. Dilation counts the distance between taps. A three-tap filter at dilation two spans five cells.

### `tensor.conv2d_with`

Cross-correlate an NHWC image with a filter bank `[height,width,channels per group,outputs]`. Both channel counts must divide evenly into groups. Each output sees only the corresponding contiguous group of input channels. Use one group per input channel for depthwise convolution. The output channel count divided by groups gives the number of filters per group. For a standard bias, add a vector with one entry per output channel.

For each axis let `span = (taps - 1) * dilation + 1`. If the window fits, the output length is `1 + floor((input + before + after - span) / stride)`. With equal strides, unit dilation, symmetric padding and one group, this is `tensor.conv2d`.

### `tensor.conv_transpose2d`

Apply the transpose of the linear map above. The same filters map `outputs` channels back to `groups * channels per group`. Overlapping contributions add. Values skipped by the forward filter cannot be recovered. In the example no filter reads the middle pixel.

After the settings, pass `extra_y` and `extra_x`. Each is smaller than its stride. The output length is `(input - 1) * stride + span + extra - before - after` and must be positive. To match a particular encoder input, set `extra` to the remainder of `(original + before + after - span) % stride`. This resolves a size ambiguity at the trailing edge. A newly included pixel can receive a nonzero contribution. See [shared gradients](autodiff.md#train-a-tied-encoder-and-decoder).

## Sample and transform an image

A spatial transform answers a question for each output pixel. Where in the
input should its color come from? Map the centers once, then reuse those
coordinates for every channel. This example rotates a two-by-two image
clockwise and checks how many times each input contributed.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let image = t.create([1,2,2,1],[1f64,2f64,3f64,4f64])?;
    let turn = t.create([1,2,3],[0f64,1f64,0f64,-1f64,0f64,0f64])?;
    let grid = t.affine_grid2d(turn,2,2,true)?;
    let identity = t.filled([1,1,1,1],1f64)?;
    let features = t.depthwise2d(image,identity,1,0)?;
    let frame = t.grid_sample2d(features,grid,true,true)?;
    let pixels = t.data(frame);
    print(f"{pixels[0]:.0} {pixels[1]:.0}");
    print(f"{pixels[2]:.0} {pixels[3]:.0}");
    let ones = t.filled(t.shape(frame),1f64)?;
    let (source,points) = t.grid_sample2d_backward(features,grid,ones,true,true)?;
    let matrix = t.affine_grid2d_backward(points,true)?;
    let zeros = t.filled([1,2,3],0f64)?;
    print(f"one visit each {source == ones}   pinned corners {matrix == zeros}");
    ok(())
}
```

```text
3 1
4 2
one visit each true   pinned corners true
```

### `tensor.depthwise2d`

Filter each input channel independently. Pass an image shaped
`[batch,height,width,channels]` and weights shaped
`[kernel_height,kernel_width,channels,multiplier]`, a positive stride and
symmetric zero padding. Each channel `c` produces `multiplier` consecutive
outputs starting at `c * multiplier`. A multiplier of one keeps the channel
count. To mix the results, follow this operation with a one-by-one
`tensor.conv2d`.

### `tensor.affine_grid2d`

Supply one `[2,3]` matrix per batch element, a positive output height and
width, and `align_corners`. The first row evaluates `a*x + b*y + tx`,
the second `c*x + d*y + ty`. Positive x points right and positive y points
down. The result is `[batch,height,width,2]` in x then y order. A positive
`tx` samples farther right, so visible objects move left. Use the same
alignment setting when sampling. A singleton output axis has center zero.

### `tensor.grid_sample2d`

Pass an NHWC image, a grid shaped `[batch,output_height,output_width,2]`,
`align_corners` and `border`. Each grid point selects up to four input
pixels. Bilinear interpolation gives one output value per input channel.
Images and grids must have equal batch counts.

| Setting | Meaning |
| --- | --- |
| `align_corners = true` | −1 and 1 select the first and last pixel centers. A singleton input axis always selects its one center. |
| `align_corners = false` | −1 and 1 select the outer edges, half a pixel beyond the first and last centers. |
| `border = true` | Clamp each coordinate to the nearest valid center. |
| `border = false` | Every tap beyond the image contributes zero. A sample near an edge can still have live taps. |

### `tensor.grid_sample2d_backward`

Pass the image, grid, upstream derivative with the exact output shape,
and both settings from the forward call. The pair contains derivatives
of the image and of the grid, each in its original shape. Repeated
samples add to a pixel. Grid derivatives sum over channels and include
the scale from normalized coordinates to pixels. At an interior pixel
center the derivative uses the interval to the right or below. A clamped
coordinate at either end has zero derivative. With zero padding a
coordinate a full pixel or more beyond the last live center contributes
no derivative.

### `tensor.affine_grid2d_backward`

Supply the grid derivative and the alignment flag. Each output location
contributes to the same six coefficients for its batch element. This
returns `[batch,2,3]`. To update the matrix automatically, see
[Learn an image transform](autodiff.md#learn-an-image-transform).

## Move channels into pixels

A filter can predict a square of output pixels in separate channels. Rearrange them for display without interpolating. Here the four values in one pixel become a 2 × 2 image with one channel.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let tile = t.create([1,1,1,4], [1f64,3f64,5f64,7f64])?;
    let picture = t.pixel_shuffle(tile,2)?;
    let average = t.avg_pool2d(picture,2,2)?;
    let round_trip = t.pixel_unshuffle(picture,2)?;
    print(f"average {t.data(average)[0]:.0}   exact {tile == round_trip}");
    ok(())
}
```

```text
average 4   exact true
```

### `tensor.avg_pool2d`

Average each channel over a square window with positive side length and stride. Include only complete windows. No padding is added.

### `tensor.pixel_shuffle`

For positive factor `r`, rearrange `[N,H,W,C*r*r]` to `[N,H*r,W*r,C]`. Channel `c*r*r + y*r + x` becomes channel `c` at offset `(x,y)` inside its output square. The input channel count must be divisible by `r*r`.

### `tensor.pixel_unshuffle`

Invert the rearrangement. Both spatial axes must be divisible by the factor. The order and values are preserved exactly.

## Store weights in four or eight bits

A linear layer with two outputs and three inputs has two weight rows. Pack those rows once and keep the activations as ordinary tensors. A zero weight stays zero. A group of zeros uses scale one. Use [the compact decoder](transformer.md#run-a-compressed-decoder) to apply the same operations to a language model.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let weights = t.from_rows([[7f64, 0f64, -7f64], [0f64, 14f64, 0f64]])?;
    let small = t.quantize(weights, 4, 3)?;
    let (rows, width) = (t.quantized_shape(small)[0], t.quantized_shape(small)[1]);
    let group = t.quantized_group(small);
    let bits = t.quantized_bits(small);
    let copy = t.from_quantized(t.quantized_codes(small), t.quantized_scales(small), width, bits, group)?;
    let input = t.from_rows([[3f64, 2f64, 1f64]])?;
    let scores = t.quantized_linear(input, copy)?;
    let second = t.quantized_rows(copy, [1])?;
    print(f"{rows} rows of {width} weights at {bits} bits");
    print(f"same values {t.dequantize(copy) == weights}");
    print(f"selected row {t.size(second)} values");
    print(f"best output {t.top_k(scores,1)?[0]}");
    ok(())
}
```

```text
2 rows of 3 weights at 4 bits
same values true
selected row 3 values
best output 1
```

### `tensor.quantize`

Pack a rank-two tensor in row order. Choose 4 or 8 bits and a group width from 1 to 16,777,216. Groups start over at each row. A group can be shorter at the end. With limits 7 and 127 respectively, the scale is the largest absolute value in a nonzero group divided by the limit, rounded to F32. A scale that overflows or rounds to zero gives an error. Divide each weight by its scale, clip to the signed range and round to the nearest integer with ties away from zero.

Each code stores a signed number from −7 to 7 or −127 to 127 in two's complement. The first four-bit code uses the low half of a byte, the next the high half. A row with an odd number of four-bit codes ends with a zero high half. Group boundaries do not add padding.

### `tensor.quantized_shape`

Return `[rows, columns]` in the original matrix order.

### `tensor.quantized_bits`

Return 4 or 8, the width of a single code.

### `tensor.quantized_group`

Return the maximum number of adjacent columns sharing one scale in a row.

### `tensor.quantized_codes`

Get the packed bytes. Each row takes `columns` bytes at eight bits and `(columns + 1) / 2` at four bits.

### `tensor.quantized_scales`

Get a positive scale tensor of shape `[rows, groups]`. There are `1 + (columns - 1) / group` groups per row.

### `tensor.from_quantized`

Reconstruct a checked matrix from packed bytes, scale tensor, column count, bit width and group width. Reject invalid shapes and lengths, nonpositive scales, scales that overflow when multiplied by the largest level, reserved codes (−8 or −128) and nonzero padding. The restored shape must meet the usual tensor size limit.

### `tensor.quantized_rows`

Decode selected rows only. A nonempty list of valid indices produces a matrix in the requested order. Repeated indices are allowed.

### `tensor.quantized_linear`

Multiply the input by the transpose of the weight matrix, decoding one weight at a time and accumulating in `f64`. Each weight row represents one output. The final dimension of the input must equal the row width. Replace that dimension with the number of rows and preserve any batch axes. Vectors are accepted. Incompatible shapes, oversized results or nonfinite outputs return an error.

### `tensor.dequantize`

Expand the whole matrix into a dense tensor using each signed level times its scale. Quantization generally loses precision. Retain the original weights if you need them for training.

## Store F32 weights as signed bytes

Use one scale and one zero point when a layer stores a flat array of signed bytes. Keep the original dimensions alongside the packed data. This layout accepts every byte value, including the code for −128. A group of [symmetric weights](#store-weights-in-four-or-eight-bits) has different limits and storage rules.

```rustv playground
use std tensor as t;

fn main() -> result<unit> {
    let w = t.quantize_i8_f32([0.0, 1.0, 2.0, 127.5])?;
    let saved: t.AffineI8 = t.AffineI8(hex"8082847f", 0.5, -128i8);
    let output = t.matvec_i8_f32(w, [2.0, -1.0])?;
    let squared = t.mul_add_i8_f32(w, saved, [])?;
    let values = t.dequantize_i8_f32(saved)?;
    print(f"same weights {w == saved}");
    print(f"two rows {output == [-1.0, -123.5]}");
    print(f"third square {squared[2] == values[2] * values[2]}");
    ok(())
}
```

```text
same weights true
two rows true
third square true
```

### `tensor.AffineI8`

Pair the original `bytes codes` with a positive finite `f32 scale` and an `i8 zero_point`. Each byte represents a signed two's-complement integer. The constructor records these fields. Operations check the scale and enforce the 16,777,216 element limit.

### `tensor.quantize_i8_f32`

Find the minimum and maximum of the entire list, including zero. Divide their difference by 255 to obtain the scale. The zero point is −128 minus the minimum divided by the scale. Round this offset to the nearest signed byte and clamp to −128 through 127. Divide each weight by the scale, add the rounded zero point and round and clamp again. Calculations use F32 and halfway cases round away from zero.

Empty and all-zero inputs use a scale of one and a zero point of zero. Nonfinite values, an overflowing range and a scale that rounds to zero are errors. Quantization can lose precision. Keep full-precision weights for training.

### `tensor.dequantize_i8_f32`

Return an F32 list in the original order. For each signed code, subtract the zero point and multiply by the scale. A nonfinite result returns an error.

### `tensor.matvec_i8_f32`

Read the codes as a row-major matrix. The length of the input vector determines the row width. Both operands must be nonempty and the codes must fill complete rows. Decode each weight and accumulate one F32 dot product per row in column order. A nonfinite input or output returns an error.

### `tensor.mul_add_i8_f32`

Multiply two equally long arrays element by element. Subtract each operand's own zero point first. Multiply the centered codes, apply the product of the two scales and then add the corresponding F32 bias. Pass an empty bias list to omit the addition. The combined scale must remain finite and positive. The result must be finite.
