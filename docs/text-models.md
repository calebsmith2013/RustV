# Build text models

Text prediction starts with a mapping from bytes to numbers. A [byte pair tokenizer](api/tokenizer.md) learns common pieces from representative samples. A model uses the resulting IDs to look up rows in a trainable matrix. Keep your training vocabulary with your weights. Rebuilding the vocabulary on the text you want to predict can change what a row means.

## Search a local guide

The [guide example](../examples/ai/guide_search.rv) turns a short description
into eight word counts. These counts give each place a direction you can
compare with a query. Start with a snapshot, then open it from a fresh process.

```sh
rustv build examples/ai/guide_search.rv -o guide
./guide export trails.safetensors
./guide search trails.safetensors "forest trail"
./guide search trails.safetensors "forest trail" walks
```

Export replaces the named output. Searching with the collection `walks`
excludes the matching museum visit. The results are ordered by cosine.

```text
walks/cedar 0.816
walks/falls 0.408
walks/pier 0.000
```

Try `"train coast"` in `visits`. The demo lowercases words, splits on
whitespace and ignores unknown terms. A query with no known term has
no direction, so the program reports the vocabulary. The file stores
vectors and keys. The program supplies the meaning of each component.

To search learned embeddings, use the same encoder, feature order and
preprocessing for both documents and queries. Rebuild the index when
you change the encoder. Equal widths alone cannot identify a model.
See [how to update individual rows](api/tensor.md#search-local-embeddings)
and [how to inspect the snapshot](api/safetensors.md#save-a-vector-index).

## Convert a file to token IDs

The [tokens program](../examples/ai/tokens.rv) writes one unsigned little-endian 16-bit ID per token. The data file has no header. Keep the vocabulary beside it. This representation makes it easy to read a batch of IDs by index. It can be larger than the input.

```sh
make compiler
build/rustv1 build examples/ai/tokens.rv -o build/tokens
build/tokens train 320 examples/ai/tokens.rv build/vocab.rvbpe
build/tokens encode build/vocab.rvbpe examples/ai/tokens.rv build/input.ids
build/tokens decode build/vocab.rvbpe build/input.ids build/copy.rv
cmp examples/ai/tokens.rv build/copy.rv
```

The trainer treats the file as one sample and requires two occurrences of a pair. Encoding and training read regular files up to 1 MiB. Decoding accepts up to 2 MiB of IDs. The program checks the complete result before replacing the output file.

## Prepare a batch

Split training and evaluation data before learning any merges. For a next-token task, move every label one position to the right in the original sequence. Two examples of three IDs give a `[2,3]` input tensor and a `[2,3]` label tensor. Keep document boundaries separate. Padding will count toward the loss unless you explicitly select which positions to score.

```rustv playground id=token-batch
use std tokenizer as tok;
use std tensor as t;

fn main() -> result<unit> {
    let v = tok.train([b"abab",b"abcd"],257,2)?;
    let first = tok.encode(v,b"abcde")?;
    let second = tok.encode(v,b"abced")?;
    let mut inputs = first[..3];
    let mut targets = first[1..];
    list_extend(inputs,second[..3]);
    list_extend(targets,second[1..]);
    let x = t.indices([2,3],inputs)?;
    let y = t.indices([2,3],targets)?;
    let table = t.filled([tok.size(v),4],0f64)?;
    let features = t.embedding(table,x)?;
    print(f"{t.size(features)} features for {t.size(y)} predictions");
    ok(())
}
```

```text
24 features for 6 predictions
```

The first token covers the bytes `ab`. The other three tokens of each sample are single bytes. The zero-filled table illustrates the shape, with four features for each of the six input positions. Start with varied rows when training a model.

## Predict a class

Give [`autodiff.embedding`](api/autodiff.md#train-on-token-ids) a learned table and the ID input. With raw scores shaped `[batch, steps, vocabulary]`, use `autodiff.sparse_cross_entropy` and the shifted labels. This avoids a separate array of class probabilities per target. Run the graph to record the loss, call `autodiff.gradients` and pass the derivatives to [Adam](api/autodiff.md#fit-one-weight-and-resume).

For prediction, stop at the scores. [`tensor.top_k`](api/tensor.md#rank-and-sample-classes) lists alternatives in order. Feed [sampled IDs](api/tensor.md#rank-and-sample-classes) to a [streaming decoder](api/tokenizer.md#decode-one-token-at-a-time). A partial UTF-8 character is normal between steps. An impossible prefix or an unfinished final character is an error. Use byte decoding when arbitrary binary output is allowed.

## Try a trained model

[Flagwatch](../examples/ai/flag_lab.rv) asks a small [transformer](api/transformer.md) to remember two station flags. Run this from the checkout after `make compiler`. The SDK also ships the example sources and weights.

```sh
build/rustv1 run examples/ai/flags.rv examples/ai/ask_flags.rv -- pine red reed blue '?' pine
build/rustv1 run examples/ai/flags.rv examples/ai/ask_flags.rv -- pine red reed blue '?' reed
```

The first question asks about pine, the second about reed. The same weights give red about 99.37% of the probability in the first case and blue about 99.45% in the second. The four printed probabilities need not add up to 100%. The model can also assign probability to a station or to the question mark.

With the [Lantern SDK](lantern.md#build-the-development-sdk), change the assignments by clicking the stations and flags. Click a question or press Space to switch stations. Press M twice to try both mistakes in the held-out set. R resets the display.

```sh
build/lantern-local/rustv1 run examples/ai/flags.rv examples/ai/flag_lab.rv
build/lantern-local/rustv1 web --replay examples/ai/flag_lab.json examples/ai/flags.rv examples/ai/flag_lab.rv -o build/flagwatch.html
```

![Two signal houses and the model’s probabilities for four possible flags](assets/flag-lab.png)

The [dictionary](../examples/ai/flags.rv) learns one token per word including its leading space. Each of those eleven pieces gets a dense ID. The graphical controls produce these IDs directly. Both interfaces send the six IDs to the same cached decoder and score the next word over all eleven possibilities. Flagwatch [checks the model directory](api/transformer.md#save-and-load-weights) before it starts. It reads three matrices per frame and then processes one token per frame. Edits reuse the longest unchanged prefix. Switching the question alone reuses the first five tokens.

## Train and check Flagwatch

The [sample generator](../examples/ai/flag_samples.rv) assigns different flags to two distinct stations. There are 15 station pairs and 12 possible assignments per pair. Keep both orders and both questions for each assignment together when splitting the data. That gives 432 training questions, 144 validation questions and 144 held-out questions.

```sh
build/rustv1 build -O examples/ai/flags.rv examples/ai/flag_samples.rv examples/ai/learn_flags.rv -o build/learn_flags
build/learn_flags build/flags.safetensors
build/rustv1 test examples/ai/flags.rv examples/ai/flag_samples.rv examples/ai/flags_test.rv
```

The [trainer](../examples/ai/learn_flags.rv) starts from a fixed seed. It uses three blocks, two heads per block, a width of 16 and a feed-forward width of 32. It scores the sixth position and compares that prediction to the correct flag. It takes 300 Adam steps with 32 examples each, saves the optimizer at step 150 in memory and restores it before continuing. An optional output path writes the final model in F32. The sample applications embed the copy in `examples/ai` at build time.

The included model answers 142 of 144 held-out questions correctly after reloading. Try `ash jade dune gold ? dune`. The correct answer is gold, but the model assigns over 98% to jade. Replace jade with blue and it gives blue over 97%. These are results on a fixed, tiny task. A high score can accompany a wrong answer even with a vocabulary of eleven words.

## Change the answer rule

[Tune Flags](../examples/ai/tune_flags.rv) keeps the same questions but
teaches Flagwatch to give the **next** color in a cycle. Red becomes
gold, gold becomes jade, jade becomes blue and blue becomes red. For
`pine red reed blue ? pine` the new answer is gold.

```sh
build/rustv1 build examples/ai/flags.rv examples/ai/flag_samples.rv examples/ai/tune_flags.rv -o build/tune_flags
build/tune_flags build/next-flag.safetensors
```

The [adapter](api/transformer.md#fine-tune-a-decoder) changes the output
projection using just 108 trainable values. A rank of four needs a
16-by-4 matrix and a 4-by-11 matrix. Their scaled product adjusts the
scores while the 6,608 original parameters stay fixed. The example uses
48 batches of 16 training questions. At step 24 it restores both matrices,
the optimizer moments and the step number. It also uses the step to
reproduce the next batch.

On the 144 held-out questions with the new rule, the supplied model
answered one correctly before training and 142 after reloading the
896-byte F32 delta. The 28,120-byte base stays separate. The example
computes its identifier from the original file bytes, verifies the
merged and separate scores, then writes the delta if a path was supplied.
Keep the base file if you plan to use the delta again.

To continue training, save `transformer.checkpoint_adapter` instead.
A weights-only delta starts a fresh Adam optimizer. To deploy with
a single model file, call `transformer.merge_adapter` followed by
`transformer.encode`. You can also quantize the merged model.

## Compare weight formats

[Compact Flags](../examples/ai/compact_flags.rv) packs a trained model, saves it in memory, checks the reloaded weights and scores every held-out question. Run it without arguments to compare four and eight bits with 16 weights per scale.

```sh
build/rustv1 run examples/ai/flags.rv examples/ai/flag_samples.rv examples/ai/compact_flags.rv
```

To keep a checkpoint, give the bit width, the maximum group size and a destination. Use `--packed` with the [question tool](../examples/ai/ask_flags.rv) to run from that file.

```sh
build/rustv1 run examples/ai/flags.rv examples/ai/flag_samples.rv examples/ai/compact_flags.rv -- 4 8 build/flags-q4.safetensors
build/rustv1 run examples/ai/flags.rv examples/ai/ask_flags.rv -- --packed build/flags-q4.safetensors pine red reed blue '?' reed
```

These measurements use the supplied 6,608-parameter model and all 144 held-out questions. File sizes include the SafeTensors directory, metadata and scales. Agreement counts identical top choices, even when both models are wrong.

| Format | Group width | File bytes | Correct | Agreement with F32 |
| --- | ---: | ---: | ---: | ---: |
| F32 | — | 28,120 | 142 | 144 |
| 8 bits | 4 | 16,656 | 142 | 144 |
| 8 bits | 8 | 13,328 | 142 | 144 |
| 8 bits | 16 | 11,668 | 142 | 144 |
| 8 bits | 32 | 11,468 | 142 | 144 |
| 4 bits | 4 | 13,312 | 142 | 144 |
| 4 bits | 8 | 10,008 | 142 | 144 |
| 4 bits | 16 | 8,340 | 141 | 142 |
| 4 bits | 32 | 8,148 | 142 | 143 |

A match on the top choice can hide a change in confidence. For example, at four bits and group width eight, all top choices match but the largest absolute logit difference is about 1.64. The eight-bit version at group width 16 brings that difference below 0.068. Choose settings using a separate validation set for your own model. These numbers measure storage and prediction changes on one fixture. They do not predict latency or peak memory.

The [compressed decoder](api/transformer.md#run-a-compressed-decoder) uses ordinary floating-point attention and cache operations. Keep the dense weights and training state if you plan to resume learning.
