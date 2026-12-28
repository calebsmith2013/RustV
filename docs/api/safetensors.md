# Exchange model weights

Use `std safetensors` to read and write named dense tensors in the [SafeTensors format](https://github.com/safetensors/safetensors#format). A file contains a directory, optional text metadata and contiguous little-endian values in row-major order. The program supplies the graph and verifies that the names, types and shapes match its model. See the [Ink Lab classifier](../learning.md) for an example.

## Inspect a mixed archive

A hand-built file can mix floating weights with integer labels. Look up a tensor before converting it, or pass its original bytes to a consumer that understands its data type.

```rustv playground
use std safetensors as st;
use std tensor as t;

fn main() -> result<unit> {
    let weights = t.create([2], [0.5f64, -1.5f64])?;
    let part = st.source("w", weights, "F16")?;
    let labels = st.Source("classes", "U8", [3], hex"030405");
    let bytes_in = st.build([labels, part], map["format" => "tiny"])?;
    let file = st.parse(bytes_in)?;
    let tag = option_ok_or(map_get(st.metadata(file), "format"), "missing tag")?;
    let info = option_ok_or(st.stat(file, "w"), "missing weights")?;
    let values = t.data(st.read(file, "w")?);
    let classes = st.raw(file, "classes")?;
    print(f"{tag} with {list_len(st.entries(file))} tensors");
    print(f"{info.dtype} {info.count} values in {info.size} bytes");
    print(f"weight {values[1]:.1} label {classes[0]}");
    ok(())
}
```

```text
tiny with 2 tensors
F16 2 values in 4 bytes
weight -1.5 label 3
```

### `safetensors.Source`

Describe an encoded tensor by name, type code, shape and payload bytes. Reserve `__metadata__` for the file’s metadata. The shape of a scalar is an empty list. A zero dimension describes a tensor with no elements.

### `safetensors.source`

Convert a [tensor](tensor.md) to `F64`, `F32`, `F16` or `BF16`. Narrowing can lose precision. Conversion to either 16-bit type rounds the original value to nearest with ties to even. Values that would round to infinity fail.

### `safetensors.build`

Build a file from sources and a map of text metadata. Each shape must account for the exact number of payload bytes. Larger element widths are written first, then names in sorted order. Input order does not affect the result.

### `safetensors.parse`

Check a complete file and return a directory over its bytes. Reject unknown data types, duplicate decoded names and fields, malformed sizes, unindexed bytes, gaps and overlaps. The header limit is 4 MiB and the data limit is 256 MiB. Allow up to 16,384 tensors and 32 axes per tensor, with each dimension at most 2,147,483,647. A name can have up to 4,096 UTF-8 bytes. Apply a file size limit before reading external files.

### `safetensors.entries`

Return entries in payload order. Empty tensors come first at a shared offset. Offsets count from the beginning of the payload after the eight-byte header length and the header itself.

### `safetensors.metadata`

Read the optional text dictionary. The limits are 4,096 fields, 4,096 UTF-8 bytes per key and 65,536 per value. Use the empty map when no metadata is needed.

### `safetensors.stat`

Look up a name without decoding values. An unknown name gives `none()`.

### `safetensors.raw`

Extract the original bytes, including empty tensors and floating-point bit patterns that have no finite tensor representation. The archive validates layout. Conversion to a numeric tensor checks the values.

### `safetensors.read`

Convert one entry to a dense tensor of finite `f64` values. Supported codes include `F64`, `F32`, `F16`, `BF16`, `BOOL` (zero or one), and `I8`, `U8`, `I16`, `U16`, `I32`, `U32`, `I64` and `U64`. Integer magnitude must be at most 2⁵³. A decoded tensor needs 1 to 16,777,216 elements.

## Load a batch of rows

Use a leading-axis slice to convert only the rows needed for a batch. The complete file still resides in memory. For a small model, load all named weights in one call.

```rustv playground
use std safetensors as st;
use std tensor as t;

fn main() -> result<unit> {
    let table = t.from_rows([[1f64, 2f64], [3f64, 4f64], [5f64, 6f64]])?;
    let values = map["table" => table, "bias" => t.filled([2], 0.25f64)?];
    let file = st.parse(st.encode(values, "F32", map<text, text>())?)?;
    let batch = st.read_slice(file, "table", 1, 3)?;
    let model = st.tensors(file)?;
    print(f"{map_len(model)} tensors, batch size {t.shape(batch)[0]}");
    print(f"first value {t.data(batch)[0]:.1}");
    ok(())
}
```

```text
2 tensors, batch size 2
first value 3.0
```

### `safetensors.encode`

Write a map of named tensors in one floating-point type with optional text metadata. Use `F64` for a lossless [Adam checkpoint](autodiff.md#fit-one-weight-and-resume). Use `source` and `build` for mixed precision.

### `safetensors.read_slice`

Decode a nonempty half-open range `[start, end)` on the first axis. The leading dimension becomes `end - start`. Scalars and ranges outside the first axis fail.

### `safetensors.tensors`

Read every entry into one map. Each entry must be convertible and the total is limited to 33,554,432 elements.

## Save a vector index

Store the bytes in a file or application database. On load, the vectors
recover their original magnitudes and the index recomputes the directions
for [cosine search](tensor.md#search-local-embeddings).

```rustv playground
use std tensor as t;
use std safetensors as safe;

fn main() -> result<unit> {
    let east = t.create([2],[3f64,0f64])?;
    let north = t.create([2],[0f64,4f64])?;
    let west = t.create([2],[-1f64,0f64])?;
    let point = t.VectorKey("trail","bridge");
    let index = t.index_vectors(t.vector_index(2)?,[
        t.Embedding(t.VectorKey("town","station"),east),
        t.Embedding(t.VectorKey("trail","falls"),west),
        t.Embedding(point,north)
    ])?;
    let saved = safe.encode_index(index)?;
    let restored = safe.decode_index(saved)?;
    let hits = t.nearest(restored,east,some("trail"),2)?;
    print(hits[0].key.id);
    print(hits[1].key.id);
    let edited = t.remove_vectors(restored,[point])?;
    let (rows,width) = t.vector_shape(edited);
    print(f"{rows} by {width}");
    ok(())
}
```

```text
bridge
falls
2 by 2
```

### `safetensors.encode_index`

Write a deterministic SafeTensors snapshot tagged with the metadata
field `format` set to `rustv-vector-index/1`. The `vectors` entry is an
`F64` matrix with shape `[rows, width]` in ascending key order. Empty
indexes use zero rows. The one-dimensional `U8` entry `keys` stores
two unsigned bytes per row giving the collection and ID byte lengths,
then their UTF-8 bytes in that order.

### `safetensors.decode_index`

Read the complete snapshot and rebuild the index. The reader checks the
format, entry count, shapes, byte lengths, UTF-8 and strict key ordering.
Rows must fit the [index limits](tensor.md#search-local-embeddings) and have a
finite, nonzero direction. A truncated file, an extra key or an invalid
row fails the whole load.
