# Temporary handle integration tests

[Entropy](entropy.rv) imports the same provider as the standard library's
color and random adapters. It passes slices of different lengths, including
an empty slice, and checks the byte on each side. This tests the exported
interface and slice bounds. It cannot measure the quality of randomness.

From the repository root, generate the file policy, native handles and test targets and run the test.

```sh
make build/vendor.toml temporary-sources
RUSTV_CORE_DIR="$PWD/build" CARGO_TARGET_DIR="$PWD/build/qa/temporary" cargo test --offline --locked --manifest-path stdlib/Cargo.toml -p rustv_temp --test entropy --config build/vendor.toml
```

See the [temporary handle module](../README.md) for the implementation.
