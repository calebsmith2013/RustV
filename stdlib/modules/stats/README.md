# Summarize series and tables

[The statistics adapter](adapter.rv) combines [the RustV sample operations](../../../core/stats/README.md) with [population summaries](population.rv). Native programs, compiled web apps and the Playground share [the series bridge](series.rv). It passes the same list allocation to the rolling statistics routines.

Native programs can also use [the table bridge](table.rv). It keeps one slot per selected column. Describing a table takes a snapshot before scheduling workers, so later updates cannot change an in-progress result. Only opt-in tracking retains samples or distinct field counts.

See [the API guide](../../../docs/api/stats.md), [series trials](../../../tests/contracts/stdlib/stats_series.rv) and [table trials](../../../tests/contracts/stdlib/stats_columns.rv).
