//! How `Cookie` reads an `expires` date: PHP's
//! `DateTimeImmutable::createFromFormat()` for the format characters of
//! `Cookie::DATE_FORMATS` (`D d j M m y Y H G i s T`, spaces and the
//! separators `, - :`), then `date_create_immutable()` in GMT.
//!
//! Written from the PHP manual and the answers PHP 8.4.27 gave in the
//! oracle (`tests/data/cookie_dates.json`, `scripts/record.sh
//! browser-kit-cookie-dates`): a format space matches any run of spaces
//! and tabs, none included; a number field reads at most its digits (two,
//! four for `Y`), `i` and `s` exactly two; `y` is 1970-2069; day and
//! month names are English, in any case, full or three letters (`D` and
//! `M` take both); out-of-range fields roll over (month 13, day 32, hour
//! 24, minute 60); a day name moves the date forward to that day; text
//! left over fails. `T` takes `GMT`-like names, offsets and IANA
//! identifiers.
//!
//! `date_create_immutable()` is php-value's `date_create()`, then its
//! `strtotime()` (the same reading for these texts), then the textual
//! dates the upstream tests use (`Friday July 31st 2020, 08:49:37 GMT`):
//! `[day name[,]] month name day[st|nd|rd|th][,] year[,] [H:i[:s]]
//! [zone]`. A text none of them reads, or a zone abbreviation other than
//! `GMT`-like ones (`CET`, `EST`), is [`Unsupported`]: refused, never
//! approximated.
//!
//! Upstream: none

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::value::datetime::TimeZone;

/// A date this port cannot read as PHP would.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsupported(pub String);

const DAYS: [&str; 7] = [
    "sunday",
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
];

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// The fields read from a text.
#[derive(Debug, Default, Clone)]
struct Fields {
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
    weekday: Option<i64>,
    zone: Option<Zone>,
}

#[derive(Debug, Clone)]
enum Zone {
    Offset(i64),
    Named(DateTimeZone),
}

/// A word of letters at the start of `text`.
fn word(text: &str) -> &str {
    let end = text
        .bytes()
        .position(|c| !c.is_ascii_alphabetic())
        .unwrap_or(text.len());
    &text[..end]
}

/// A day name, full or of three letters: its number (Sunday is 0) and its
/// length.
fn day_name(text: &str) -> Option<(i64, usize)> {
    let word = word(text);
    let lower = word.to_ascii_lowercase();
    let at = DAYS
        .iter()
        .position(|d| *d == lower || (lower.len() == 3 && d.starts_with(&lower)))?;
    Some((i64::try_from(at).ok()?, word.len()))
}

/// A month name, full, of three letters, or `sept`: its number and its
/// length.
fn month_name(text: &str) -> Option<(i64, usize)> {
    let word = word(text);
    let lower = word.to_ascii_lowercase();
    let at = MONTHS.iter().position(|m| {
        *m == lower
            || (lower.len() == 3 && m.starts_with(&lower))
            || (lower == "sept" && *m == "september")
    })?;
    Some((i64::try_from(at).ok()? + 1, word.len()))
}

/// At most `max` digits: the number and how many digits.
fn number(text: &str, max: usize) -> Option<(i64, usize)> {
    let digits = text
        .bytes()
        .take(max)
        .take_while(u8::is_ascii_digit)
        .count();
    if digits == 0 {
        return None;
    }
    Some((text[..digits].parse().ok()?, digits))
}

fn skip_spaces(text: &str) -> &str {
    text.trim_start_matches([' ', '\t'])
}

