# Summarize large streams

Import `use std sketch;` to answer questions about more values than fit in memory. A Bloom filter tests membership, a Count-Min sketch estimates how often each value occurred and HyperLogLog counts distinct values. Each sketch has a fixed size chosen up front and trades a bounded error for that size. The [module is written in RustV](../../core/sketch/sketch.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly.

Updates return the changed sketch. In native and compiled web programs, `filter = sketch.bloom_add(filter, value);` can reuse the storage of an unshared sketch when every other argument is a local or literal. Bind a formatted or computed value to a local first, otherwise each update copies the whole sketch. A copy saved earlier keeps its own contents.

## Skip values already seen

`bloom(capacity, error_rate)` sizes a filter so that after `capacity` values, a value never added is reported present with probability `error_rate`. Present values are always found. `bloom_error` predicts the current false-positive rate from the bits already set, and `bloom_count` estimates how many distinct values were added. Filters with the same capacity and rate combine with `bloom_union`.

```rustv
use std sketch;

fn main() -> result<unit> {
    let mut seen = sketch.bloom(1000, 0.01f64)?;
    for i in 0..1000 {
        let url = f"https://example.com/page/{i}";
        seen = sketch.bloom_add(seen, url);
    }
    print(f"{sketch.bloom_has(seen, \"https://example.com/page/42\")}");
    let mut wrong = 0;
    for i in 0..10000 {
        if sketch.bloom_has(seen, f"https://example.org/{i}") { wrong += 1; }
    }
    print(f"{wrong} false positives in 10000");
    let (bits, probes) = sketch.bloom_size(seen);
    print(f"{bits} bits, {probes} probes");
    print(f"{sketch.bloom_error(seen):.4} {sketch.bloom_count(seen):.0}");
    let mut other = sketch.bloom(1000, 0.01f64)?;
    other = sketch.bloom_add(other, "https://example.net/");
    let both = sketch.bloom_union(seen, other)?;
    print(f"{sketch.bloom_has(both, \"https://example.net/\")}");
    ok(())
}
```

```text
true
102 false positives in 10000
9600 bits, 7 probes
0.0104 1010
true
```

### `sketch.bloom`

`bloom(int capacity, f64 error_rate) -> result<sketch.Bloom>` uses `ceil(-capacity * ln(error_rate) / ln(2)²)` bits, rounded up to a multiple of 64 with a minimum of 64, and `round(bits / capacity * ln(2))` hash probes, between 1 and 32. It rejects a zero capacity, a rate outside (0, 1) and filters larger than 2³² bits.

### `sketch.bloom_add`

`bloom_add(sketch.Bloom filter, text value) -> sketch.Bloom` sets the value's probe bits. Adding a value again leaves the filter unchanged.

### `sketch.bloom_has`

`bloom_has(sketch.Bloom filter, text value) -> bool` is true for every added value and, with the predicted probability, for others.

### `sketch.bloom_union`

`bloom_union(sketch.Bloom first, sketch.Bloom second) -> result<sketch.Bloom>` holds every value of both filters and equals a filter built from both inputs. It fails unless both have the same size and probe count.

### `sketch.bloom_count`

`bloom_count(sketch.Bloom filter) -> f64` is `-bits / probes * ln(1 - set / bits)`, the Swamidass–Baldi estimate of distinct values added. It is infinite once every bit is set.

### `sketch.bloom_error`

`bloom_error(sketch.Bloom filter) -> f64` is `(set / bits)^probes`, the chance that a value never added is reported present.

### `sketch.bloom_size`

`bloom_size(sketch.Bloom filter) -> (int, int)` returns the number of bits and hash probes.

## Find frequent values

`count_min(epsilon, delta)` keeps `ceil(e / epsilon)` counters in each of `ceil(ln(1 / delta))` rows. Estimates never fall below the count up to integer saturation. Under the usual assumption of independent uniform row hashes, the probability of exceeding the true count by more than `epsilon` times the total is at most `delta`. The implementation mixes each row number into a stable hash. Treat these parameters as statistical targets. Sketches of the same shape merge by adding counters, so separate workers can count parts of a stream.

```rustv
use std sketch;

fn main() -> result<unit> {
    let words = ["the", "cat", "sat", "on", "the", "mat", "and", "the", "cat", "slept"];
    let mut morning = sketch.count_min(0.01f64, 0.01f64)?;
    let mut evening = sketch.count_min(0.01f64, 0.01f64)?;
    for i, word in words {
        if i < 5 { morning = sketch.count_min_add(morning, word, 1); }
        else { evening = sketch.count_min_add(evening, word, 1); }
    }
    let day = sketch.count_min_merge(morning, evening)?;
    for word in ["the", "cat", "mat", "dog"] {
        print(f"{word} {sketch.count_min_get(day, word)}");
    }
    print(f"total {sketch.count_min_total(day)}");
    ok(())
}
```

```text
the 3
cat 2
mat 1
dog 0
total 10
```

### `sketch.count_min`

`count_min(f64 epsilon, f64 delta) -> result<sketch.CountMin>` rejects values outside (0, 1) and sketches with more than 2²⁴ counters.

### `sketch.count_min_add`

`count_min_add(sketch.CountMin sketch, text value, int count) -> sketch.CountMin` adds `count` to one counter per row. Counters saturate at the largest `int`.

### `sketch.count_min_get`

`count_min_get(sketch.CountMin sketch, text value) -> int` returns the smallest of the value's counters.

### `sketch.count_min_total`

`count_min_total(sketch.CountMin sketch) -> int` returns the sum of all added counts.

### `sketch.count_min_merge`

`count_min_merge(sketch.CountMin first, sketch.CountMin second) -> result<sketch.CountMin>` equals a sketch that received both streams. It fails unless both have the same width and depth.

## Count distinct visitors

`hyperloglog(precision)` keeps `2^precision` small registers. The relative standard error is about `1.04 / sqrt(2^precision)`, so precision 14 uses 16384 registers for an error near 0.8%. Small sets are counted almost exactly. Repeated values do not change the sketch, and merging sketches gives the count of their union.

```rustv
use std sketch;

fn main() -> result<unit> {
    let mut monday = sketch.hyperloglog(14)?;
    let mut tuesday = sketch.hyperloglog(14)?;
    for i in 0..50000 {
        let visitor = f"user-{i % 20000}";
        monday = sketch.hyperloglog_add(monday, visitor);
    }
    for i in 10000..40000 {
        let visitor = f"user-{i}";
        tuesday = sketch.hyperloglog_add(tuesday, visitor);
    }
    let week = sketch.hyperloglog_merge(monday, tuesday)?;
    print(f"monday {sketch.hyperloglog_count(monday)}");
    print(f"tuesday {sketch.hyperloglog_count(tuesday)}");
    print(f"either {sketch.hyperloglog_count(week)}");
    ok(())
}
```

```text
monday 19952
tuesday 30050
either 39958
```

### `sketch.hyperloglog`

`hyperloglog(int precision) -> result<sketch.HyperLogLog>` accepts precision 4 to 18.

### `sketch.hyperloglog_add`

`hyperloglog_add(sketch.HyperLogLog sketch, text value) -> sketch.HyperLogLog` uses the first `precision` bits of the value's hash to choose a register. The register keeps the largest position of the first set bit seen in the remaining bits.

### `sketch.hyperloglog_count`

`hyperloglog_count(sketch.HyperLogLog sketch) -> int` uses [Ertl's improved estimator](https://arxiv.org/abs/1702.01284), which needs no bias tables or range corrections. An empty sketch counts zero.

### `sketch.hyperloglog_merge`

`hyperloglog_merge(sketch.HyperLogLog first, sketch.HyperLogLog second) -> result<sketch.HyperLogLog>` keeps the larger of each register pair. It fails unless both have the same precision.

## Hash text the same way everywhere

All sketches use `hash(value, 0)`: 64-bit FNV-1a over the UTF-8 bytes followed by the MurmurHash3 finalizer. The seed changes the starting state, which gives independent hashes for other uses such as sharding. Results are identical on every target and in every run.

```rustv
use std sketch;

fn main() {
    print(f"{sketch.hash(\"foobar\", 0)}");
    print(f"{sketch.hash(\"foobar\", 1)}");
    let shards = 8;
    for user in ["ada", "grace", "edsger"] {
        print(f"{user} -> shard {sketch.hash(user, 42) % shards}");
    }
}
```

```text
3180132088784447275
17397918411789343729
ada -> shard 4
grace -> shard 2
edsger -> shard 5
```

### `sketch.hash`

`hash(text value, int seed) -> int` starts FNV-1a from the standard offset basis XOR the mixed seed, so seed 0 finishes the standard FNV-1a hash with the MurmurHash3 `fmix64` finalizer.
