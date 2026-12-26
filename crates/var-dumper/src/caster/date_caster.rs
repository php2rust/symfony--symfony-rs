//! Port of Symfony\Component\VarDumper\Caster\DateCaster.php: dates,
//! intervals, time zones and periods shown as one readable line, with the
//! details in its title.
//!
//! The dates and their arithmetic are php2rust-date's. What it refuses
//! (`diff()` from the default time zone when that is an identifier zone
//! other than `UTC`, for the "from now" line) is what the caster throws,
//! so the dump shows a `ThrowingCasterException` there.
//!
//! `castTimeZone()`'s title is the country's name from
//! `Locale::getDisplayRegion()` only when the intl extension is loaded;
//! this port has no `getDisplayRegion()`, so the title is empty, as in PHP
//! without intl ([`INTL_LOADED`]).
//!
//! Upstream: symfony/var-dumper Caster/DateCaster.php

use std::fmt::Write as _;

use php2rs_compatibility_tools::date::object::{date_of, thrown, zone_of};
use php2rs_compatibility_tools::date::{
    DateDiff, DatePeriod, DateTimeImmutable, DateTimeZone, PeriodInterval,
};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::numeric::float_to_string;
use php2rs_compatibility_tools::value::{Key, PhpArray, Thrown, Value};

use super::caster::Caster;
use super::const_stub;
use crate::cloner::stub::Stub;

/// `\extension_loaded('intl')` as `castTimeZone()` sees it.
pub const INTL_LOADED: bool = false;

const PERIOD_LIMIT: i64 = 3;

fn virtual_key(name: &str) -> Key {
    Key::from(format!("{}{name}", Caster::PREFIX_VIRTUAL).as_str())
}

/// The fields of an interval that `formatInterval()` reads.
#[derive(Debug, Clone, Copy, Default)]
struct Fields {
    interval: DateInterval,
    /// `days`: `false` (`None`) unless the interval comes from `diff()`.
    days: Option<i64>,
}

impl Fields {
    fn of(interval: &PeriodInterval) -> Self {
        let interval = match interval {
            PeriodInterval::Iso(i) => *i,
            PeriodInterval::Relative(r) => {
                let f = r.fields();
                DateInterval {
                    y: f.y,
                    m: f.m,
                    d: f.d,
                    h: f.h,
                    i: f.i,
                    s: f.s,
                    microsecond: f.f,
                    invert: false,
                }
            }
        };
        Self {
            interval,
            days: None,
        }
    }

    const fn diff(diff: DateDiff) -> Self {
        Self {
            interval: diff.interval,
            days: Some(diff.days),
        }
    }
}

/// `$now->add($interval)`.
fn add(date: &DateTimeImmutable, interval: &PeriodInterval) -> Result<DateTimeImmutable, Thrown> {
    match interval {
        PeriodInterval::Iso(i) => date.add(i),
        PeriodInterval::Relative(r) => date.add_relative(r),
    }
    .map_err(|e| thrown(&e))
}

/// `\DateTimeImmutable::createFromTimestamp(0)`.
fn epoch() -> Result<DateTimeImmutable, Thrown> {
    DateTimeImmutable::new("@0", Some(&DateTimeZone::utc())).map_err(|e| thrown(&e))
}

