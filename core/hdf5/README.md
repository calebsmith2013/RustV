# hdf5

Read numeric datasets from a classic HDF5 byte buffer with `use std hdf5;`.

[API and example](../../docs/api/hdf5.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Inspect paths, dimensions and types | `parse`, `entries`, `stat` |
| Read a numeric dataset | `raw`, `read_f32`, `read_f64` |
| Read compressed chunks | `raw_with`, `compression.inflate` |
| Read a group or dataset label | `string_attribute` |
