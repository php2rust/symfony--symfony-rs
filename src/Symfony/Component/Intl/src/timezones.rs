//! `Timezones`: the time zones, their names, offsets and countries.
//!
//! Upstream: symfony/intl Timezones.php

use std::fmt::Write;

use php_date::{DateTimeImmutable, DateTimeZone, date_default_timezone_get};
use php_value::PhpArray;

use crate::Error;
use crate::countries::Countries;
use crate::intl::Intl;
use crate::resource_bundle::{array_entry, asort, string_entry, strings};

/// `Timezones`.
#[derive(Debug)]
pub struct Timezones;

fn path() -> String {
    format!("{}/{}", Intl::get_data_directory(), Intl::TIMEZONE_DIR)
}

/// PHP's `sprintf()` for the specifiers the data's formats use: `%s`,
/// `%d`, `%02d` and `%%`.
fn sprintf(format: &str, args: &[Arg<'_>]) -> String {
    let mut out = String::new();
    let mut args = args.iter();
    let mut chars = format.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let mut spec = String::new();
        while let Some(&n) = chars.peek() {
            chars.next();
            if n.is_ascii_alphabetic() || n == '%' {
                spec.push(n);
                break;
            }
            spec.push(n);
        }
        match (spec.as_str(), args.next()) {
            ("%", _) => out.push('%'),
            (s, Some(Arg::Str(v))) if s.ends_with('s') => out.push_str(v),
            (s, Some(Arg::Int(v))) if s.ends_with('d') => {
                let width: usize = s[..s.len() - 1]
                    .trim_start_matches('0')
                    .parse()
                    .unwrap_or(0);
                if s.starts_with('0') {
                    let _ = write!(out, "{v:0width$}");
                } else {
                    let _ = write!(out, "{v:width$}");
                }
            }
            _ => {}
        }
    }
    out
}

enum Arg<'a> {
    Str(&'a str),
    Int(i64),
}

impl Timezones {
    /// `getIds()`.
    ///
    /// # Errors
    ///
    /// What reading the data throws.
    pub fn get_ids() -> Result<Vec<String>, Error> {
        array_entry(&path(), &["Zones"], Some("meta")).map(|a| strings(&a))
    }

    /// `exists($timezone)`: a zone with a name, or one `DateTimeZone`
    /// accepts.
    ///
    /// # Errors
    ///
    /// What reading the data throws, but a missing resource.
    pub fn exists(timezone: &str) -> Result<bool, Error> {
        match string_entry(&path(), &["Names", timezone], None) {
            Ok(_) => Ok(true),
            Err(e) if e.is_missing_resource() => Ok(DateTimeZone::new(timezone).is_ok()),
            Err(e) => Err(e),
        }
    }

    /// `getName($timezone, $displayLocale)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown zone.
    pub fn get_name(timezone: &str, display_locale: Option<&str>) -> Result<String, Error> {
        string_entry(&path(), &["Names", timezone], display_locale)
    }

    /// `getNames($displayLocale)`: zone to name, sorted by name.
    ///
    /// # Errors
    ///
    /// What reading the data and the collator throw.
    pub fn get_names(display_locale: Option<&str>) -> Result<PhpArray, Error> {
        asort(
            &array_entry(&path(), &["Names"], display_locale)?,
            display_locale,
        )
    }

    /// `getRawOffset($timezone, $timestamp)`: the zone's offset at the
    /// wall-clock time the timestamp has in the default zone (`null`:
    /// now).
    ///
    /// # Errors
    ///
    /// `\DateInvalidTimeZoneException` for an unknown zone.
    pub fn get_raw_offset(timezone: &str, timestamp: Option<i64>) -> Result<i32, Error> {
        let at = match timestamp {
            Some(t) => DateTimeImmutable::create_from_timestamp(t)?,
            None => DateTimeImmutable::now(),
        };
        let local = at
            .set_timezone(&date_default_timezone_get())
            .format("Y-m-d H:i:s");
        let zone = DateTimeZone::new(timezone)?;
        Ok(DateTimeImmutable::new(&local, Some(&zone))?.get_offset())
    }

    /// `getGmtOffset($timezone, $timestamp, $displayLocale)`: the offset in
    /// the locale's GMT format (`GMT+01:00`).
    ///
    /// # Errors
    ///
    /// As [`Timezones::get_raw_offset`], and what reading the data throws.
    pub fn get_gmt_offset(
        timezone: &str,
        timestamp: Option<i64>,
        display_locale: Option<&str>,
    ) -> Result<String, Error> {
        let offset = i64::from(Self::get_raw_offset(timezone, timestamp)?);
        let abs = offset.abs();
        let hour_format = string_entry(
            &path(),
            &[
                "Meta",
                if offset >= 0 {
                    "HourFormatPos"
                } else {
                    "HourFormatNeg"
                },
            ],
            display_locale,
        )?;
        let gmt_format = string_entry(&path(), &["Meta", "GmtFormat"], display_locale)?;
        // `$abs / 3600` and `$abs / 60 % 60`: `%d` truncates the float.
        let hours = sprintf(
            &hour_format,
            &[Arg::Int(abs / 3600), Arg::Int(abs / 60 % 60)],
        );
        Ok(sprintf(&gmt_format, &[Arg::Str(&hours)]))
    }

    /// `getCountryCode($timezone)`.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for a zone without a country.
    pub fn get_country_code(timezone: &str) -> Result<String, Error> {
        string_entry(&path(), &["ZoneToCountry", timezone], Some("meta"))
    }

    /// `forCountryCode($country)`: the zones of a country.
    ///
    /// # Errors
    ///
    /// `MissingResourceException` for an unknown country, with a hint for
    /// a lower-case code.
    pub fn for_country_code(country: &str) -> Result<Vec<String>, Error> {
        match array_entry(&path(), &["CountryToZone", country], Some("meta")) {
            Ok(zones) => Ok(strings(&zones)),
            Err(e) if e.is_missing_resource() => {
                if Countries::exists(country)? {
                    return Ok(Vec::new());
                }
                let upper = country.to_ascii_uppercase();
                if Countries::exists(&upper)? {
                    return Err(Error::missing(format!(
                        "Country codes must be in uppercase, but \"{country}\" was passed. Try with \"{upper}\" country code instead."
                    )));
                }
                Err(e)
            }
            Err(e) => Err(e),
        }
    }
}
