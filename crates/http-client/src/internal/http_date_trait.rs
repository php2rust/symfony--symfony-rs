//! Port of Symfony\Component\HttpClient\Internal\HttpDateTrait.php: HTTP
//! dates parsed the way RFC 9110 defines them.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/http-client Internal/HttpDateTrait.php

use std::sync::LazyLock;

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::regex::Pcre;

type Format = LazyLock<Option<Pcre>>;

/// `Sun, 06 Nov 1994 08:49:37 GMT`: weekday, day, month, year, time.
static IMF_FIXDATE: Format = LazyLock::new(|| {
    Pcre::new(br"/^([a-z]{3}), (\d\d) ([a-z]{3}) (\d{4}) (\d\d:\d\d:\d\d) (?:GMT|UTC|\+0000)$/i")
        .ok()
});

/// `Sunday, 06-Nov-94 08:49:37 GMT`: weekday, day, month, year, time.
static RFC_850: Format = LazyLock::new(|| {
    Pcre::new(br"/^([a-z]{6,9}), (\d\d)-([a-z]{3})-(\d\d) (\d\d:\d\d:\d\d) (?:GMT|UTC|\+0000)$/i")
        .ok()
});

/// `Sun Nov  6 08:49:37 1994`: weekday, month, day, time, year.
static ASCTIME: Format = LazyLock::new(|| {
    Pcre::new(br"/^([a-z]{3}) ([a-z]{3}) ([ \d]\d) (\d\d:\d\d:\d\d) (\d{4})$/i").ok()
});

/// The five groups of `format` in `date`.
fn groups(format: &'static Format, date: &[u8]) -> Option<[String; 5]> {
    let captures = format.as_ref()?.captures_from(date, 0).ok()??;
    let group = |i: usize| {
        let (start, end) = captures.get(i).copied().flatten()?;
        Some(String::from_utf8_lossy(&date[start..end]).into_owned())
    };
    Some([group(1)?, group(2)?, group(3)?, group(4)?, group(5)?])
}

/// `parseHttpDate($date)`: an HTTP-date in one of the three formats of RFC
/// 9110 Section 5.6.7, in any letter case and with GMT, UTC or +0000 as
/// zone.
#[must_use]
pub fn parse_http_date(date: &[u8]) -> Option<i64> {
    let ws = |b: &u8| b" \t\n\r\0\x0B".contains(b);
    let start = date.iter().position(|b| !ws(b))?;
    let end = date.iter().rposition(|b| !ws(b))?;
    let date = &date[start..=end];

    let (weekday, day, month, year, time) =
        if let Some([weekday, day, month, year, time]) = groups(&IMF_FIXDATE, date) {
            (weekday, day, month, year.parse().ok()?, time)
        } else if let Some([weekday, day, month, year, time]) = groups(&RFC_850, date) {
            // RFC 9110: a two-digit year that is more than 50 years in the future is in the past century
            let current_year: i64 = DateTimeImmutable::from_parts(
                php2rs_compatibility_tools::value::clock::time(),
                0,
                DateTimeZone::utc(),
            )
            .format("Y")
            .parse()
            .ok()?;
            let year = year.parse::<i64>().ok()? + 100 * (current_year / 100);
            let year = if year > current_year + 50 {
                year - 100
            } else {
                year
            };
            (weekday, day, month, year, time)
        } else {
            let [weekday, month, day, time, year] = groups(&ASCTIME, date)?;
            (weekday, day, month, year.parse().ok()?, time)
        };

    let day: i64 = day.trim_start().parse().ok()?;
    let (date_time, errors) = DateTimeImmutable::create_from_format_with_errors(
        "!j M Y H:i:s",
        &format!("{day} {month} {year} {time}"),
        Some(&DateTimeZone::utc()),
    )
    .ok()?;

    // reject out of range days or times, which PHP reports as warnings, and weekday names that don't match the date
    let format = if 3 < weekday.len() { "l" } else { "D" };
    if 0 < errors.warning_count + errors.error_count
        || !weekday.eq_ignore_ascii_case(&date_time.format(format))
    {
        return None;
    }

    Some(date_time.get_timestamp())
}
