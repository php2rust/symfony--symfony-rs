//! Port of Symfony\Component\Form\Extension\Core\DataTransformer\DateTimeToLocalizedStringTransformer.php.
//!
//! The formatter is php2rust-intl-format's `IntlDateFormatter` (ICU 78's
//! formats and parser), and `intl_get_error_code()` is the formatter's
//! own error code: the transformer reads it right after the formatter's
//! call, so the two are the same.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/form Extension/Core/DataTransformer/DateTimeToLocalizedStringTransformer.php

use php2rs_compatibility_tools::date::{DateTimeImmutable, DateTimeZone};
use php2rs_compatibility_tools::intl::Locale;
use php2rs_compatibility_tools::intl_format::{Calendar, IntlCalendar, IntlDateFormatter};
use php2rs_compatibility_tools::value::Value;

use super::base_date_time_transformer::{
    BaseDateTimeTransformer, date_time_interface, date_time_object, transformation_failed,
};
use crate::data_transformer_interface::DataTransformerInterface;
use crate::exception::{Class, Error};
use crate::php::intl_error;

const NO_BREAK_SPACE: char = '\u{a0}';
const NARROW_NO_BREAK_SPACE: char = '\u{202f}';
const THIN_SPACE: char = '\u{2009}';

/// `BaseDateTimeTransformer::$formats`.
const FORMATS: [i32; 5] = [
    IntlDateFormatter::NONE,
    IntlDateFormatter::FULL,
    IntlDateFormatter::LONG,
    IntlDateFormatter::MEDIUM,
    IntlDateFormatter::SHORT,
];

/// `DateTimeToLocalizedStringTransformer`: a date and the text the
/// default locale writes for it.
#[derive(Debug, Clone)]
pub struct DateTimeToLocalizedStringTransformer {
    base: BaseDateTimeTransformer,
    date_format: i32,
    time_format: i32,
    calendar: Calendar,
    pattern: Option<String>,
}

impl DateTimeToLocalizedStringTransformer {
    /// `new DateTimeToLocalizedStringTransformer($inputTimezone,
    /// $outputTimezone, $dateFormat, $timeFormat, $calendar, $pattern)`:
    /// `None` formats are `MEDIUM` and `SHORT`; `None` for the calendar
    /// is `GREGORIAN`.
    ///
    /// # Errors
    ///
    /// `InvalidArgumentException` for a bad time zone or calendar type,
    /// `UnexpectedTypeException` for a format that is not one of the
    /// `IntlDateFormatter` constants.
    pub fn new(
        input_timezone: Option<&str>,
        output_timezone: Option<&str>,
        date_format: Option<i32>,
        time_format: Option<i32>,
        calendar: Option<Calendar>,
        pattern: Option<&str>,
    ) -> Result<Self, Error> {
        let base = BaseDateTimeTransformer::new(input_timezone, output_timezone)?;

        let date_format = date_format.unwrap_or(IntlDateFormatter::MEDIUM);
        let time_format = time_format.unwrap_or(IntlDateFormatter::SHORT);
        let expected = FORMATS.map(|f| f.to_string()).join("\", \"");

        if !FORMATS.contains(&date_format) {
            return Err(Error::unexpected_type(
                &Value::Int(i64::from(date_format)),
                &expected,
            ));
        }

        if !FORMATS.contains(&time_format) {
            return Err(Error::unexpected_type(
                &Value::Int(i64::from(time_format)),
                &expected,
            ));
        }

        let calendar = calendar.unwrap_or(Calendar::Type(IntlDateFormatter::GREGORIAN));
        if let Calendar::Type(kind) = calendar
            && kind != IntlDateFormatter::GREGORIAN
            && kind != IntlDateFormatter::TRADITIONAL
        {
            return Err(Error::new(
                Class::InvalidArgument,
                "The \"calendar\" option should be either an \\IntlDateFormatter constant or an \\IntlCalendar instance.",
            ));
        }

        Ok(Self {
            base,
            date_format,
            time_format,
            calendar,
            pattern: pattern.map(ToOwned::to_owned),
        })
    }

    /// `getIntlDateFormatter($ignoreTimezone)`: a formatter for the
    /// default locale, not lenient; `$ignoreTimezone` uses UTC.
    ///
    /// # Errors
    ///
    /// What the formatter's constructor throws.
    pub fn get_intl_date_formatter(
        &self,
        ignore_timezone: bool,
    ) -> Result<IntlDateFormatter, Error> {
        let timezone = if ignore_timezone {
            "UTC"
        } else {
            self.base.output_timezone.as_str()
        };
        let locale = Locale::get_default();
        let pattern = self.pattern.as_deref().unwrap_or("");

        let calendar = match &self.calendar {
            Calendar::Type(IntlDateFormatter::GREGORIAN) => {
                // ICU uses the Julian calendar before October 1582, PHP always uses the Gregorian one
                let mut calendar = IntlCalendar::new_gregorian(Some(timezone), Some(&locale))
                    .map_err(intl_error)?;
                calendar
                    .set_gregorian_change(-f64::MAX)
                    .map_err(intl_error)?;
                Calendar::Object(calendar)
            }
            calendar => calendar.clone(),
        };

        let mut formatter = match calendar {
            Calendar::Type(kind) => IntlDateFormatter::new(
                Some(&locale),
                self.date_format,
                self.time_format,
                Some(timezone),
                Some(kind),
                Some(pattern),
            ),
            Calendar::Object(calendar) => IntlDateFormatter::new_with_calendar(
                Some(&locale),
                self.date_format,
                self.time_format,
                Some(timezone),
                calendar,
                Some(pattern),
            ),
        }
        .map_err(intl_error)?;
        formatter.set_lenient(false);

        Ok(formatter)
    }

