# Read numeric HDF5 datasets

Import `use std hdf5;` to inspect a classic [HDF5 file](https://support.hdfgroup.org/documentation/hdf5/latest/_f_m_t3.html) in memory. The reader is written in RustV. It only reads the bytes you supply, so opening a file cannot load a filter plug-in or open another file.

## Inspect a recording

This two-row recording has a scalar time step and a unit on the root group. The example includes a gzip-compressed copy of the file so you can run it offline. In a native program, pass the uncompressed bytes from `fs.read_bounded` to `parse`.

```rustv playground
use std bytes;
use std compression;
use std encoding;
use std hdf5 as h;

fn main() -> result<unit> {
    let data = compression.gunzip(encoding.decode64(text_join([
        "H4sIAAAAAAAC/+v0cHHj5ZLiYgABDg4GFgYBBmTwHwokOFD5MPkEKM0IpTug9AommDgzWE4CKi4ANb+DDcL3gIqH",
        "BLm6glT/RwMwewxYYPpHwUgEHq6OASA6AsqHpacTTKjqMjKLS/KLKhmKS1ILkNOlA5n2MjKwQsxghPE1IDQTRABm",
        "PS6aGehSkEpBBXkGSBJWYBDnYBCvh8qzMnCA5ZmYIAZyQH3GzMjAgT3FVwxoPAT7+bswAn0HdRyDAjN+9TDXV7CO",
        "pmH86YoDpRyFpxtFe6iMA4MJN4PJf2ZC6UYAGjUcaDbOGNThIQirF9DqDx5YfgP7mIOhNC+zBMQXZoTkMVh45RaP",
        "pinyQIMdMG3ZA2kQ3m//ACIKAMrFnIEYCAAA"
    ],""))?,2072)?;
    let file = h.parse(data)?;
    for item in h.entries(file) {
        print(f"{item.name} {item.dtype} {item.size} bytes");
    }
    let table = option_ok_or(h.stat(file,"/history"),"missing history")?;
    let samples = h.read_f32(file,table.name)?;
    let step = h.read_f64(file,"/step")?[0];
    let unit = option_unwrap_or(h.string_attribute(file,"/","unit")?,"");
    print(f"{table.shape[0]} rows, step {step} {unit}");
    print(f"First sample {samples[0]}");
    let raw = h.raw(file,"/step")?;
    print(f"{bytes.len(raw)} bytes {encoding.hex(raw)}");
    ok(())
}
```

```text
/history F32 16 bytes
/step F64 8 bytes
2 rows, step 0.5 ms
First sample 0.25
8 bytes 3fe0000000000000
```

### `hdf5.parse`

Parse one file of up to 256 MiB into an [Archive](../api-types.md#hdf5archive). Use a version 0 superblock at byte zero, eight-byte offsets and lengths, version 1 object headers and group symbol tables. This is the classic layout emitted by h5py with `libver="earliest"` for ordinary fixed-size datasets. The reader accepts version 1 dataspaces containing scalar or nonempty arrays and version 3 compact, contiguous or fully allocated chunked layouts.

Numeric datasets can contain whole-width signed or unsigned integers of 8, 16, 32 or 64 bits or floating-point values in IEEE binary16, binary32, binary64 or bfloat16 format. The reader also accepts untagged, fixed-width opaque records. External storage, sparse chunk grids, symbolic links, multiple links to the same object, shared messages and newer group layouts return errors. The reader limits metadata to 32 MiB, objects to 16,384, nesting and rank to 32 and paths to 4,096 UTF-8 bytes. It rejects data that overlaps other datasets, file headers, indexes or heaps. Compact values occupy their own layout message. It checks dimensions and data extents before returning a directory.

### `hdf5.entries`

List all [datasets](../api-types.md#hdf5entry) in breadth-first traversal order. Each entry includes an absolute path, number format, shape, byte order, offset and uncompressed byte length. For chunked data `offset` is zero because there is no single data range. Use the full path to distinguish similarly named datasets in separate groups.

### `hdf5.stat`

Look up a dataset by its exact absolute path. A group or a missing path gives `none()`. The empty shape describes one scalar.

### `hdf5.raw`

Copy the dataset in row-major order with its original byte order. Use [`raw_with`](../index.html#api/hdf5.raw_with) for DEFLATE. The numeric readers use the same uncompressed storage types as `raw`. For untagged opaque records, `dtype` is `V` followed by the byte width. For example, `V2` stores two bytes per record. Ignore `little_endian` for opaque records. Their byte order and meaning come from the application. For an integer array, use [encoding](encoding.md) with the width and byte order indicated by the entry.

### `hdf5.read_f32`

Read up to 16,777,216 `F32`, `F16` or `BF16` values as a flat list in row-major order. The two 16-bit types widen exactly to `f32`. Both byte orders are accepted. The decoder preserves signed zeros and nonfinite values. For uses such as model weights, validate that every value is finite before computing with it.

### `hdf5.read_f64`

Read a binary64 dataset into a flat list of up to 16,777,216 values, with no change of precision. A missing path or a different dataset type returns an error.

### `hdf5.string_attribute`

Look up a scalar ASCII or UTF-8 attribute on an object by its full path and attribute name. Use `"/"` for the root group. A missing key gives `none()`. Unknown objects, malformed attributes and values of another type return errors. Fixed strings and variable strings up to 1 MiB are decoded on request.

## Read compressed chunks

Read a 5 × 3 matrix of binary32 samples from four 3 × 2 chunks. The reader checks the stored bytes, calls [`compression.inflate`](../index.html#api/compression.inflate) for each DEFLATE payload and restores the byte order within every value. The result excludes padding at the two short edges.

```rustv playground
use std bytes;
use std compression;
use std encoding;
use std hdf5;

fn main() -> result<unit> {
    let data = compression.gunzip(encoding.decode64(text_join([
        "H4sIAAAAAAAC/+v0cHHj5ZLiYgABDg4GFgYBBmTwHwpEBFD5MPkEKM0IpTug9AommDgjWE4CKi4INR9dXUiQqyt",
        "I9X80ALPHgAVCczCMgpEIPFwdA0B0BJQPS6UnmFDVVaGlRw8K7WVkYIOYxQjja0BoJogAK1QdM5RG5zMDUz5Ipa",
        "CCPAMkCSswiHMwiNfD1XOA5ZmYIQZyMwSA+YxQA5jA8owMxRmlaWk5qVAzQO6AiKekpuUkliDEmaEhA1RbkpyRW",
        "mRsBMs3kBzIzMRcwYpwIij0oFoViAqPYD9/F0aw7VBdzKNpkxwAKu8YgUGPXt5JEtC3gR9CS6CJo2UDhpNQdVJo",
        "6REdPISqk0RTh27eb35UPro6ltEoHQWjYBSMglEwCkbBKKAJqIhLTnBgY5eQEZJ48+bN27eM/A+YZp1YGzcNLNH",
        "AxsaqsC15A7sTA58b493P96s3Q8Q5ufliEhI2sDOxsTEofGPee7wgRhAiw8vD37DEVsDIgIFBuI+JP2DXQxsAy4",
        "YGfxQQAAA="
    ], ""))?, 4116)?;
    let file = hdf5.parse(data)?;
    let words = hdf5.raw_with(file, "/z", |stream, limit| {
        compression.inflate(stream, limit)
    })?;
    print(int_text(bytes.len(words)));
    print(encoding.hex(words[..8]));
    ok(())
}
```

```text
60
000000000000003e
```

### `hdf5.raw_with`

Return dataset bytes as in [`raw`](../index.html#api/hdf5.raw). Only a DEFLATE chunk invokes the callback. Its two arguments are the raw DEFLATE stream and an exact uncompressed byte limit. Honor the limit during decompression. The reader checks the decoded length and the zlib checksum before unshuffling. It also checks any Fletcher32 trailer before decoding.

The supported filter sequence is byte shuffle, DEFLATE and Fletcher32. Any of these may be absent. The reader respects filter skip bits on individual chunks and rejects other filter pipelines. Every dataset must have all its chunks allocated. Each dataset can use up to 262,144 chunks. Each expanded chunk can occupy up to 64 MiB. All datasets together, including edge padding, must fit within 256 MiB.
