//! Port of Symfony\Component\Serializer\Normalizer\DateTimeZoneNormalizer.php:
//! a `\DateTimeZone` to its name and back.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/serializer Normalizer/DateTimeZoneNormalizer.php

use php2rs_compatibility_tools::date::DateTimeZone;
use php2rs_compatibility_tools::date::object::{thrown, zone_of};
use php2rs_compatibility_tools::value::{Thrown, Value};

use super::{DenormalizerInterface, NormalizerInterface, SupportedTypes, SupportedTypesInterface};
use crate::exception::Error;
use crate::{Context, Result, SerializerComponent, php};

/// `\DateTimeZone::class`.
const DATE_TIME_ZONE: &str = "DateTimeZone";

/// `DateTimeZoneNormalizer`.
#[derive(Debug, Default, Clone, Copy)]
pub struct DateTimeZoneNormalizer;

impl DateTimeZoneNormalizer {
    /// `new DateTimeZoneNormalizer()`.
    pub const fn new() -> Self {
        Self
    }
}

/// `$context['deserialization_path'] ?? null`.
pub(crate) fn deserialization_path(context: &Context) -> Option<String> {
    php::non_null(context, "deserialization_path")
        .and_then(Value::to_php_string)
        .map(|s| s.to_string_lossy().into_owned())
}

/// `new \DateTimeZone($timezone)`, with PHP's `ValueError` for a null
/// byte.
pub(crate) fn new_date_time_zone(timezone: &str) -> std::result::Result<DateTimeZone, Thrown> {
    if timezone.contains('\0') {
        return Err(Thrown::new(
            "ValueError",
            "DateTimeZone::__construct(): Argument #1 ($timezone) must not contain any null bytes",
            0,
        ));
    }
    DateTimeZone::new(timezone).map_err(|error| thrown(&error))
}

impl SupportedTypesInterface for DateTimeZoneNormalizer {
    fn get_supported_types(&self, _format: Option<&str>) -> SupportedTypes {
        vec![(DATE_TIME_ZONE.to_owned(), Some(true))]
    }
}

impl NormalizerInterface for DateTimeZoneNormalizer {
    fn normalize(&self, data: &Value, _format: Option<&str>, _context: &Context) -> Result<Value> {
        let Some(zone) = zone_of(data) else {
            return Err(Error::invalid_argument(
                "The object must be an instance of \"\\DateTimeZone\".",
            ));
        };
        Ok(Value::from(zone.get_name()))
    }

    fn supports_normalization(
        &self,
        data: &Value,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(zone_of(data).is_some())
    }
}

impl DenormalizerInterface for DateTimeZoneNormalizer {
    fn denormalize(
        &self,
        data: Value,
        _ty: &str,
        _format: Option<&str>,
        context: &Context,
    ) -> Result<Value> {
        let path = deserialization_path(context);
        let timezone = match &data {
            Value::String(s) if !s.is_empty() => s.to_string_lossy().into_owned(),
            Value::Int(i) => i.to_string(),
            _ => {
                return Err(Error::for_unexpected_data_type(
                    "The data is either not a string or an empty string, you should pass a string that can be parsed as a DateTimeZone.",
                    &data,
                    &["string"],
                    path.as_deref(),
                    true,
                ));
            }
        };

        match new_date_time_zone(&timezone) {
            Ok(zone) => Ok(Value::new_object(zone)),
            Err(thrown) => Err(Error::for_unexpected_data_type(
                thrown.message.to_string_lossy(),
                &data,
                &["string"],
                path.as_deref(),
                true,
            )
            .with_code(thrown.code)
            .with_previous(Error::php(thrown))),
        }
    }

    fn supports_denormalization(
        &self,
        _data: &Value,
        ty: &str,
        _format: Option<&str>,
        _context: &Context,
    ) -> Result<bool> {
        Ok(ty == DATE_TIME_ZONE)
    }
}

impl SerializerComponent for DateTimeZoneNormalizer {
    fn debug_type(&self) -> String {
        "Symfony\\Component\\Serializer\\Normalizer\\DateTimeZoneNormalizer".to_owned()
    }

    fn as_normalizer(&self) -> Option<&dyn NormalizerInterface> {
        Some(self)
    }

    fn as_denormalizer(&self) -> Option<&dyn DenormalizerInterface> {
        Some(self)
    }
}
