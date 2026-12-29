# Schedule recurring jobs

Import `use std cron;` to read five-field cron expressions and find when they next run. Times are Unix milliseconds in UTC, like [`std time`](time.md), so `cron.next(schedule, time.unix_ms()?)` gives the next run from now. The [module is written in RustV](../../core/cron/cron.rv) and also works in [synchronous modules](../embedded.md#scope) and compiled WebAssembly.

## List the next runs

An expression has minute, hour, day-of-month, month and day-of-week fields separated by spaces or tabs. Each field is `*`, a value, a range `a-b`, or a comma-separated list of these. Add `/step` to `*` or a range to take every step-th value; `a/step` runs from `a` to the field's maximum. Months accept `jan` to `dec` and days of the week `sun` to `sat` in any letter case. Sunday is both 0 and 7. `@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight` and `@hourly` stand for the usual expressions.

```rustv
use std cron;
use std time;

fn main() -> result<unit> {
    let start = time.parse_rfc3339("2024-02-27T10:00:00Z")?;
    let backups = cron.parse("30 2 * * *")?;
    let reports = cron.parse("0 9-17/4 * * mon-fri")?;
    let first = option_ok_or(cron.next(reports, start), "no report")?;
    print("next report " + time.format_rfc3339(first)?);
    for run in cron.upcoming(backups, start, 3) { print(f"backup {time.format_rfc3339(run)?}"); }
    for run in cron.upcoming(reports, start, 4) { print(f"report {time.format_rfc3339(run)?}"); }
    print(f"{is_err(cron.parse(\"61 * * * *\"))}");
    ok(())
}
```

```text
next report 2024-02-27T13:00:00.000Z
backup 2024-02-28T02:30:00.000Z
backup 2024-02-29T02:30:00.000Z
backup 2024-03-01T02:30:00.000Z
report 2024-02-27T13:00:00.000Z
report 2024-02-27T17:00:00.000Z
report 2024-02-28T09:00:00.000Z
report 2024-02-28T13:00:00.000Z
true
```

### `cron.parse`

`parse(text expression) -> result<cron.Schedule>` rejects a wrong number of fields, values outside minute 0–59, hour 0–23, day 1–31, month 1–12 and weekday 0–7, ranges that run backwards, a zero step, unknown names and `@reboot`, which has no time.

The returned `cron.Schedule` stores the allowed values in each field and records whether each day field starts with `*`. Spellings of the same fields, such as `mon-fri` and `1-5` or `@daily` and `0 0 * * *`, compare equal.

### `cron.next`

`next(cron.Schedule schedule, int after) -> option<int>` returns the start of the first matching minute strictly after `after`. The Gregorian calendar repeats every 400 years, so a schedule that matches nothing in that span, such as `0 0 30 2 *`, returns `none()`. So does a time after the last minute of 9999.

### `cron.upcoming`

`upcoming(cron.Schedule schedule, int after, int count) -> list<int>` returns up to `count` successive results of `next`.

## Combine day rules

Cron follows the Vixie rule for the two day fields. If either field starts with `*`, a day must satisfy both. If both are restricted, either one is enough, so `0 9 13 * 5` runs on the 13th of each month and on every Friday. A step such as `*/13` still starts with `*`, so `0 9 */13 * 5` runs only on Fridays that fall on the 1st, 14th or 27th. To run at a fixed local offset, add the offset to the UTC timestamp before calling `next` and subtract it from the result. Daylight saving changes are not handled.

```rustv
use std cron;
use std time;

fn main() -> result<unit> {
    let start = time.parse_rfc3339("2024-10-01T00:00:00Z")?;
    let either = cron.parse("0 9 13 * 5")?;
    let both = cron.parse("0 9 */13 * 5")?;
    for run in cron.upcoming(either, start, 4) { print(f"either {time.format_rfc3339(run)?}"); }
    for run in cron.upcoming(both, start, 2) { print(f"both {time.format_rfc3339(run)?}"); }
    let sunday = time.parse_rfc3339("2024-10-13T09:00:30Z")?;
    print(f"13 October: either {cron.matches(either, sunday)}, both {cron.matches(both, sunday)}");
    let offset = 2 * 3600000;
    let local = option_ok_or(cron.next(cron.parse("0 9 * * *")?, start + offset), "no time")?;
    print(f"09:00 at UTC+2 is {time.format_rfc3339(local - offset)?}");
    ok(())
}
```

```text
either 2024-10-04T09:00:00.000Z
either 2024-10-11T09:00:00.000Z
either 2024-10-13T09:00:00.000Z
either 2024-10-18T09:00:00.000Z
both 2024-11-01T09:00:00.000Z
both 2024-12-27T09:00:00.000Z
13 October: either true, both false
09:00 at UTC+2 is 2024-10-01T07:00:00.000Z
```

### `cron.matches`

`matches(cron.Schedule schedule, int time) -> bool` tests the minute that contains `time`.
