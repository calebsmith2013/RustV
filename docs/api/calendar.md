# Work with Gregorian dates

Import `use std calendar;` for proleptic Gregorian dates from year 1 through 9999. Parse and format strict `YYYY-MM-DD` dates, inspect leap years and ISO week dates, and add or compare whole calendar days. These operations have no time zone or daylight-saving behavior; use [`std time`](time.md) for instants. The [module is written in RustV](../../core/calendar/calendar.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly.

## Parse and inspect a date

`parse_date` accepts exactly ten ASCII characters in `YYYY-MM-DD` form and validates the month and day. `weekday` numbers Monday as 1 through Sunday as 7; `iso_week` returns the ISO week-based year and week. `day_of_year` starts at 1.

```rustv
use std calendar;

fn main() -> result<unit> {
    let leap = calendar.parse_date("2024-02-29")?;
    let tomorrow = calendar.make_date(2024, 3, 1)?;
    print(calendar.format_date(tomorrow));
    let week = calendar.iso_week(leap);
    let february = option_ok_or(calendar.days_in_month(2024, 2), "February")?;
    print(calendar.format_date(leap));
    print(f"day {calendar.day_of_year(leap)}, weekday {calendar.weekday(leap)}");
    print(f"ISO week {week.0}-W{week.1:02}");
    print(f"leap year {calendar.leap_year(2024)}, February {february} days");
    print(f"year 1900 leap {calendar.leap_year(1900)}");
    ok(())
}
```

```text
2024-03-01
2024-02-29
day 60, weekday 4
ISO week 2024-W09
leap year true, February 29 days
year 1900 leap false
```

### `calendar.make_date`

`make_date(int year, int month, int day) -> result<calendar.Date>` accepts years 1 through 9999 and only dates present in the selected month.

### `calendar.parse_date`

`parse_date(text value) -> result<calendar.Date>` accepts exactly `YYYY-MM-DD` with four year digits and two each for month and day. It rejects spaces, offsets, times and impossible dates.

### `calendar.format_date`

`format_date(calendar.Date value) -> text` returns the zero-padded `YYYY-MM-DD` form.

### `calendar.leap_year`

`leap_year(int year) -> bool` applies the Gregorian rule: divisible by 4, except centuries not divisible by 400.

### `calendar.days_in_month`

`days_in_month(int year, int month) -> option<int>` returns 28, 29, 30 or 31, or `none()` for a year outside 1–9999 or a month outside 1–12.

### `calendar.day_of_year`

`day_of_year(calendar.Date value) -> int` returns 1 for January 1 and 365 or 366 for December 31.

### `calendar.weekday`

`weekday(calendar.Date value) -> int` returns the ISO weekday number: Monday 1 through Sunday 7.

### `calendar.iso_week`

`iso_week(calendar.Date value) -> (int, int)` returns `(week_year, week_number)`. The week containing January 4 is week 1; dates near New Year can belong to the previous or next ISO week-year.

## Select a weekday in a month

Use `nth_weekday` for rules such as the third Monday of February. It returns `none()` when that occurrence does not exist, such as a fifth Monday in some months. `last_weekday` always selects the final requested ISO weekday in a valid month.

```rustv
use std calendar;

fn main() -> result<unit> {
    let planning = option_ok_or(calendar.nth_weekday(2024, 2, 1, 3), "third Monday")?;
    let release = option_ok_or(calendar.last_weekday(2024, 4, 5), "last Friday")?;
    print(f"planning: {calendar.format_date(planning)}");
    print(f"release: {calendar.format_date(release)}");
    print(f"fifth Monday of February exists: {!is_none(calendar.nth_weekday(2024, 2, 1, 5))}");
    ok(())
}
```

```text
planning: 2024-02-19
release: 2024-04-26
fifth Monday of February exists: false
```

### `calendar.nth_weekday`

`nth_weekday(int year, int month, int weekday, int occurrence) -> option<calendar.Date>` finds occurrence 1 through 5 of ISO weekday 1 through 7 in a month. Invalid fields and missing occurrences return `none()`.

### `calendar.last_weekday`

`last_weekday(int year, int month, int weekday) -> option<calendar.Date>` finds the final ISO weekday 1 through 7 in a month. Invalid years, months or weekdays return `none()`.

## Parse ISO week dates

The ISO week date `YYYY-Www-D` identifies a week-based year, a week from 01 to 53 and a weekday from 1 (Monday) to 7 (Sunday). Some dates in late December belong to week 1 of the following year, and some early January dates belong to week 52 or 53 of the previous year. `parse_iso_week` rejects week 53 when that week does not exist.

```rustv
use std calendar;

fn main() -> result<unit> {
    let thursday = calendar.parse_iso_week("2015-W53-4")?;
    let sunday = calendar.from_iso_week(2020, 53, 7)?;
    print(f"{calendar.format_iso_week(thursday)} is {calendar.format_date(thursday)}");
    print(f"{calendar.format_iso_week(sunday)} is {calendar.format_date(sunday)}");
    print(f"week 53 in 2021 exists: {!is_err(calendar.from_iso_week(2021, 53, 1))}");
    ok(())
}
```

```text
2015-W53-4 is 2015-12-31
2020-W53-7 is 2021-01-03
week 53 in 2021 exists: false
```

### `calendar.from_iso_week`

`from_iso_week(int year, int week, int weekday) -> result<calendar.Date>` converts an ISO week-year, week and weekday to a date. It rejects nonexistent week 53 values and results outside years 1–9999.

### `calendar.parse_iso_week`

`parse_iso_week(text value) -> result<calendar.Date>` accepts strict `YYYY-Www-D` text, with an uppercase `W`, two week digits and one weekday digit.

### `calendar.format_iso_week`

`format_iso_week(calendar.Date value) -> text` returns the strict `YYYY-Www-D` form for a validated date.

## Add dates and compare them

`days_from_epoch` uses whole days from `1970-01-01`, including negative results before that date. `add_days` accepts a signed offset, handles leap days and year boundaries, and returns `none()` when the result is outside years 1–9999. `days_between(first, second)` is positive when `second` is later.

```rustv
use std calendar;

fn main() -> result<unit> {
    let start = calendar.parse_date("1969-12-31")?;
    let tomorrow = option_ok_or(calendar.add_days(start, 1i64), "tomorrow")?;
    let leap = option_ok_or(calendar.add_days(calendar.parse_date("2024-02-28")?, 1i64), "leap day")?;
    let epoch = option_ok_or(calendar.from_epoch_days(0i64), "epoch date")?;
    print(f"{calendar.format_date(start)} is day {calendar.days_from_epoch(start)}");
    print(f"tomorrow: {calendar.format_date(tomorrow)}");
    print(f"leap day: {calendar.format_date(leap)}");
    print(f"epoch day zero: {calendar.format_date(epoch)}");
    print(f"distance: {calendar.days_between(start, epoch)} days");
    print(f"outside supported years: {is_none(calendar.add_days(calendar.parse_date(\"0001-01-01\")?, -1i64))}");
    ok(())
}
```

```text
1969-12-31 is day -1
tomorrow: 1970-01-01
leap day: 2024-02-29
epoch day zero: 1970-01-01
distance: 1 days
outside supported years: true
```

### `calendar.days_from_epoch`

`days_from_epoch(calendar.Date value) -> i64` returns whole days since `1970-01-01`; dates before the epoch are negative.

### `calendar.from_epoch_days`

`from_epoch_days(i64 days) -> option<calendar.Date>` converts an epoch-day count, returning `none()` outside years 1–9999.

### `calendar.add_days`

`add_days(calendar.Date value, i64 offset) -> option<calendar.Date>` moves forward or backward by whole days. It returns `none()` if the result is outside the supported years.

### `calendar.days_between`

`days_between(calendar.Date first, calendar.Date second) -> i64` returns `second - first` in whole days.
