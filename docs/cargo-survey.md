# Cargo dependencies in mixed-language projects

The December 2026 survey found **180 distinct external crate names across 309 Cargo manifests in 13 repositories** that GitHub classifies primarily as another language. These projects extend the [primary-Rust survey](standard.md#port-priorities-from-the-github-survey). The counts below give each repository one vote per crate. Nixtos accounts for 249 manifests and one vote.

## SDK candidates

| Capability | Direct declarations in this sample | Proposed RustV boundary and workload |
| --- | ---: | --- |
| Command-line parsing | `clap` in 4 | A RustV command specification could cover typed options, nested subcommands, generated usage and error exit status. Who's command tree exercises nested subcommands, and Nixtos's package manager uses the derive feature. [Who CLI](https://github.com/ktheindifferent/who.io/blob/81229fbe7b98a6c059bc4721c0f9f76bd6dc845a/who-rust/crates/who-cli/src/main.rs#L15-L30) · [rpkg manifest](https://github.com/ktheindifferent/nixtos/blob/d8fa65f6e2bc3e6d3bdea582bc23488dab121845/utilities/rpkg/Cargo.toml#L8-L17) |
| Structured configuration | `toml` in 2 | Decode text into typed records and report parse errors with their location. Who loads a typed configuration. The rpkg installed-package database also requires writing nested records and arrays. [Who configuration](https://github.com/ktheindifferent/who.io/blob/81229fbe7b98a6c059bc4721c0f9f76bd6dc845a/who-rust/crates/who-core/src/config.rs#L27-L36) · [rpkg database](https://github.com/ktheindifferent/nixtos/blob/d8fa65f6e2bc3e6d3bdea582bc23488dab121845/utilities/rpkg/src/utils.rs#L79-L100) |
| Identifiers | `uuid` in 2 | Generate v4 UUIDs, parse them and expose canonical, compact and URN representations. The inference server generates a missing request ID, and the audio plugin formats its instance ID as a URN. [Request IDs](https://github.com/ktheindifferent/osf-vllm/blob/7ac9a3b1f64209500708d58d477ef1c58a10bc24/rust/src/server/src/grpc/inference.rs#L49-L56) · [Audio plugin](https://github.com/ktheindifferent/osf-deepfilternet/blob/07b3ebd9f81570e01179b980e21b382a05acd4ac/ladspa/src/lib.rs#L220-L225) |
| Temporary storage | `tempfile` in 2 | A handle should exclusively create a temporary file and define when it is removed or persisted. The boot image builder opens a named temporary partition file. The inference client uses an optional normal dependency behind its test utility feature. [Boot image builder](https://github.com/ktheindifferent/bootloader/blob/00dcddd3c39e3d7fb4b72a0eb3d94cf33632291b/src/lib.rs#L112-L120) · [Client feature](https://github.com/ktheindifferent/osf-vllm/blob/7ac9a3b1f64209500708d58d477ef1c58a10bc24/rust/src/engine-core-client/Cargo.toml#L7-L31) |
| Text matching | `regex` in 1, `fancy-regex` in 1 | Both occur in Kokoro. RustV’s compiled patterns, captures and `find_all` support ordinary matches and non-overlapping punctuation iteration. The phonemizer also uses lookaround for abbreviations, which requires a separate engine or a rewrite of those rules. The earlier primary-Rust population supplies additional direct evidence for regex in Sam and laserfiche-rs. [Kokoro manifest](https://github.com/ktheindifferent/osf-kokoro/blob/f52a24b3aced0012ba888007edafbc835686c955/Cargo.toml#L24-L35) · [Match iteration](https://github.com/ktheindifferent/osf-kokoro/blob/f52a24b3aced0012ba888007edafbc835686c955/src/g2p/phonemize_js.rs#L89-L105) · [Lookaround](https://github.com/ktheindifferent/osf-kokoro/blob/f52a24b3aced0012ba888007edafbc835686c955/src/g2p/phonemize_js.rs#L246-L261) · [Sam](https://github.com/ktheindifferent/Sam/blob/8a8102fc4e3ca829a02c6140c7f95884def9f11b/Cargo.toml#L77) · [Laserfiche](https://github.com/ktheindifferent/laserfiche-rs/blob/3d27d547a5521731ba7b61523dc885594e4e8440/Cargo.toml#L22) |

Existing SDK areas also show up frequently. Eight repositories declare `serde`, six declare `serde_json`, five declare `log`, four declare `tokio` and two declare `hound`. The Silero VAD example accepts 8 kHz or 16 kHz integer WAV input and collects 16-bit samples. That gives `std wav` a real input contract for an audio regression fixture. For an initial port, keep the ONNX inference engine in an optional SDK package so ordinary audio applications only link the WAV implementation. [Audio example](https://github.com/ktheindifferent/osf-silero-vad/blob/4f618d901ebf277ff843035b9d48d91687e65b67/examples/rust-example/src/main.rs#L5-L29)

## Method and reproduction

GitHub listed 354 repositories owned by the account. We matched their names, fork flags and primary languages to local Gitbox mirrors, searched tracked Git trees for Cargo manifests and verified the 13 selected commit IDs on GitHub. The sample covers repositories with a primary language other than Rust and a false GitHub fork flag. That flag describes repository metadata and does not establish code authorship. NoamLinux's manifests were all under its bundled research tools and were omitted. Nixtos's embedded bootloader and imported libraries were excluded. The standalone bootloader was counted once.

The inventory parses TOML at each pin, resolves inherited workspace declarations and records the original package name behind a dependency alias. It includes optional and target-specific normal dependencies, even when the default build disables the feature. Counts exclude local path dependencies, unused workspace declarations, development and build dependencies and Cargo.lock transitives. A declared dependency is evidence of a potential consumer. The linked call sites show which operations those consumers need.

Run the following from the RustV root in Bash with Python 3.11 or later. Set `mirror` to the directory containing the local repository checkouts. The JSON lists all manifest paths, commits, and the declaring manifests for each crate. The survey only reads Git objects. [Inventory tool](../tools/survey_cargo.py)

```bash
snapshots=(
  bootloader@00dcddd3c39e Lantern2048@9d53ab8e3be0
  LanternFlappyKitty@e98b594d361a LanternTicTacToe@6ea72b8b0166
  nixtos@d8fa65f6e2bc osf-deepfilternet@07b3ebd9f815
  osf-kokoro@f52a24b3aced osf-river@f3a5a5f59e16
  osf-silero-vad@4f618d901ebf osf-vllm@7ac9a3b1f642
  Scout@768db3f6cd08 Smile@5614218e7978 who.io@81229fbe7b98
)
mkdir -p build
python3 tools/survey_cargo.py --exclude nixtos/bootloader --exclude nixtos/libraries \
  "${snapshots[@]/#/$mirror/}" > build/cargo-survey-mixed.json
```
