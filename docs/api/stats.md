# Summarize measurements and count values

Use a series for running statistics on finite `f64` values. Numerical operations work on native, compiled WebAssembly and [synchronous hosts](../embedded.md#scope). Byte tables require the native runtime. For many columns of [CSV byte records](csv.md), select the columns and what to track before accumulating batches. See [data processing](../data.md) for a larger example.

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

Return the middle value or the average of the two central values for an even count. The input must be nonempty and finite. Selection leaves the original list unchanged and orders negative zero before positive zero. Averaging two large values avoids overflow.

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

Create an empty running series. It retains summary state without keeping every measurement. Equality compares the stored state of the two series. Different addition orders can leave different rounding corrections even when the displayed means agree.

### `stats.add`

Return an updated series containing one additional finite observation. The original remains available. A non-finite value or overflow produces an error.

### `stats.combine`

Merge counts, ranges and running moments into a new series. Combining with an empty series preserves the other one. Count or statistical overflow returns an error.

### `stats.summary`

Return a snapshot of the running population statistics. An empty series gives `none()`. Summary equality compares the count, limits, mean, variance and standard deviation.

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

The `kind` field starts as `"empty"`. Signed decimal integers that fit in `i64` give `"integer"` and an exact sum in decimal text. A finite decimal outside that range or with a point or exponent gives `"float"`. Numeric extrema are decimal bytes. A nonnumeric field gives `"text"` and invalid UTF-8 gives `"bytes"`. In both cases the extrema use the original nonempty fields in byte order, and the numeric fields are absent. Hexadecimal notation and surrounding spaces count as text.

Empty fields contribute to `count`, `missing` and byte lengths. The `zeros` flag includes them in the mean, variance and standard deviation. Median and numeric extrema always use the nonempty numbers.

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

List byte values and their counts for a selected slot. Set `ascending` to false for most frequent first. Equal counts sort by bytes. A limit of zero returns all values. A positive limit smaller than the number of distinct values bounds the number of candidates held during ranking. Missing slots and disabled frequency tracking yield errors.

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

Accumulate finite values while retaining small contributions through cancellation. For example, the sum of `[1e200f64, 1e100f64, 1f64, -1e200f64, -1e100f64]` is one. An empty list sums to zero. A nonfinite input or a final sum that overflows produces an error. Sums and means round once to the nearest `f64`, with ties going to the even significand.

### `stats.mean`

Return the arithmetic mean of a nonempty finite sample. The mean can remain finite even when the sum exceeds the range of `f64`.

### `stats.trimmed_mean`

Sort a nonempty finite sample, remove `floor(count * fraction)` observations from **each** end and average the rest. The fraction must be at least zero and less than one half.

### `stats.weighted_mean`

Give each finite observation a finite, nonnegative weight. At least one weight must be positive. Relative weights work directly, so they need no conversion to percentages. Products and weights accumulate exactly before division. For example, the mean of `[1e308f64, -1e308f64, 3f64]` with three equal weights of `1e308f64` is one.

## Average rates and ratios

The arithmetic mean overstates growth that compounds and speeds measured over equal distances. The geometric mean averages factors that multiply together, and the harmonic mean averages rates over equal amounts of work.

```rustv
use std stats;

fn main() -> result<unit> {
    // Yearly growth of 10%, 50% and -20%.
    let growth = stats.geometric_mean([1.1f64, 1.5f64, 0.8f64])?;
    // The same distance driven at 40 km/h, then at 60 km/h.
    let speed = stats.harmonic_mean([40f64, 60f64])?;
    print(f"growth {growth:.4} per year, average speed {speed:.1} km/h");
    ok(())
}
```

```text
growth 1.0970 per year, average speed 48.0 km/h
```

### `stats.geometric_mean`

Return the nth root of the product of positive observations. The function averages logarithms, so the product never overflows. Very large or small results keep about 13 significant digits.

### `stats.harmonic_mean`

Return the count divided by the sum of reciprocals of positive observations. Reciprocals are scaled by the smallest observation, so subnormal values do not overflow.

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

## Describe the shape of a sample

Skewness measures how lopsided a sample is and kurtosis how heavy its tails are. The mode lists the most common values. Entropy measures how evenly weight spreads across categories.

```rustv
use std stats;

fn main() -> result<unit> {
    let waits = [2f64, 4f64, 4f64, 4f64, 5f64, 5f64, 7f64, 9f64];
    let common = stats.mode(waits)?;
    let skew = stats.skewness(waits)?;
    let tails = stats.kurtosis(waits)?;
    let bits = stats.entropy([1f64, 1f64, 2f64])?;
    print(f"mode {common[0]:.0} skewness {skew:.3} kurtosis {tails:.3}");
    print(f"entropy {bits:.1} bits");
    ok(())
}
```

```text
mode 4 skewness 0.818 kurtosis 0.941
entropy 1.5 bits
```

### `stats.mode`

Return every value that occurs most often, in ascending order. Values compare exactly, so `0.1 + 0.2` and `0.3` count separately. The sample must be finite and nonempty.

### `stats.skewness`

Return the adjusted Fisher–Pearson sample skewness that spreadsheet `SKEW` and pandas report. A long right tail gives a positive value. The sample needs at least three observations and must vary.

### `stats.kurtosis`

Return the sample excess kurtosis that spreadsheet `KURT` and pandas report. Normally distributed data gives about zero and heavier tails give positive values. The sample needs at least four observations and must vary.

### `stats.entropy`

Return the Shannon entropy in bits of a distribution given by nonnegative weights. The weights need not sum to one and zero weights contribute nothing, so two equal weights give one bit.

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

## Compare rankings with ties

Kendall's tau compares two rankings by counting pairs that appear in the same order in both. It is less sensitive than Spearman's correlation to a few large disagreements.

```rustv
use std stats;

fn main() -> result<unit> {
    // Two judges score five entries. The second judge ties the last two.
    let first = [1f64, 2f64, 3f64, 4f64, 5f64];
    let second = [2f64, 1f64, 3f64, 5f64, 5f64];
    let tau = stats.kendall(first, second)?;
    let rho = stats.spearman(first, second)?;
    print(f"tau {tau:.3} rho {rho:.3}");
    ok(())
}
```

```text
tau 0.738 rho 0.872
```

### `stats.kendall`

Compute Kendall's tau-b in the range from minus one to one. Tied pairs shrink the denominator, as in the default variant of SciPy and R. A merge sort counts discordant pairs in `O(n log n)` time. Both series must vary and have equal lengths.

## Use the normal distribution

Convert an observation to a z-score with `(x - mean) / stddev` to read probabilities from the standard normal distribution. Go back with `mean + stddev * z`.

```rustv
use std stats;

fn main() -> result<unit> {
    // Heights with a mean of 170 cm and a standard deviation of 8 cm.
    let z = (186f64 - 170f64) / 8f64;
    let taller = 100f64 * (1f64 - stats.normal_cdf(z));
    let cutoff = 170f64 + 8f64 * stats.normal_quantile(0.95f64)?;
    print(f"{taller:.1}% are taller than 186 cm");
    print(f"the tallest 5% start at {cutoff:.1} cm");
    print(f"density at the mean {stats.normal_pdf(0f64):.4}");
    ok(())
}
```

```text
2.3% are taller than 186 cm
the tallest 5% start at 183.2 cm
density at the mean 0.3989
```

### `stats.normal_pdf`

Return the density of the standard normal distribution at `z`.

### `stats.normal_cdf`

Return the probability that a standard normal value is at most `z`. Far tails such as `normal_cdf(-20.0)` keep about 12 significant digits down to the smallest normal `f64`, and the central range keeps about 14. Infinite `z` gives zero or one.

### `stats.normal_quantile`

Return the `z` at which `normal_cdf` reaches the given probability, using Wichura's algorithm AS 241. The probability must lie strictly between zero and one.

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

Average every consecutive window of the given width. A width of zero is an error. A width larger than the sample yields an empty list. Each result has the same rounding as calling `stats.mean` on the corresponding window.

### `stats.smooth`

Seed the level with the first reading. Each later level gives weight `alpha` to the new observation and `1 - alpha` to the previous level. Use a finite weight between zero and one, inclusive.

## Measure variation in a moving window

All moving operations use consecutive, complete windows. The first result covers the first `width` readings. Each later window advances by one reading. A positive width larger than the input gives an empty list. A zero width or a non-finite observation is an error, even when no window fits.

```rustv
use std stats;

fn main() -> result<unit> {
    let data = [4f64, 1f64, 3f64, 8f64, 7f64, 2f64];
    let windows = stats.moving_summary(data, width: 3)?;
    let second = windows[1];
    print(f"mean {second.mean:.0} low {second.minimum:.0} high {second.maximum:.0}");
    let bounds = stats.moving_bounds(data, 3)?;
    let lows = stats.moving_min(data, 2)?;
    let highs = stats.moving_max(data, 2)?;
    let span = bounds[1].1 - bounds[1].0;
    print(f"range {span:.0} first pair {lows[0]:.0} to {highs[0]:.0}");
    let pair = [1f64, 3f64];
    let variance = stats.moving_variance(pair, 2)?;
    let spread = stats.moving_stddev(pair, 2)?;
    print(f"variance {variance[0]:.0} spread {spread[0]:.0}");
    ok(())
}
```

```text
mean 4 low 1 high 8
range 7 first pair 1 to 4
variance 1 spread 1
```

### `stats.moving_summary`

Return one [summary](../api-types.md#statssummary) per window. Each snapshot has a count, minimum, maximum, mean, population variance and standard deviation. The calculation takes linear time and keeps at most one block of partial summaries. A window whose variance overflows `f64` gives an error.

### `stats.moving_variance`

Return the population variance of each window. The denominator is `width`. A single reading has variance zero.

### `stats.moving_stddev`

Return the square roots of the moving population variances. The same overflow checks apply.

### `stats.moving_bounds`

Return a `(minimum, maximum)` pair for each window. This takes linear time and works even when variance would overflow.

### `stats.moving_min`

Return the smallest value in each complete window.

### `stats.moving_max`

Return the largest value in each complete window.

## Track moving percentiles

Request several probabilities together to sort the input once. In the second window below, the ordered values are 1, 3 and 8. The upper quartile lies halfway between 3 and 8.

```rustv
use std stats;

fn main() -> result<unit> {
    let data = [4f64, 1f64, 3f64, 8f64, 7f64, 2f64];
    let quartiles = stats.moving_quantiles(data, 3, [0.25f64, 0.5f64, 0.75f64])?;
    let second = quartiles[1];
    let spread = second[2] - second[0];
    print(f"median {second[1]:.0} upper {second[2]:.1} middle half {spread:.1}");

    // For a single measure, ask for just that column.
    let median = stats.moving_median(data, 3)?;
    let upper = stats.moving_quantile(data, 3, 0.75f64)?;
    let middle_half = stats.moving_iqr(data, 3)?;
    if median[1] != second[1] || upper[1] != second[2] || middle_half[1] != spread {
        return err("inconsistent quartiles");
    }
    ok(())
}
```

```text
median 3 upper 5.5 middle half 3.5
```

### `stats.moving_quantiles`

Each output row contains all requested quantiles for that window, in the supplied order including repeats. An empty request gives one empty row per complete window. The input and probabilities must be finite. Probabilities range from zero to one inclusive. As in [`stats.quantiles`](#describe-a-distribution), the calculation interpolates between neighboring ranks at `(width - 1) * p`.

For `n` observations the initial sort takes `O(n log n)` time. Moving the window and looking up each requested rank take `O(log n)` time each. The index stores `O(n)` entries.

### `stats.moving_quantile`

Return one value per window for the given probability. Use `0` for the minimum and `1` for the maximum. For just the extremes, [`stats.moving_bounds`](#measure-variation-in-a-moving-window) takes linear time.

### `stats.moving_median`

Return the middle value of each window, interpolating halfway between the middle two for an even width.

### `stats.moving_iqr`

Return the difference between the 75th and 25th percentiles of each window. A difference too large for `f64` gives an error.