/// `castDateTime()`.
pub fn cast_date_time(
    d: &Value,
    mut a: PhpArray,
    stub: &mut Stub,
    _is_nested: bool,
    _filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(date) = date_of(d) else {
        return Ok(a);
    };
    let prefix = Caster::PREFIX_VIRTUAL;
    // $d->getTimezone(), which a subclass may override
    let zone = match d {
        Value::Object(o) => match o.call_method("getTimezone", &[]) {
            Some(result) => zone_of(&result?),
            None => Some(date.get_timezone()),
        },
        _ => None,
    };
    let location = match zone {
        Some(zone) => zone.get_location().map_err(|e| thrown(&e))?.is_some(),
        None => false,
    };
    let from_now = DateTimeImmutable::now()
        .diff(&date)
        .map_err(|e| thrown(&e))?;

    let mut title = format!(
        "{}\n{} from now",
        date.format("l, F j, Y"),
        format_interval(Fields::diff(from_now))?
    );
    if location {
        title.push_str(if date.format("I") == "1" {
            "\nDST On"
        } else {
            "\nDST Off"
        });
    }

    for name in ["date", "timezone", "timezone_type"] {
        a.remove(&Key::from(
            format!("{}{name}", Caster::PREFIX_DYNAMIC).as_str(),
        ));
    }
    let extra = if location { " e (P)" } else { " P" };
    a.insert(
        Key::from(format!("{prefix}date").as_str()),
        const_stub::new(&format_date_time(&date, extra), Some(Value::from(title))).to_value(),
    );

    stub.class = Value::from(format!("{}{}", stub.class_str(), date.format(" @U")));

    Ok(a)
}

/// `castInterval()`.
pub fn cast_interval(
    interval: &Value,
    a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(interval) = PeriodInterval::of(interval) else {
        return Ok(a);
    };
    let now = epoch()?;
    let number_of_seconds = add(&now, &interval)?.get_timestamp() - now.get_timestamp();
    let title = format!("{}s", number_format(number_of_seconds));

    let mut i = PhpArray::new();
    i.insert(
        virtual_key("interval"),
        const_stub::new(
            &format_interval(Fields::of(&interval))?,
            Some(Value::from(title)),
        )
        .to_value(),
    );

    Ok(if filter & Caster::EXCLUDE_VERBOSE != 0 {
        i
    } else {
        union(i, &a)
    })
}

/// `$a + $b`.
fn union(mut a: PhpArray, b: &PhpArray) -> PhpArray {
    for (k, v) in b.iter() {
        if !a.contains_key(k) {
            a.insert(k.clone(), v.clone());
        }
    }
    a
}

/// `number_format($n, 0, '.', ' ')`.
fn number_format(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k).is_multiple_of(3) {
            out.push(' ');
        }
        out.push(c);
    }
    if n < 0 {
        out.insert(0, '-');
    }
    out
}

/// `formatInterval()`.
fn format_interval(fields: Fields) -> Result<String, Thrown> {
    let mut i = fields;
    let mut format = String::from("%R ");

    let v = i.interval;
    if v.y == 0 && v.m == 0 && (v.h >= 24 || v.i >= 60 || v.s >= 60) {
        let d = epoch()?;
        // recalculate carry over points
        let later = d.add(&v).map_err(|e| thrown(&e))?;
        i = Fields::diff(d.diff(&later).map_err(|e| thrown(&e))?);
        if let Some(days) = i.days.filter(|days| 0 < *days) {
            let _ = write!(format, "{days}d ");
        }
    } else {
        let v = i.interval;
        if v.y != 0 {
            format.push_str("%yy ");
        }
        if v.m != 0 {
            format.push_str("%mm ");
        }
        if v.d != 0 {
            format.push_str("%dd ");
        }
    }

    let v = i.interval;
    if v.h != 0 || v.i != 0 || v.s != 0 || v.microsecond != 0 {
        #[expect(clippy::cast_precision_loss, reason = "microseconds below 10^6")]
        let f = float_to_string(v.microsecond as f64 / 1_000_000.0);
        let us = f.get(2..).unwrap_or("");
        format.push_str("%H:%I:");
        format.push_str(&format_seconds(v.s, us));
    }
    if format == "%R " {
        "0s".clone_into(&mut format);
    }

    Ok(v.format(format.trim_end()))
}