/// A zone as `T` reads it: the zone and its length.
fn zone(text: &str) -> Result<Option<(Zone, usize)>, Unsupported> {
    if let Some(sign) = text.strip_prefix(['+', '-']).map(|_| &text[..1]) {
        let rest = &text[1..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        let (hours, minutes, length) = if digits == 2 && rest[2..].starts_with(':') {
            let Some((minutes, 2)) = number(&rest[3..], 2) else {
                return Err(Unsupported(text.to_owned()));
            };
            (rest[..2].parse::<i64>().unwrap_or(0), minutes, 6)
        } else if digits == 4 {
            (
                rest[..2].parse::<i64>().unwrap_or(0),
                rest[2..4].parse::<i64>().unwrap_or(0),
                5,
            )
        } else if digits == 2 {
            (rest[..2].parse::<i64>().unwrap_or(0), 0, 3)
        } else {
            return Err(Unsupported(text.to_owned()));
        };
        let seconds = hours * 3600 + minutes * 60;
        return Ok(Some((
            Zone::Offset(if sign == "-" { -seconds } else { seconds }),
            length,
        )));
    }
    let name_end = text
        .bytes()
        .position(|c| !(c.is_ascii_alphanumeric() || matches!(c, b'/' | b'_' | b'-' | b'+')))
        .unwrap_or(text.len());
    let name = &text[..name_end];
    if name.is_empty() || !name.as_bytes()[0].is_ascii_alphabetic() {
        return Ok(None);
    }
    match DateTimeZone::new(name) {
        Ok(zone) => Ok(Some((Zone::Named(zone), name_end))),
        Err(php2rs_compatibility_tools::date::DateError::InvalidTimeZone(_)) => Ok(None),
        Err(_) => Err(Unsupported(name.to_owned())),
    }
}

/// `createFromFormat($format, $text, new DateTimeZone('GMT'))->format('U')`,
/// `None` where PHP returns `false`.
///
/// # Errors
///
/// A format character, or a zone, this port does not read.
pub fn create_from_format(format: &str, text: &str) -> Result<Option<String>, Unsupported> {
    let mut fields = Fields::default();
    let mut rest = text;
    for f in format.chars() {
        let read = match f {
            'D' | 'l' => day_name(rest).map(|(day, length)| {
                fields.weekday = Some(day);
                length
            }),
            'M' | 'F' => month_name(rest).map(|(month, length)| {
                fields.month = month;
                length
            }),
            'd' | 'j' => number(rest, 2).map(|(day, length)| {
                fields.day = day;
                length
            }),
            'm' | 'n' => number(rest, 2).map(|(month, length)| {
                fields.month = month;
                length
            }),
            'y' => number(rest, 2).map(|(year, length)| {
                fields.year = if year < 70 { year + 2000 } else { year + 1900 };
                length
            }),
            'Y' => number(rest, 4).map(|(year, length)| {
                fields.year = year;
                length
            }),
            'H' | 'G' => number(rest, 2).map(|(hour, length)| {
                fields.hour = hour;
                length
            }),
            'i' => number(rest, 2)
                .filter(|(_, l)| *l == 2)
                .map(|(minute, length)| {
                    fields.minute = minute;
                    length
                }),
            's' => number(rest, 2)
                .filter(|(_, l)| *l == 2)
                .map(|(second, length)| {
                    fields.second = second;
                    length
                }),
            'T' => zone(rest)?.map(|(zone, length)| {
                fields.zone = Some(zone);
                length
            }),
            ' ' => Some(rest.len() - skip_spaces(rest).len()),
            ',' | '-' | ':' => rest.starts_with(f).then_some(1),
            other => return Err(Unsupported(format!("format character {other}"))),
        };
        let Some(length) = read else {
            return Ok(None);
        };
        rest = &rest[length..];
    }
    if !rest.is_empty() {
        return Ok(None);
    }
    Ok(Some(timestamp(&fields)?))
}

/// `date_create_immutable($text, new DateTimeZone('GMT'))->format('U')`,
/// `None` where PHP returns `false` (or throws).
///
/// # Errors
///
/// A text this port does not read.
pub fn date_create(text: &str) -> Result<Option<String>, Unsupported> {
    match php2rs_compatibility_tools::value::date_create::date_create(
        text.as_bytes(),
        Some(TimeZone::Utc),
    ) {
        Ok(Ok(date)) => return Ok(Some(date.timestamp().to_string())),
        Ok(Err(_)) => return Ok(None),
        Err(_) => {}
    }
    if let Ok(found) = php2rs_compatibility_tools::value::dateparse::strtotime(
        text.as_bytes(),
        php2rs_compatibility_tools::value::clock::time(),
    ) {
        return Ok(found.map(|t| t.to_string()));
    }
    match textual_date(text)? {
        Some(fields) => Ok(Some(timestamp(&fields)?)),
        None => Err(Unsupported(text.to_owned())),
    }
}

/// `[day name[,]] month name day[st|nd|rd|th][,] year[,] [H:i[:s]] [zone]`.
fn textual_date(text: &str) -> Result<Option<Fields>, Unsupported> {
    let mut fields = Fields::default();
    let mut rest = skip_spaces(text);
    if let Some((day, length)) = day_name(rest) {
        fields.weekday = Some(day);
        let after = &rest[length..];
        rest = skip_spaces(after.strip_prefix(',').unwrap_or(after));
    }
    let Some((month, length)) = month_name(rest) else {
        return Ok(None);
    };
    fields.month = month;
    rest = skip_spaces(&rest[length..]);
    let Some((day, length)) = number(rest, 2) else {
        return Ok(None);
    };
    fields.day = day;
    rest = &rest[length..];
    for suffix in ["st", "nd", "rd", "th"] {
        if word(rest).eq_ignore_ascii_case(suffix) {
            rest = &rest[2..];
        }
    }
    rest = skip_spaces(rest.strip_prefix(',').unwrap_or(rest));
    let Some((year, 4)) = number(rest, 4) else {
        return Ok(None);
    };
    fields.year = year;
    let after = &rest[4..];
    rest = skip_spaces(after.strip_prefix(',').unwrap_or(after));
    if let Some((hour, length)) = number(rest, 2)
        && rest[length..].starts_with(':')
    {
        fields.hour = hour;
        rest = &rest[length + 1..];
        let Some((minute, 2)) = number(rest, 2) else {
            return Ok(None);
        };
        fields.minute = minute;
        rest = &rest[2..];
        if let Some(after) = rest.strip_prefix(':') {
            let Some((second, 2)) = number(after, 2) else {
                return Ok(None);
            };
            fields.second = second;
            rest = &after[2..];
        }
        rest = skip_spaces(rest);
    }
    if !rest.is_empty() {
        let Some((zone, length)) = zone(rest)? else {
            return Ok(None);
        };
        fields.zone = Some(zone);
        rest = skip_spaces(&rest[length..]);
    }
    Ok(rest.is_empty().then_some(fields))
}

/// The number of days from 1970-01-01 to the first of `month` (which may
/// be out of range) in `year`.
fn days_to_month(year: i64, month: i64) -> i64 {
    let year = year + (month - 1).div_euclid(12);
    let month = (month - 1).rem_euclid(12) + 1;
    // Howard Hinnant's days_from_civil.
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (month + 9) % 12;
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The Unix timestamp of `fields`: rolled over, moved forward to the day
/// name, in its zone (GMT when none).
fn timestamp(fields: &Fields) -> Result<String, Unsupported> {
    let mut days = days_to_month(fields.year, fields.month) + fields.day - 1;
    let seconds_of_day = fields.hour * 3600 + fields.minute * 60 + fields.second;
    if let Some(wanted) = fields.weekday {
        days += seconds_of_day.div_euclid(86_400);
        let current = (days + 4).rem_euclid(7);
        days += (wanted - current).rem_euclid(7);
        days -= seconds_of_day.div_euclid(86_400);
    }
    let local = days * 86_400 + seconds_of_day;
    match &fields.zone {
        None => Ok(local.to_string()),
        Some(Zone::Offset(offset)) => Ok((local - offset).to_string()),
        Some(Zone::Named(zone)) => {
            // The local time, rolled over, read in the zone.
            let text = DateTimeImmutable::create_from_timestamp(local)
                .map_err(|e| Unsupported(e.to_string()))?
                .format("Y-m-d H:i:s");
            DateTimeImmutable::create_from_format("Y-m-d H:i:s", &text, Some(zone))
                .map(|date| date.format("U"))
                .map_err(|_| Unsupported(text))
        }
    }
}
