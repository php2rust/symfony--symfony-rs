//! Port of symfony/json-streamer Transformer/DateTimeValueObjectTransformer.php.
//!
//! `DateTimeImmutable::getLastErrors()` after a failed constructor is
//! read from the constructor's exception, which names the first error
//! (`at position N (c): message`).
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Transformer/DateTimeValueObjectTransformer.php

use std::collections::BTreeMap;

use php2rs_compatibility_tools::date::object::{date_of, zone_of};
use php2rs_compatibility_tools::date::{
    DateError, DateTimeImmutable, DateTimeZone, FormatError, date_parse,
};
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_type_info::Type;

use super::{ValueObjectTransformerInterface, format_date_time_errors, option};
use crate::exception::Previous;
use crate::{Error, Result};

/// `\DateTimeInterface::RFC3339`.
pub(crate) const RFC3339: &str = "Y-m-d\\TH:i:sP";

/// `DateTimeValueObjectTransformer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DateTimeValueObjectTransformer;

impl DateTimeValueObjectTransformer {
    /// `DateTimeValueObjectTransformer::FORMAT_KEY`.
    pub const FORMAT_KEY: &'static str = "date_time_format";
    /// `DateTimeValueObjectTransformer::TIMEZONE_KEY`.
    pub const TIMEZONE_KEY: &'static str = "date_time_timezone";

    /// `getTimezone($options)`.
    fn get_timezone(options: &PhpArray) -> Result<Option<DateTimeZone>> {
        let Some(zone) = option(options, Self::TIMEZONE_KEY).filter(|v| v.is_truthy()) else {
            return Ok(None);
        };
        if let Some(zone) = zone_of(zone) {
            return Ok(Some(zone));
        }
        let result = match zone {
            Value::Array(_) => Err(Thrown::new(
                "TypeError",
                "DateTimeZone::__construct(): Argument #1 ($timezone) must be of type string, array given",
                0,
            )),
            zone => php2rs_compatibility_tools::value::ops::to_string(zone).and_then(|name| {
                DateTimeZone::new(&name.to_string_lossy()).map_err(|error| {
                    Thrown::new(
                        "DateInvalidTimeZoneException",
                        error.message().to_owned(),
                        0,
                    )
                })
            }),
        };
        result.map(Some).map_err(|error| {
            let given = match zone {
                Value::String(name) => name.to_string_lossy().into_owned(),
                other => other.debug_type(),
            };
            Error::invalid_argument(format!(
                "The \"{}\" option must be a valid timezone, \"{given}\" given.",
                Self::TIMEZONE_KEY
            ))
            .with_previous(Previous::Thrown(error))
        })
    }
}

/// `$options[$key]` as a string.
pub(crate) fn string_option(options: &PhpArray, key: &str) -> Option<String> {
    option(options, key)
        .and_then(|v| php2rs_compatibility_tools::value::ops::to_string(v).ok())
        .map(|s| s.to_string_lossy().into_owned())
}

/// The format and parse steps that `DateTimeValueObjectTransformer` and
/// the deprecated `StringToDateTimeValueTransformer` share: the date, or
/// the message of the `InvalidArgumentException`.
pub(crate) fn parse(
    scalar: &str,
    format: Option<&str>,
    timezone: Option<&DateTimeZone>,
) -> std::result::Result<DateTimeImmutable, String> {
    if let Some(format) = format {
        if scalar.contains('\0') {
            return Err(format!(
                "Parsing datetime string \"{scalar}\" using format \"{format}\" failed: null bytes are not allowed."
            ));
        }
        return match DateTimeImmutable::create_from_format_with_errors(format, scalar, timezone) {
            Ok((_, errors)) if has_invalid_date(&errors.warnings) => Err(format!(
                "Parsing datetime string \"{scalar}\" using format \"{format}\" failed: the date does not exist."
            )),
            Ok((date, _)) => Ok(date),
            Err(FormatError::Failed(errors)) => Err(format!(
                "Parsing datetime string \"{scalar}\" using format \"{format}\" resulted in {} errors: \n{}",
                errors.error_count,
                format_date_time_errors(&errors.errors).join("\n")
            )),
            Err(FormatError::Date(error)) => Err(error.message().to_owned()),
        };
    }
    let date = DateTimeImmutable::new(scalar, timezone).map_err(|error| {
        let errors = constructor_errors(&error);
        format!(
            "Parsing datetime string \"{scalar}\" resulted in {} errors: \n{}",
            errors.len(),
            format_date_time_errors(errors.iter().map(|(p, m)| (p, m))).join("\n")
        )
    })?;
    // PHP gives the same warning for a date without a year ("last day of
    // march") and for an ordinal date ("2020-060"), which it reads correctly.
    let parsed = date_parse(scalar);
    if has_invalid_date(&parsed.warnings)
        && parsed.year.is_some()
        && parsed.day.is_none_or(|day| day <= 31)
    {
        return Err(format!(
            "Parsing datetime string \"{scalar}\" failed: the date does not exist."
        ));
    }
    Ok(date)
}

/// `in_array('The parsed date was invalid', $warnings, true)`.
fn has_invalid_date<M: AsRef<str>>(warnings: &BTreeMap<usize, M>) -> bool {
    warnings
        .values()
        .any(|warning| warning.as_ref() == "The parsed date was invalid")
}

/// The errors `getLastErrors()` gives after `new \DateTimeImmutable()`
/// threw: the one its message names.
fn constructor_errors(error: &DateError) -> Vec<(usize, String)> {
    // "Failed to parse time string (%s) at position %d (%c): %s"
    let message = error.message();
    let parsed = message.rfind(") at position ").and_then(|start| {
        let rest = &message[start + ") at position ".len()..];
        let (position, rest) = rest.split_once(' ')?;
        let position = position.parse().ok()?;
        let (_, text) = rest.split_once("): ")?;
        Some((position, text.to_owned()))
    });
    parsed.into_iter().collect()
}

impl ValueObjectTransformerInterface for DateTimeValueObjectTransformer {
    fn transform(&self, object: &Value, options: &PhpArray) -> Result<Value> {
        let Some(mut date) = date_of(object) else {
            return Err(Error::invalid_argument(
                "The native value must implement the \"\\DateTimeInterface\".",
            ));
        };
        if let Some(zone) = Self::get_timezone(options)? {
            date = date.set_timezone(&zone);
        }
        let format = string_option(options, Self::FORMAT_KEY);
        Ok(Value::from(
            date.format(format.as_deref().unwrap_or(RFC3339)),
        ))
    }

    fn reverse_transform(&self, scalar: &Value, options: &PhpArray) -> Result<Value> {
        let text = match scalar {
            Value::String(s) if !php_trim(&s.to_string_lossy()).is_empty() => {
                s.to_string_lossy().into_owned()
            }
            _ => {
                return Err(Error::invalid_argument(
                    "The JSON value is either not an string, or an empty string; you should pass a string that can be parsed with the passed format or a valid DateTime string.",
                ));
            }
        };
        let format = string_option(options, Self::FORMAT_KEY);
        let timezone = Self::get_timezone(options)?;
        parse(&text, format.as_deref(), timezone.as_ref())
            .map(Value::new_object)
            .map_err(Error::invalid_argument)
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }

    fn value_object_class_name(&self) -> &'static str {
        "DateTimeInterface"
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\JsonStreamer\\Transformer\\DateTimeValueObjectTransformer"
    }
}

/// `trim($string)`: PHP's default characters.
pub(crate) fn php_trim(string: &str) -> &str {
    string.trim_matches(|c| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'))
}
