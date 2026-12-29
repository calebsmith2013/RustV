# stats

Summarize measurements and count values. Import with `use std stats;`.

[API guide](../../docs/api/stats.md) · [module index](../../docs/api/README.md)

| Task | Start with |
| --- | --- |
| Compare mean and median | `stats.summarize`, `stats.median` |
| Combine independent observations | `stats.series`, `stats.add`, `stats.combine` |
| Merge selected columns | `stats.table`, `stats.accumulate`, `stats.merge` |
| Rank frequent values | `stats.histograms`, `stats.ranked` |
| Choose a typical value | `stats.sum`, `stats.mean`, `stats.trimmed_mean` |
| Describe a distribution | `stats.quantile`, `stats.quantiles`, `stats.iqr` |
| Scale and compare samples | `stats.centered`, `stats.sample_variance`, `stats.sample_stddev` |
| Fit a trend line | `stats.linear_fit`, `stats.predict`, `stats.rmse` |
| Track a changing signal | `stats.moving_mean`, `stats.smooth` |
| Measure variation in a moving window | `stats.moving_summary`, `stats.moving_variance`, `stats.moving_stddev` |
| Track moving percentiles | `stats.moving_quantiles`, `stats.moving_quantile`, `stats.moving_median` |
| Describe a sample or compare rankings | `stats.skewness`, `stats.kurtosis`, `stats.kendall` |
| Convert normal probabilities | `stats.normal_cdf`, `stats.normal_quantile` |

## Source files

[`stats.rv`](stats.rv) [`stats_columns.rv`](stats_columns.rv) [`stats_fields.rv`](stats_fields.rv) [`stats_series.rv`](stats_series.rv) [`stats_table.rv`](stats_table.rv) [View all sources](.)

The [SDK adapter](../../stdlib/modules/stats/README.md) links the implementation to the native runtime.

## Tests

[`stdlib.stats`](../../tests/contracts/stdlib/stats.rv) · [`stdlib.stats_inputs`](../../tests/contracts/stdlib/stats_inputs.rv) · [`stdlib.stats_series`](../../tests/contracts/stdlib/stats_series.rv)

Run from the repository root after building stage 2.

```sh
python3 tools/contracts.py stdlib.stats stdlib.stats_inputs stdlib.stats_series --stage 2
```
