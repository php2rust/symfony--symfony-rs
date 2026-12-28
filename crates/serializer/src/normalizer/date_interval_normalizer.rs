//! Port of Symfony\Component\Serializer\Normalizer\DateIntervalNormalizer.php:
//! a `\DateInterval` (php-value's `DateInterval`) as a formatted ISO 8601
//! duration and back.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/DateIntervalNormalizer.php

use php2rs_compatibility_tools::regex::{Pcre, PcreError};
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_compatibility_tools::value::{PhpArray, Thrown, Value};

use super::date_time_zone_normalizer::deserialization_path;
use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::mapping::array_merge;
use crate::{Context, Result, SerializerComponent, php};

/// `DateIntervalNormalizer::FORMAT_KEY`.
pub const FORMAT_KEY: &str = "dateinterval_format";

const ISO_8601: &[u8] = br"/^[\-+]?P(?=\w*(?:\d|%\w))(?:\d+Y|%[yY]Y)?(?:\d+M|%[mM]M)?(?:\d+W|%[wW]W)?(?:\d+D|%[dD]D)?(?:T(?:\d+H|[hH]H)?(?:\d+M|[iI]M)?(?:\d+S|[sS]S)?)?$/";

/// `DateIntervalNormalizer`.
#[derive(Debug, Clone)]
pub struct DateIntervalNormalizer {
    default_context: PhpArray,
}

impl Default for DateIntervalNormalizer {
    fn default() -> Self {
        Self::new(&PhpArray::new())
    }
}

fn pcre(pattern: &[u8]) -> Result<Pcre> {
    Pcre::new(pattern).map_err(|e| {
        let class = match e {
            PcreError::Compile(_) => "Error",
            PcreError::Unsupported(_) => "Unsupported",
        };
        Error::php(Thrown::new(class, e.to_string(), 0))
    })
}

fn regex_error(e: &impl std::fmt::Display) -> Error {
    Error::php(Thrown::new("Error", e.to_string(), 0))
}

/// `preg_match($pattern, $subject)` (`false` counts as no match).
fn matches(pattern: &[u8], subject: &[u8]) -> Result<bool> {
    match Pcre::new(pattern) {
        Ok(p) => Ok(p.is_match(subject).unwrap_or(false)),
        Err(PcreError::Compile(_)) => Ok(false),
        Err(e @ PcreError::Unsupported(_)) => {
            Err(Error::php(Thrown::new("Unsupported", e.to_string(), 0)))
        }
    }
}

fn interval_of(data: &Value) -> Option<&DateInterval> {
    data.as_object()?.downcast_ref::<DateInterval>()
}

impl DateIntervalNormalizer {
    /// `new DateIntervalNormalizer($defaultContext)`.
    pub fn new(default_context: &PhpArray) -> Self {
        let mut defaults = PhpArray::new();
        defaults.insert(FORMAT_KEY, Value::from("%rP%yY%mM%dDT%hH%iM%sS"));
        Self {
            default_context: array_merge(&defaults, default_context),
        }
    }

    fn format(&self, context: &Context) -> Result<Vec<u8>> {
        let format = php::option(context, &self.default_context, FORMAT_KEY)
            .cloned()
            .unwrap_or(Value::Null);
        php2rs_compatibility_tools::value::ops::to_string(&format)
            .map(|s| s.as_bytes().to_vec())
            .map_err(Error::php)
    }
}

impl SupportedTypesInterface for DateIntervalNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(DateInterval::CLASS.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for DateIntervalNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, context: &Context) -> Result<Value> {
        let Some(interval) = interval_of(data) else {
            return Err(Error::invalid_argument(
                "The object must be an instance of \"\\DateInterval\".",
            ));
        };
        let format = self.format(context)?;
        Ok(Value::from(
            interval.format(&String::from_utf8_lossy(&format)),
        ))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(interval_of(data).is_some())
    }
}

impl DenormalizerInterface for DateIntervalNormalizer {
    fn denormalize(
        &self,
        data: Value,
        _ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let path = deserialization_path(context);
        let Value::String(string) = &data else {
            return Err(Error::for_unexpected_data_type(
                "Data expected to be a string.",
                &data,
                &["string"],
                path.as_deref(),
                true,
            ));
        };
        let bytes = string.as_bytes();

        if !matches(ISO_8601, bytes)? {
            return Err(Error::for_unexpected_data_type(
                "Expected a valid ISO 8601 interval string.",
                &data,
                &["string"],
                path.as_deref(),
                true,
            ));
        }

        let mut date_interval_format = self.format(context)?;

        let mut sign_pattern: &[u8] = b"";
        match date_interval_format.get(..2) {
            Some(b"%R") => {
                sign_pattern = b"[-+]";
                date_interval_format.drain(..2);
            }
            Some(b"%r") => {
                sign_pattern = b"-?";
                date_interval_format.drain(..2);
            }
            _ => {}
        }
        let optional_time = pcre(b"/(T.*)$/")?
            .replace(&date_interval_format, b"($1)?")
            .map_err(|e| regex_error(&e))?;
        let parts = pcre(br"/%([yYmMdDhHiIsSwW])(\w)/")?
            .replace(&optional_time, br"(?:(?P<$1>\d+)$2)?")
            .map_err(|e| regex_error(&e))?;
        let mut value_pattern = b"/^".to_vec();
        value_pattern.extend_from_slice(sign_pattern);
        value_pattern.extend_from_slice(&parts);
        value_pattern.extend_from_slice(b"$/");
        if !matches(&value_pattern, bytes)? {
            return Err(Error::for_unexpected_data_type(
                format!(
                    "Value \"{}\" contains intervals not accepted by format \"{}\".",
                    String::from_utf8_lossy(bytes),
                    String::from_utf8_lossy(&date_interval_format)
                ),
                &data,
                &["string"],
                path.as_deref(),
                false,
            ));
        }

        let (duration, invert) = match bytes.first() {
            Some(b'-') => (&bytes[1..], true),
            Some(b'+') => (&bytes[1..], false),
            _ => (bytes, false),
        };
        match DateInterval::new(duration) {
            Ok(Ok(mut interval)) => {
                if invert {
                    interval.invert = true;
                }
                Ok(Value::new_object(interval))
            }
            Ok(Err(message)) => {
                let message = String::from_utf8_lossy(message.as_bytes()).into_owned();
                let previous = Thrown::new("DateMalformedIntervalStringException", &*message, 0);
                Err(Error::for_unexpected_data_type(
                    message,
                    &data,
                    &["string"],
                    path.as_deref(),
                    false,
                )
                .with_previous(Error::php(previous)))
            }
            Err(unsupported) => Err(Error::php(Thrown::new(
                "Unsupported",
                format!("DateInterval: {}", unsupported.0),
                0,
            ))),
        }
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(ty == DateInterval::CLASS)
    }
}

impl SerializerComponent for DateIntervalNormalizer {
    fn default_context(&self) -> Option<PhpArray> {
        Some(self.default_context.clone())
    }

    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\DateIntervalNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}
