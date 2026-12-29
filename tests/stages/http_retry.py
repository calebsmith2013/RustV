# SPDX-License-Identifier: GPL-3.0-only
"""Compare the RustV retry parser to the Gregorian calendar at a fixed clock."""
from datetime import date, timedelta
from pathlib import Path
import subprocess
import tempfile

from module_examples import ROOT, STAGES, SUFFIX

HOST = r'''
fn main() {
    use std::io::{self, BufRead};
    use rustv::{rv__http_date as date, rv__retry_after as after, rv__retry_delay as delay};
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let (time, field) = line.split_once(' ').unwrap();
        assert_eq!(date(field.into()), time.parse::<u64>().ok(), "{field:?}");
    }
    let now = Some(784111687);
    assert_eq!(after("Sunday, 06-Nov-94T08:49:37 GMT".into(), now), Some(90));
    assert_eq!(after("Sun Nov  6 08:49:37 1994".into(), None), None);
    assert_eq!(after("Sun, 06 Nov 1994 08:46:37 GMT".into(), now), Some(0));
    assert_eq!(after("9223372036854775807s".into(), None), Some(i64::MAX as u64));
    assert_eq!(after("9223372036854775808".into(), now), None);
    assert_eq!(after("-1".into(), now), None);
    for code in 200..=599 {
        let transient = matches!(code, 408 | 429 | 500 | 502 | 503 | 504);
        let wait = delay(code, true, 3, now, Some("50000s".into()), None, None);
        assert_eq!(wait, (code >= 400).then_some(if transient { 21600 } else { 3 }));
        let strict = |header: &str| delay(code, false, 2, now, Some(header.into()), None, None);
        assert_eq!(strict("30"), transient.then_some(30));
        assert_eq!(strict("31"), None);
        assert_eq!(strict("12s"), None);
        assert_eq!(strict("Sun, 06 Nov 1994 08:48:07 GMT"), None);
    }
    for (remaining, reset, expected) in [
        ("0", "784111717", Some(30)), ("0", "784111718", None),
        ("0", "784111680", Some(0)), ("1", "784111690", None),
        ("0", "later", None)
    ] {
        assert_eq!(delay(403, false, 2, now, None, Some(remaining.into()), Some(reset.into())), expected);
    }
}
'''

SHORT = "Mon Tue Wed Thu Fri Sat Sun".split()
LONG = "Monday Tuesday Wednesday Thursday Friday Saturday Sunday".split()
MONTH = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split()


def dates():
    # Exercise every day of the two-digit year window, then sample through
    # year 9999. Numeric names and Python's ordinal avoid OS and locale limits.
    epoch = date(1970, 1, 1)
    century = (date(2070, 1, 1) - epoch).days
    last = (date.max - epoch).days
    for day in [*range(century), *range(century, last, 383), last]:
        stamp = epoch + timedelta(days=day)
        index = stamp.weekday()
        m = MONTH[stamp.month - 1]
        h, minute, s = day % 24, (day // 5) % 60, (day // 7) % 60
        clock = f"{h:02}:{minute:02}:{s:02}"
        at = day * 86400 + h * 3600 + minute * 60 + s
        yield f"{at} {SHORT[index]}, {stamp.day:02} {m} {stamp.year} {clock} GMT"
        yield f"{at} {SHORT[index]} {m} {stamp.day:2} {clock} {stamp.year}"
        if day < century:
            yield f"{at} {LONG[index]}, {stamp.day:02}-{m}-{stamp.year%100:02} {clock} GMT"
    for field in [
        "", "Sun, 06 Nov 1994 08:49:37 UTC", "Sat, 06 Nov 1994 08:49:37 GMT",
        "Sun, 06 Nov 1994 24:49:37 GMT", "Sun, 06 Nov 1994 08:60:37 GMT",
        "Sun, 06 Nov 1994 08:49:60 GMT", "Sunday, 6-Nov-94 08:49:37 GMT",
        "Sun Nov 6 08:49:37 1994", "Wed, 31 Dec 1969 23:59:59 GMT",
        "Mon, 29 Feb 2100 00:00:00 GMT", "Thu, 31 Apr 2025 00:00:00 GMT",
        "Mon, 01 Jan 10000 00:00:00 GMT", "Mié, 01 Ene 2025 00:00:00 GMT",
        "Wed, 00 Jan 2025 00:00:00 GMT", " " * 10000,
    ]:
        yield f"- {field}"


def main():
    with tempfile.TemporaryDirectory(dir=ROOT / "build") as tmp:
        source = Path(tmp) / "retry.rs"
        exe = source.with_name("check" + SUFFIX)
        generated = []
        for stage in STAGES:
            modules = ("time/civil_calendar", "http/http_link", "http/http_request", "http/http_date", "http/http_retry")
            subprocess.run([stage, "emit-sync", *(ROOT / f"core/{m}.rv" for m in modules),
                            "-o", source], check=True, timeout=30)
            generated.append(source.read_bytes())
        assert len(set(generated)) == 1
        source.write_bytes(generated[0] + HOST.encode())
        subprocess.run(["rustc", "--edition=2021", "-O", source, "-o", exe], check=True, timeout=120)
        data = "\n".join(dates()) + "\n"
        subprocess.run([exe], input=data, encoding="utf-8", check=True, timeout=60)
        print(len(data.splitlines()), "HTTP dates and both retry policies passed")


if __name__ == "__main__":
    main()
