//! Port of symfony/json-streamer Transformer/DateIntervalValueObjectTransformer.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/json-streamer Transformer/DateIntervalValueObjectTransformer.php

use php2rs_compatibility_tools::regex::Pcre;
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};
use symfony_type_info::Type;

use super::ValueObjectTransformerInterface;
use super::date_time_value_object_transformer::string_option;
use crate::exception::Previous;
use crate::{Error, Result};

const DEFAULT_FORMAT: &str = "%rP%yY%mM%dDT%hH%iM%sS";

/// `isISO8601()`'s pattern.
const ISO_8601: &[u8] = br"/^[\-+]?P(?=\w*(?:\d|%\w))(?:\d+Y|%[yY]Y)?(?:\d+M|%[mM]M)?(?:\d+W|%[wW]W)?(?:\d+D|%[dD]D)?(?:T(?:\d+H|[hH]H)?(?:\d+M|[iI]M)?(?:\d+S|[sS]S)?)?$/";

/// `DateIntervalValueObjectTransformer`.
#[derive(Debug, Clone, Copy, Default)]
pub struct DateIntervalValueObjectTransformer;

impl DateIntervalValueObjectTransformer {
    /// `DateIntervalValueObjectTransformer::FORMAT_KEY`.
    pub const FORMAT_KEY: &'static str = "date_interval_format";
}

fn pcre(pattern: &[u8]) -> Result<Pcre> {
    Pcre::new(pattern).map_err(|e| Error::runtime(e.to_string()))
}

/// `(bool) preg_match($pattern, $subject)`.
fn matches(pattern: &[u8], subject: &[u8]) -> Result<bool> {
    Ok(pcre(pattern)?.is_match(subject).unwrap_or(false))
}

fn interval_of(value: &Value) -> Option<&DateInterval> {
    value.as_object()?.downcast_ref::<DateInterval>()
}

impl ValueObjectTransformerInterface for DateIntervalValueObjectTransformer {
    fn transform(&self, object: &Value, options: &PhpArray) -> Result<Value> {
        let Some(interval) = interval_of(object) else {
            return Err(Error::invalid_argument(
                "The native value must be an instance of \"\\DateInterval\".",
            ));
        };
        let format = string_option(options, Self::FORMAT_KEY);
        Ok(Value::from(
            interval.format(format.as_deref().unwrap_or(DEFAULT_FORMAT)),
        ))
    }

    fn reverse_transform(&self, scalar: &Value, options: &PhpArray) -> Result<Value> {
        let bytes = match scalar {
            Value::String(s) if matches(ISO_8601, s.as_bytes())? => s.as_bytes(),
            _ => {
                return Err(Error::invalid_argument(
                    "The JSON value is not a valid ISO 8601 interval string.",
                ));
            }
        };
        let original_format =
            string_option(options, Self::FORMAT_KEY).unwrap_or_else(|| DEFAULT_FORMAT.to_owned());
        let mut format = original_format.as_bytes().to_vec();
        let sign_pattern: &[u8] = match format.get(..2) {
            Some(b"%R") => b"[-+]",
            Some(b"%r") => b"-?",
            _ => b"",
        };
        if !sign_pattern.is_empty() {
            format.drain(..2);
        }
        let optional_time = pcre(b"/(T.*)$/")?
            .replace(&format, b"($1)?")
            .map_err(|e| Error::runtime(e.to_string()))?;
        let parts = pcre(br"/%([yYmMdDhHiIsSwW])(\w)/")?
            .replace(&optional_time, br"(?:(?P<$1>\d+)$2)?")
            .map_err(|e| Error::runtime(e.to_string()))?;
        let mut value_pattern = b"/^".to_vec();
        value_pattern.extend_from_slice(sign_pattern);
        value_pattern.extend_from_slice(&parts);
        value_pattern.extend_from_slice(b"$/");
        if !matches(&value_pattern, bytes)? {
            return Err(Error::invalid_argument(format!(
                "The JSON value \"{}\" contains intervals not accepted by format \"{original_format}\".",
                String::from_utf8_lossy(bytes)
            )));
        }

        // `ltrim($scalar, '+-')`
        let start = bytes
            .iter()
            .take_while(|b| matches!(b, b'+' | b'-'))
            .count();
        match DateInterval::new(&bytes[start..]) {
            Ok(Ok(mut interval)) => {
                if bytes.first() == Some(&b'-') {
                    interval.invert = true;
                }
                Ok(Value::new_object(interval))
            }
            Ok(Err(message)) => {
                let message = message.to_string_lossy().into_owned();
                let previous = Thrown::new("DateMalformedIntervalStringException", &*message, 0);
                Err(Error::invalid_argument(message).with_previous(Previous::Thrown(previous)))
            }
            Err(unsupported) => Err(Error::runtime(format!("DateInterval: {}", unsupported.0))),
        }
    }

    fn stream_value_type(&self) -> Type {
        Type::string()
    }

    fn value_object_class_name(&self) -> &'static str {
        "DateInterval"
    }

    fn class(&self) -> &'static str {
        "Symfony\\Component\\JsonStreamer\\Transformer\\DateIntervalValueObjectTransformer"
    }
}