    /// `isPatternDateOnly()`: the pattern, quoted text aside, has no time
    /// field.
    #[must_use]
    pub fn is_pattern_date_only(&self) -> bool {
        let Some(pattern) = &self.pattern else {
            return false;
        };

        // strip escaped text: preg_replace("#'(.*?)'#", '', $pattern)
        let mut stripped = String::new();
        let mut rest = pattern.as_str();
        while let Some(open) = rest.find('\'') {
            let Some(close) = rest[open + 1..].find('\'') else {
                break;
            };
            stripped.push_str(&rest[..open]);
            rest = &rest[open + 1 + close + 1..];
        }
        stripped.push_str(rest);

        // check for the absence of time-related placeholders
        !stripped.chars().any(|c| "ahHkKmsSAzZOvVxX".contains(c))
    }

    /// `parse($dateFormatter, $value)`: the text as it is, then, if that
    /// fails and it has spaces, with narrow no-break spaces (ICU 72+).
    fn parse(formatter: &IntlDateFormatter, value: &str) -> Result<Option<i64>, Error> {
        let mut timestamp = formatter.parse(value, None).map_err(|e| {
            let e = intl_error(e);
            Error::transformation_failed(e.message.clone()).with_previous(e)
        })?;

        // If parsing failed and the value contains regular spaces, try with ICU 72+ whitespace
        if (timestamp.is_none() || formatter.get_error_code() != 0) && value.contains(' ') {
            let icu_value = value.replace(' ', &NARROW_NO_BREAK_SPACE.to_string());
            if let Ok(parsed) = formatter.parse(&icu_value, None) {
                timestamp = parsed;
            }
        }

        Ok(timestamp)
    }
}

/// `normalizeWhitespace()`: no-break, narrow no-break and thin spaces as
/// spaces.
fn normalize_whitespace(text: &str) -> String {
    text.replace([NO_BREAK_SPACE, NARROW_NO_BREAK_SPACE, THIN_SPACE], " ")
}

impl DataTransformerInterface for DateTimeToLocalizedStringTransformer {
    fn transform(&self, date_time: &Value) -> Result<Value, Error> {
        if date_time.is_null() {
            return Ok(Value::from(""));
        }

        let date_time = date_time_interface(date_time)?;

        #[expect(
            clippy::cast_precision_loss,
            reason = "format() takes the int timestamp as PHP passes it"
        )]
        let value = self
            .get_intl_date_formatter(false)?
            .format_timestamp(date_time.get_timestamp() as f64)
            .map_err(|e| Error::transformation_failed(intl_error(e).message))?;

        Ok(Value::from(normalize_whitespace(&value)))
    }

    fn reverse_transform(&self, value: &Value) -> Result<Value, Error> {
        let Value::String(text) = value else {
            return Err(Error::transformation_failed("Expected a string."));
        };
        let text = text.to_string_lossy();

        if text.is_empty() {
            return Ok(Value::Null);
        }

        // date-only patterns require parsing to be done in UTC, as midnight might not exist in the local timezone due
        // to DST changes
        let date_only = self.is_pattern_date_only();
        let date_formatter = self.get_intl_date_formatter(date_only)?;

        let timestamp = Self::parse(&date_formatter, &text)?;

        let code = date_formatter.get_error_code();
        let timestamp = if code != 0 {
            let mut e = Error::transformation_failed(date_formatter.get_error_message());
            e.code = i64::from(code);
            return Err(e);
        } else if timestamp.is_some_and(|t| t > 253_402_214_400) {
            // This timestamp represents UTC midnight of 9999-12-31 to prevent 5+ digit years
            return Err(Error::transformation_failed(
                "Years beyond 9999 are not supported.",
            ));
        } else if let Some(timestamp) = timestamp {
            timestamp
        } else {
            // the value couldn't be parsed but the Intl extension didn't report an error code, this
            // could be the case when the Intl polyfill is used which always returns 0 as the error code
            return Err(Error::transformation_failed(format!(
                "\"{text}\" could not be parsed as a date."
            )));
        };

        let output_zone = self.base.output_zone()?;
        let mut date_time = if date_only {
            // we only care about year-month-date, which has been delivered as a timestamp pointing to UTC midnight
            let day = gmdate_ymd(timestamp)?;
            DateTimeImmutable::new(&day, Some(&output_zone))
                .map_err(|e| transformation_failed(&e))?
        } else {
            // read timestamp into DateTime object - the formatter delivers a timestamp
            DateTimeImmutable::new(&format!("@{timestamp}"), None)
                .map_err(|e| transformation_failed(&e))?
        };
        // set timezone separately, as it would be ignored if set via the constructor,
        // see https://php.net/datetime.construct
        date_time = date_time.set_timezone(&output_zone);

        if self.base.zones_differ() {
            date_time = date_time.set_timezone(&self.base.input_zone()?);
        }

        Ok(date_time_object(date_time))
    }
}

/// `gmdate('Y-m-d', $timestamp)`.
fn gmdate_ymd(timestamp: i64) -> Result<String, Error> {
    let utc = DateTimeZone::new("UTC").map_err(|e| transformation_failed(&e))?;
    Ok(DateTimeImmutable::now()
        .set_timezone(&utc)
        .set_timestamp(timestamp)
        .format("Y-m-d"))
}