/// `castTimeZone()`.
pub fn cast_time_zone(
    time_zone: &Value,
    a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    filter: i64,
) -> Result<PhpArray, Thrown> {
    let Some(zone) = zone_of(time_zone) else {
        return Ok(a);
    };
    let location = zone.get_location().map_err(|e| thrown(&e))?;
    let formatted = DateTimeImmutable::new("now", Some(&zone))
        .map_err(|e| thrown(&e))?
        .format(if location.is_some() { "e (P)" } else { "P" });
    // \Locale::getDisplayRegion('-'.$location['country_code']) needs intl
    let title = "";

    let mut z = PhpArray::new();
    z.insert(
        virtual_key("timezone"),
        const_stub::new(&formatted, Some(Value::from(title))).to_value(),
    );

    Ok(if filter & Caster::EXCLUDE_VERBOSE != 0 {
        z
    } else {
        union(z, &a)
    })
}

/// `toTimestamp()`.
#[expect(clippy::cast_precision_loss, reason = "PHP adds the int to a float")]
fn to_timestamp(date: &DateTimeImmutable) -> f64 {
    date.get_timestamp() as f64 + f64::from(date.get_microsecond()) / 1e6
}

/// `castPeriod()`.
pub fn cast_period(
    p: &Value,
    a: PhpArray,
    _stub: &mut Stub,
    _is_nested: bool,
    filter: i64,
) -> Result<PhpArray, Thrown> {
    let Value::Object(object) = p else {
        return Ok(a);
    };
    let Some(p) = object.downcast_ref::<DatePeriod>() else {
        return Ok(a);
    };
    let end = p.get_end_date().as_ref().and_then(date_of);
    let mut dates = Vec::new();
    for item in p.dates() {
        let (i, d) = item.map_err(|e| thrown(&e))?;
        if PERIOD_LIMIT == i {
            let Some(end) = &end else {
                dates.push(format!("{} more", p.recurrences() - i));
                break;
            };

            let now = DateTimeImmutable::new("now", Some(&DateTimeZone::utc()))
                .map_err(|e| thrown(&e))?;
            let number_of_seconds = to_timestamp(&add(&now, p.interval())?) - to_timestamp(&now);

            if 0.0 < number_of_seconds {
                dates.push(format!(
                    "{} more",
                    float_to_string(
                        ((to_timestamp(end) - to_timestamp(&d)) / number_of_seconds).ceil()
                    )
                ));
            }

            break;
        }
        dates.push(format!("{}) {}", i + 1, format_date_time(&d, "")));
    }

    let start = date_of(&p.get_start_date()).unwrap_or_else(DateTimeImmutable::now);
    let period = format!(
        "every {}, from {}{} {}",
        format_interval(Fields::of(p.interval()))?,
        if p.include_start_date() { '[' } else { ']' },
        format_date_time(&start, ""),
        end.as_ref().map_or_else(
            || format!("recurring {} time/s", p.recurrences()),
            |end| format!(
                "to {}{}",
                format_date_time(end, ""),
                if p.include_end_date() { ']' } else { '[' }
            ),
        )
    );

    let mut out = PhpArray::new();
    out.insert(
        virtual_key("period"),
        const_stub::new(&period, Some(Value::from(dates.join("\n")))).to_value(),
    );

    Ok(if filter & Caster::EXCLUDE_VERBOSE != 0 {
        out
    } else {
        union(out, &a)
    })
}

/// `formatDateTime()`.
fn format_date_time(d: &DateTimeImmutable, extra: &str) -> String {
    let seconds: i64 = d.format("s").parse().unwrap_or(0);
    d.format(&format!(
        "Y-m-d H:i:{}{extra}",
        // the seconds are digits only: no format character to escape
        format_seconds(seconds, &d.format("u"))
    ))
}

/// `formatSeconds()`.
fn format_seconds(s: i64, us: &str) -> String {
    let t = us.trim_end_matches('0');
    let fraction = if t.is_empty() {
        "0".to_owned()
    } else if t.len() <= 3 {
        format!("{t:0<3}")
    } else {
        us.to_owned()
    };
    format!("{s:02}.{fraction}")
}
