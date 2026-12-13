# Summarize measurements and count values

Use a series for running statistics on finite `f64` values. For many columns of [CSV byte records](csv.md), select the columns and what to track before accumulating batches. See [data processing](../data.md) for a larger example.

## Compare mean and median

The outlier raises the mean above the median. For these four values the median is halfway between two and three. Variance and standard deviation describe the whole population.

```rustv playground
use std stats;
use std text;

fn main() -> result<unit> {
    let data = [1.0f64, 2.0f64, 3.0f64, 14.0f64];
    let summary = stats.summarize(data)?;
    print(text.decimal(summary.mean));
    print(text.decimal(stats.median(data)?));
    return ok(());
}
```

```text
5
2.5
```

Change the largest measurement from `14.0f64` to `4.0f64`. Both lines now read `2.5`. The middle pair stayed the same, so only the mean moved.

### `stats.summarize`

Compute count, minimum, maximum, mean, population variance and standard deviation for a nonempty list. The fields are `count`, `minimum`, `maximum`, `mean`, `variance` and `stddev`. Non-finite input or numerical overflow returns an error.

### `stats.median`

Return the middle value or the average of the two central values for an even count. The input must be nonempty and finite.

## Combine independent observations

Keep the result of each addition. The initial series remains empty. Merging the two branches yields three observations with a mean of three.

```rustv playground
use std stats;
use std text;

fn main() -> result<unit> {
    let empty = stats.series();
    let left = stats.add(stats.add(empty, 1.0f64)?, 3.0f64)?;
    let right = stats.add(empty, 5.0f64)?;
    let all = stats.combine(left, right)?;
    if let some(summary) = stats.summary(all) {
        print(int_text(summary.count));
        print(text.decimal(summary.mean));
    }
    return ok(());
}
```

```text
3
3
```

### `stats.series`

Create an empty running series. It retains summary state without keeping every measurement.

### `stats.add`

Return an updated series containing one additional finite observation. The original remains available. A non-finite value or overflow produces an error.

### `stats.combine`

Merge counts, ranges and running moments into a new series. Combining with an empty series preserves the other one. Count or statistical overflow returns an error.

### `stats.summary`

Return a snapshot of the running population statistics. An empty series gives `none()`.

## Merge selected columns

Select the second column for analysis in each batch. The three observations have a median of seven. A zero worker count lets the SDK choose how much parallelism to use.

```rustv
use std stats;
use std text;

fn main() -> result<unit> {
    let a = stats.table([1], false, true, true)?;
    let b = stats.table([1], false, true, true)?;
    stats.accumulate(a, [[b"Ada", b"7"], [b"Bo", b"5"]])?;
    stats.accumulate(b, [[b"Cy", b"9"]])?;
    let merged = stats.merge([a, b])?;
    for column in stats.describe(merged, 0)? {
        print(column.kind);
        if let some(value) = column.median { print(text.decimal(value)); }
    }
    return ok(());
}
```

### `stats.table`

Start a shared table for up to 65,536 zero-based column selections. The three flags count empty fields as zero in the running moments, retain numbers for medians and track frequencies, respectively. The last two options require extra memory.

### `stats.accumulate`

Add a batch of byte rows to a table in place. A row missing any selected column rejects the entire batch before adding measurements. Copies see the updates.

### `stats.merge`

Combine snapshots into a fresh table. Supply at least one table with identical column selections and options across all inputs. Repeating a handle includes its data again.

### `stats.describe`

Return summaries in selection order with `kind`, `count`, `missing`, lengths, extrema and optional numeric and frequency fields. `jobs` limits parallel work, with zero choosing automatically. Histogram-only tables and numeric overflow return errors.

## Rank frequent values

Select input column one and query slot zero, the first selection. Trimming combines `" red "` with `"red"`. Skipping empty values leaves red with a count of two as the most common value.

```rustv
use std encoding;
use std stats;

fn main() -> result<unit> {
    let colors = stats.histograms([1], true, true)?;
    stats.accumulate(colors, [[b"a", b" red "], [b"b", b"blue"],
                              [b"c", b"red"], [b"d", b""]])?;
    for item in stats.ranked(colors, 0, false, 1)? {
        print(encoding.text(item.value)?);
        print(int_text(item.count));
    }
    return ok(());
}
```

### `stats.histograms`

Create frequency-only tables for selected input columns. `trim` removes surrounding whitespace from valid UTF-8 fields. `skip_empty` suppresses empty fields after trimming.

### `stats.ranked`

List byte values and their counts for a selected slot. Set `ascending` to false for most frequent first. Equal counts sort by bytes. A limit of zero returns all values. Missing slots and disabled frequency tracking yield errors.
