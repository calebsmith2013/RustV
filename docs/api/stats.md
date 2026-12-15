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

## Choose a typical value

A single outlier pulls the arithmetic mean up to eight. Trimming the lowest and highest fifth leaves two, three and four. Weights give individual observations different influence. These numeric calls work in native programs and compiled WebAssembly. The byte-table operations above require the native SDK.

```rustv
use std stats;

fn main() -> result<unit> {
    let data = [3f64, 1f64, 4f64, 2f64, 30f64];
    let total = stats.sum(data)?;
    let average = stats.mean(data)?;
    let middle = stats.trimmed_mean(data, 0.2f64)?;
    let weighted = stats.weighted_mean([1f64, 4f64], [2f64, 1f64])?;
    print(f"sum {total:.0} mean {average:.0} trimmed {middle:.0} weighted {weighted:.0}");
    ok(())
}
```

### `stats.sum`

Accumulate finite values with compensation to retain small contributions. An empty list sums to zero. Overflow produces an error.

### `stats.mean`

Return the arithmetic mean of a nonempty finite sample. If the sum overflows, this call retries with scaled observations.

### `stats.trimmed_mean`

Sort a nonempty finite sample, remove `floor(count * fraction)` observations from **each** end and average the rest. The fraction must be at least zero and less than one half.

### `stats.weighted_mean`

Give each finite observation a finite, nonnegative weight. At least one weight must be positive. Relative weights work directly, so they need no conversion to percentages.

## Describe a distribution

Quantiles use probabilities between zero and one. Request several together to sort the observations once. Histogram cut points belong to the bin on their right.

```rustv
use std stats;

fn main() -> result<unit> {
    let data = [3f64, 1f64, 4f64, 2f64, 30f64];
    let q = stats.quantiles(data, [0.1f64, 0.9f64])?;
    let middle = stats.quantile(data, 0.5f64)?;
    let spread = stats.iqr(data)?;
    let deviation = stats.mad(data)?;
    let order = stats.ranks([3f64, 1f64, 3f64])?;
    let counts = stats.histogram(data, [3f64, 5f64])?;
    print(f"p90 {q[1]:.1} median {middle:.0} iqr {spread:.0} mad {deviation:.0}");
    print(f"rank {order[0]:.1} counts {counts[0]} {counts[1]} {counts[2]}");
    ok(())
}
```

### `stats.quantile`

Interpolate between neighboring sorted values at the zero-based position `probability * (count - 1)`. Use a nonempty finite sample. The endpoints select the minimum and maximum.

### `stats.quantiles`

Compute several quantiles in the order requested, preserving repeated probabilities and leaving the input lists unchanged. Invalid probabilities produce an error.

### `stats.iqr`

Measure the width between the 25th and 75th percentiles using the same interpolation as `stats.quantile`.

### `stats.mad`

Compute the median absolute deviation from the median without a scaling factor. This measure of spread resists extreme outliers.

### `stats.ranks`

Return one-based ranks in input order. Ties receive the average of the positions they occupy. An empty sample produces an empty list.

### `stats.histogram`

Count finite observations in `list_len(cuts) + 1` bins using strictly increasing finite cuts. With cuts at three and five the bins contain values below three, from three up to five, and at least five.

## Scale and compare samples

Sample variance, covariance and standard deviation use `count - 1` as the denominator and need at least two observations. Pass paired samples in the same order. A negative correlation means high values in one series tend to occur with low values in the other.

```rustv
use std stats;

fn main() -> result<unit> {
    let x = [1f64, 2f64, 3f64];
    let y = [7f64, 5f64, 3f64];
    let (offsets, scale) = stats.centered(x)?;
    let variance = stats.sample_variance(x)?;
    let spread = stats.sample_stddev(y)?;
    let z = stats.standardize(x)?;
    let cov = stats.covariance(x, y)?;
    let r = stats.correlation(x, y)?;
    let ranked = stats.spearman(x, y)?;
    if offsets[1] * scale != 0f64 { return err("middle observation moved"); }
    print(f"variance {variance:.0} spread {spread:.0} z {z[2]:.0}");
    print(f"covariance {cov:.0} r {r:.0} ranks {ranked:.0}");
    ok(())
}
```

### `stats.centered`

Return a list of scaled offsets and a common multiplier. Multiply each offset by this scale to recover the deviation from the mean. The representation lets you compute ratios without squaring large numbers. The sample must be finite and nonempty.

### `stats.sample_variance`

Return the sample variance. For a complete population, use the `variance` field of `stats.summarize`.

### `stats.sample_stddev`

Return the sample standard deviation in the original units. Scaling before squaring also handles samples whose variance would be too large for `f64`.

### `stats.standardize`

Convert each observation to its z-score using the sample standard deviation. A constant sample has no defined z-scores.

### `stats.covariance`

Estimate sample covariance from two equally long lists. A constant series gives zero covariance.

### `stats.correlation`

Compute Pearson's linear correlation in the range from minus one to one. Both series must vary and have equal lengths.

### `stats.spearman`

Compute Pearson correlation on the average ranks of both series. This measures a monotone relationship even when it curves. The same restrictions on lengths and constant values apply.

## Fit a trend line

A straight line predicts the response for a new input. Compare the fitted line with a model whose coefficients you already know. For multiple predictors, use [matrix least squares](matrix.md#fit-an-overdetermined-system).

```rustv
use std stats;

fn main() -> result<unit> {
    let x = [1f64, 2f64, 3f64];
    let y = [7f64, 5f64, 3f64];
    let model = stats.linear_fit(x, y)?;
    let earlier = stats.Line(9f64, -2f64, none());
    let expected = [for value in x { stats.predict(earlier, value)? }];
    let error = stats.rmse(y, expected)?;
    let next = stats.predict(model, 4f64)?;
    print(f"slope {model.slope:.0} predicted {next:.0} error {error:.0}");
    ok(())
}
```

### `stats.Line`

Construct a [line](../api-types.md#statsline) from an intercept, a slope and an optional coefficient of determination. Use `none()` when the fit statistic is unknown.

### `stats.linear_fit`

Fit an ordinary least-squares line with an intercept. Supply at least two finite pairs with varying predictors. A constant response returns a horizontal line with `r_squared` set to `none()`.

### `stats.predict`

Evaluate `intercept + slope * x`. A non-finite result produces an error.

### `stats.rmse`

Return the root mean square error of paired observations and predictions. Both lists need the same nonzero length and finite differences.

## Track a changing signal

A moving mean weights each value in a full window equally. Exponential smoothing emits one value per observation, giving the newest reading a fixed share.

```rustv
use std stats;

fn main() -> result<unit> {
    let data = [2f64, 4f64, 9f64];
    let windows = stats.moving_mean(data, 2)?;
    let levels = stats.smooth(data, 0.5f64)?;
    print(f"window {windows[1]:.1} smoothed {levels[2]:.0}");
    ok(())
}
```

### `stats.moving_mean`

Average every consecutive window of the given width. A width of zero is an error. A width larger than the sample yields an empty list.

### `stats.smooth`

Seed the level with the first reading. Each later level gives weight `alpha` to the new observation and `1 - alpha` to the previous level. Use a finite weight between zero and one, inclusive.
